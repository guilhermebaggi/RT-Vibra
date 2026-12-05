use super::{Window, HOP};
use rt_vibra_protocol::{Packet, State, BINS, SAMPLE_HZ, WINDOW};

const MG_PER_LSB: f32 = 1_000.0 / 8_192.0;
const CALIBRATION_WINDOWS: u8 = 32;
const WAVE_POINTS: usize = 128;
const FFT_AMPLITUDE_SCALE: f32 = 4.0 * MG_PER_LSB / (WINDOW - 1) as f32;

pub struct Detector {
    remaining: u8,
    baseline: [f32; 3],
    baseline_frequency: f32,
    baseline_spectral: f32,
    abnormal_windows: u8,
    quiet_windows: u8,
    state: State,
}

impl Detector {
    pub fn new() -> Self {
        Self {
            remaining: CALIBRATION_WINDOWS,
            baseline: [0.0; 3],
            baseline_frequency: 0.0,
            baseline_spectral: 0.0,
            abnormal_windows: 0,
            quiet_windows: 0,
            state: State::Calibrating,
        }
    }

    pub fn analyze(&mut self, window: &Window) -> (Packet, [[i16; 3]; WAVE_POINTS]) {
        let mut packet = Packet::new(self.state);
        let mut wave = [[0; 3]; WAVE_POINTS];
        packet.timestamp_ms = (window.start_us / 1000) as u32;
        packet.missed = window.missed.min(u64::from(u32::MAX)) as u32;
        packet.jitter_us = window.jitter_us.min(u64::from(u32::MAX)) as u32;
        let mut sums = [0_i32; 3];
        for sample in &window.samples {
            for axis in 0..3 {
                sums[axis] += i32::from(sample.acceleration[axis]);
            }
        }
        let mean = sums.map(|sum| sum as f32 / WINDOW as f32);
        let mut squares = [0.0_f32; 3];
        let mut peaks = [0.0_f32; 3];
        let mut in_impact = false;
        let mut wave_sum = [0.0_f32; 3];
        const DECIMATION: usize = WINDOW / WAVE_POINTS;

        for (index, sample) in window.samples.iter().enumerate() {
            let mut peak = 0.0_f32;
            for axis in 0..3 {
                let mg = (f32::from(sample.acceleration[axis]) - mean[axis]) * MG_PER_LSB;
                squares[axis] += mg * mg;
                peaks[axis] = peaks[axis].max(mg.abs());
                wave_sum[axis] += mg;
                peak = peak.max(mg.abs());
            }
            let impact = peak >= 1_500.0;
            if index >= WINDOW - HOP && impact && !in_impact {
                packet.impacts = packet.impacts.saturating_add(1);
            }
            in_impact = impact;
            if (index + 1) % DECIMATION == 0 {
                wave[index / DECIMATION] = wave_sum.map(|v| (v / DECIMATION as f32) as i16);
                wave_sum = [0.0; 3];
            }
        }

        let rms = squares.map(|value| root(value / WINDOW as f32));
        packet.rms_mg = rms.map(|v| v as u16);
        packet.peak_mg = peaks.map(|v| v as u16);
        packet.deviation_mg = squares.map(|v| root(v / (WINDOW - 1) as f32) as u16);

        let power = fft_power(window, mean[0]);
        let mut strongest = 0;
        let mut bands = [0.0; 3];
        for (bin, &power) in power.iter().enumerate().take(BINS).skip(1) {
            let amplitude = root(power) * FFT_AMPLITUDE_SCALE;
            packet.spectrum[bin] = amplitude as u16;
            if packet.spectrum[bin] > packet.spectrum[strongest] {
                strongest = bin;
            }
            let frequency = bin * SAMPLE_HZ as usize / WINDOW;
            let band = if frequency < 20 {
                0
            } else if frequency < 60 {
                1
            } else {
                2
            };
            bands[band] += amplitude * amplitude / 3.0;
        }
        packet.band_rms_mg = bands.map(|v| root(v) as u16);
        packet.spectral_peak_mg = packet.spectrum[strongest];
        packet.dominant_mhz = strongest as u32 * SAMPLE_HZ * 1000 / WINDOW as u32;
        packet.state = self.classify(rms, &packet);
        (packet, wave)
    }

