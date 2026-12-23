//! Sample types written into TIFF strips.

/// A pixel sample that can be serialized into a TIFF strip.
pub(super) trait Sample: Copy {
    /// Bits per sample (`BitsPerSample`).
    const BITS: u16;
    /// TIFF `SampleFormat` value: 1 unsigned, 2 signed, 3 IEEE float.
    const SAMPLE_FORMAT: u16;
    /// Bytes one sample occupies in a strip.
    const BYTE_LEN: usize;

    /// Appends the sample in the little-endian byte order the file declares.
    fn write_le(self, out: &mut Vec<u8>);

    /// Subtracts another sample modulo the storage range, for the horizontal predictor.
    fn wrapping_sub(self, other: Self) -> Self;
}

macro_rules! integer_sample {
    ($ty:ty, $bits:literal, $format:literal, $bytes:literal) => {
        impl Sample for $ty {
            const BITS: u16 = $bits;
            const SAMPLE_FORMAT: u16 = $format;
            const BYTE_LEN: usize = $bytes;

            fn write_le(self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }

            fn wrapping_sub(self, other: Self) -> Self {
                <$ty>::wrapping_sub(self, other)
            }
        }
    };
}

integer_sample!(u8, 8, 1, 1);
integer_sample!(i8, 8, 2, 1);
integer_sample!(u16, 16, 1, 2);
integer_sample!(i16, 16, 2, 2);
integer_sample!(u32, 32, 1, 4);
integer_sample!(i32, 32, 2, 4);

impl Sample for f32 {
    const BITS: u16 = 32;
    const SAMPLE_FORMAT: u16 = 3;
    const BYTE_LEN: usize = 4;

    fn write_le(self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }

    fn wrapping_sub(self, _other: Self) -> Self {
        unreachable!("the predictor is rejected for float samples before encoding")
    }
}
