#![no_std]

pub const SAMPLE_HZ: u32 = 500;
pub const WINDOW: usize = 512;
pub const WAVE_POINTS: usize = 64;
pub const BINS: usize = 129;
pub const MAGIC: [u8; 2] = *b"RV";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 14;
pub const PAYLOAD_LEN: usize = 44 + WAVE_POINTS * 6 + BINS * 2;
pub const FRAME_LEN: usize = HEADER_LEN + PAYLOAD_LEN + 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    Starting = 0,
    Calibrating = 1,
    Normal = 2,
    Alert = 3,
    Anomaly = 4,
    SensorFault = 5,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub sequence: u32,
    pub timestamp_ms: u32,
    pub state: State,
    pub impacts: u8,
    pub rms_mg: [u16; 3],
    pub peak_mg: [u16; 3],
    pub deviation_mg: [u16; 3],
    pub dominant_mhz: u32,
    pub spectral_peak_mg: u16,
    pub band_rms_mg: [u16; 3],
    pub missed: u32,
    pub jitter_us: u32,
    pub processing_us: u32,
    pub wave: [[i16; 3]; WAVE_POINTS],
    pub spectrum: [u16; BINS],
}

impl Packet {
    pub const fn new(state: State) -> Self {
        Self {
            sequence: 0,
            timestamp_ms: 0,
            state,
            impacts: 0,
            rms_mg: [0; 3],
            peak_mg: [0; 3],
            deviation_mg: [0; 3],
            dominant_mhz: 0,
            spectral_peak_mg: 0,
            band_rms_mg: [0; 3],
            missed: 0,
            jitter_us: 0,
            processing_us: 0,
            wave: [[0; 3]; WAVE_POINTS],
            spectrum: [0; BINS],
        }
    }

    pub fn encode(&self, frame: &mut [u8; FRAME_LEN]) {
        let mut position = 0;
        let mut push = |bytes: &[u8]| {
            frame[position..position + bytes.len()].copy_from_slice(bytes);
            position += bytes.len();
        };
        push(&MAGIC);
        push(&[VERSION, 1]);
        push(&self.sequence.to_le_bytes());
        push(&self.timestamp_ms.to_le_bytes());
        push(&(PAYLOAD_LEN as u16).to_le_bytes());
        push(&[self.state as u8, self.impacts]);
        for field in [self.rms_mg, self.peak_mg, self.deviation_mg] {
            for value in field {
                push(&value.to_le_bytes());
            }
        }
        push(&self.dominant_mhz.to_le_bytes());
        push(&self.spectral_peak_mg.to_le_bytes());
        for value in self.band_rms_mg {
            push(&value.to_le_bytes());
        }
        for value in [self.missed, self.jitter_us, self.processing_us] {
            push(&value.to_le_bytes());
        }
        for sample in &self.wave {
            for value in sample {
                push(&value.to_le_bytes());
            }
        }
        for value in self.spectrum {
            push(&value.to_le_bytes());
        }
        let crc = crc16(&frame[..FRAME_LEN - 2]);
        frame[FRAME_LEN - 2..].copy_from_slice(&crc.to_le_bytes());
    }

    pub fn decode(frame: &[u8; FRAME_LEN]) -> Option<Self> {
        if !valid_header(frame)
            || crc16(&frame[..FRAME_LEN - 2])
                != u16::from_le_bytes([frame[FRAME_LEN - 2], frame[FRAME_LEN - 1]])
        {
            return None;
        }
        let state = match frame[14] {
            0 => State::Starting,
            1 => State::Calibrating,
            2 => State::Normal,
            3 => State::Alert,
            4 => State::Anomaly,
            5 => State::SensorFault,
            _ => return None,
        };
        let mut packet = Self::new(state);
        let mut position = 4;
        packet.sequence = take32(frame, &mut position);
        packet.timestamp_ms = take32(frame, &mut position);
        position = 16;
        packet.impacts = frame[15];
        for field in [
            &mut packet.rms_mg,
            &mut packet.peak_mg,
            &mut packet.deviation_mg,
        ] {
            for value in field {
                *value = take16(frame, &mut position);
            }
        }
        packet.dominant_mhz = take32(frame, &mut position);
        packet.spectral_peak_mg = take16(frame, &mut position);
        for value in &mut packet.band_rms_mg {
            *value = take16(frame, &mut position);
        }
        packet.missed = take32(frame, &mut position);
        packet.jitter_us = take32(frame, &mut position);
        packet.processing_us = take32(frame, &mut position);
        for sample in &mut packet.wave {
            for value in sample {
                *value = take16(frame, &mut position) as i16;
            }
        }
        for value in &mut packet.spectrum {
            *value = take16(frame, &mut position);
        }
        Some(packet)
    }
}

fn take16(frame: &[u8], position: &mut usize) -> u16 {
    let p = *position;
    *position += 2;
    u16::from_le_bytes([frame[p], frame[p + 1]])
}

fn take32(frame: &[u8], position: &mut usize) -> u32 {
    let p = *position;
    *position += 4;
    u32::from_le_bytes([frame[p], frame[p + 1], frame[p + 2], frame[p + 3]])
}

fn valid_header(frame: &[u8]) -> bool {
    frame[..2] == MAGIC
        && frame[2] == VERSION
        && frame[3] == 1
        && u16::from_le_bytes([frame[12], frame[13]]) as usize == PAYLOAD_LEN
}

pub fn crc16(bytes: &[u8]) -> u16 {
    let mut crc = 0xffff_u16;
    for &byte in bytes {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

pub struct Decoder {
    buffer: [u8; FRAME_LEN],
    used: usize,
}

impl Decoder {
    pub const fn new() -> Self {
        Self {
            buffer: [0; FRAME_LEN],
            used: 0,
        }
    }

    pub fn push(&mut self, byte: u8) -> Option<Packet> {
        if self.used == 0 && byte != MAGIC[0] {
            return None;
        }
        if self.used == 1 && byte != MAGIC[1] {
            self.used = usize::from(byte == MAGIC[0]);
            return None;
        }
        self.buffer[self.used] = byte;
        self.used += 1;
        if self.used == HEADER_LEN && !valid_header(&self.buffer) {
            self.resync();
            return None;
        }
        if self.used != FRAME_LEN {
            return None;
        }
        let packet = Packet::decode(&self.buffer);
        if packet.is_some() {
            self.used = 0;
        } else {
            self.resync();
        }
        packet
    }

    fn resync(&mut self) {
        let tail = &self.buffer[1..self.used];
        let start = tail.windows(2).enumerate().find_map(|(i, marker)| {
            let suffix = &tail[i..];
            (marker == MAGIC && (suffix.len() < HEADER_LEN || valid_header(suffix)))
                .then_some(i + 1)
        });
        if let Some(start) = start {
            self.buffer.copy_within(start..self.used, 0);
            self.used -= start;
        } else {
            self.used = usize::from(self.buffer[self.used - 1] == MAGIC[0]);
            if self.used == 1 {
                self.buffer[0] = MAGIC[0];
            }
        }
    }
}