    fn classify(&mut self, rms: [f32; 3], packet: &Packet) -> State {
        if self.remaining > 0 {
            if packet.impacts == 0 {
                for (baseline, value) in self.baseline.iter_mut().zip(rms) {
                    *baseline += value / f32::from(CALIBRATION_WINDOWS);
                }
                self.baseline_frequency +=
                    packet.dominant_mhz as f32 / f32::from(CALIBRATION_WINDOWS);
                self.baseline_spectral +=
                    f32::from(packet.spectral_peak_mg) / f32::from(CALIBRATION_WINDOWS);
                self.remaining -= 1;
            }
            return State::Calibrating;
        }

        let rms_changed = rms
            .iter()
            .zip(self.baseline)
            .any(|(&v, base)| v > base * 1.8 + 60.0);
        let spectral = f32::from(packet.spectral_peak_mg);
        let frequency_delta = (packet.dominant_mhz as f32 - self.baseline_frequency).abs();
        let changed = rms_changed
            || spectral > self.baseline_spectral * 2.0 + 60.0
            || (spectral > 60.0 && self.baseline_spectral > 30.0 && frequency_delta > 8_000.0);
        if changed || packet.impacts > 0 {
            self.abnormal_windows = self.abnormal_windows.saturating_add(1);
            self.quiet_windows = 0;
            self.state =
                if packet.impacts > 0 || self.abnormal_windows >= 12 || self.state == State::Anomaly
                {
                    State::Anomaly
                } else {
                    State::Alert
                };
        } else {
            self.abnormal_windows = 0;
            self.quiet_windows = self.quiet_windows.saturating_add(1);
            if self.quiet_windows >= 8 || self.state == State::Calibrating {
                self.state = State::Normal;
            }
        }
        self.state
    }
}

fn root(value: f32) -> f32 {
    value.sqrt()
}

fn fft_power(window: &Window, mean: f32) -> [f32; WINDOW / 2] {
    let mut values = [(0.0_f32, 0.0_f32); WINDOW];
    let turn = core::f32::consts::TAU;
    for (i, sample) in window.samples.iter().enumerate() {
        let hann = 0.5 - 0.5 * (turn * i as f32 / (WINDOW - 1) as f32).cos();
        let reversed = i.reverse_bits() >> (usize::BITS - WINDOW.ilog2());
        values[reversed].0 = (f32::from(sample.acceleration[0]) - mean) * hann;
    }
    let mut width = 2;
    while width <= WINDOW {
        for offset in 0..width / 2 {
            let (sin, cos) = (-turn * offset as f32 / width as f32).sin_cos();
            for first in (offset..WINDOW).step_by(width) {
                let second = first + width / 2;
                let (ar, ai) = values[first];
                let (br, bi) = values[second];
                let real = br * cos - bi * sin;
                let imaginary = br * sin + bi * cos;
                values[first] = (ar + real, ai + imaginary);
                values[second] = (ar - real, ai - imaginary);
            }
        }
        width *= 2;
    }
    core::array::from_fn(|i| {
        let (real, imaginary) = values[i];
        real * real + imaginary * imaginary
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_a_bin_centered_tone_after_removing_gravity() {
        let mut window = Window {
            samples: core::array::from_fn(|_| Default::default()),
            elapsed_us: 1_022_000,
            start_us: 0,
            jitter_us: 0,
            missed: 0,
        };
        for (i, sample) in window.samples.iter_mut().enumerate() {
            let phase = core::f32::consts::TAU * 32.0 * i as f32 / WINDOW as f32;
            sample.acceleration[0] = 8192 + (819.2 * phase.sin()).round() as i16;
        }
        let (packet, wave) = Detector::new().analyze(&window);
        assert_eq!(wave.len(), 128);
        assert_eq!(packet.dominant_mhz, 31_250);
        assert!((99..=101).contains(&packet.spectral_peak_mg));
        assert!((70..=71).contains(&packet.rms_mg[0]));
    }
}
