#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub acceleration: [i16; 3],
}

impl Sample {
    pub fn from_registers(bytes: [u8; 6]) -> Self {
        let axis = |offset| i16::from_be_bytes([bytes[offset], bytes[offset + 1]]);
        Self {
            acceleration: [axis(0), axis(2), axis(4)],
        }
    }

    pub fn acceleration_mg(&self) -> [i32; 3] {
        self.acceleration.map(|raw| i32::from(raw) * 1_000 / 8_192)
    }

}

#[cfg(test)]
mod tests {
    use super::Sample;

    #[test]
    fn decodes_signed_big_endian_axes() {
        let registers = [0x20, 0x00, 0xe0, 0x00, 0x80, 0x00];
        let sample = Sample::from_registers(registers);
        assert_eq!(sample.acceleration, [8_192, -8_192, i16::MIN]);
    }

    #[test]
    fn converts_configured_scales_without_overflow() {
        let sample = Sample {
            acceleration: [8_192, -8_192, i16::MIN],
        };
        assert_eq!(sample.acceleration_mg(), [1_000, -1_000, -4_000]);
    }
}
