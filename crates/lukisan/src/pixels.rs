//! Sample types and borrowed pixel slice wrappers.

/// Sample type of an interleaved pixel buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleType {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F32,
}

impl SampleType {
    /// Returns whether this sample type stores floating-point values.
    #[must_use]
    pub const fn is_float(self) -> bool {
        matches!(self, Self::F32)
    }

    /// Human-readable label for diagnostics.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::U8 => "8-bit unsigned",
            Self::I8 => "8-bit signed",
            Self::U16 => "16-bit unsigned",
            Self::I16 => "16-bit signed",
            Self::U32 => "32-bit unsigned",
            Self::I32 => "32-bit signed",
            Self::F32 => "32-bit float",
        }
    }
}

/// Borrowed slice of interleaved pixel samples.
#[derive(Debug, Clone, Copy)]
pub enum Pixels<'a> {
    U8(&'a [u8]),
    I8(&'a [i8]),
    U16(&'a [u16]),
    I16(&'a [i16]),
    U32(&'a [u32]),
    I32(&'a [i32]),
    F32(&'a [f32]),
}

impl<'a> Pixels<'a> {
    /// Number of samples (not pixels or bytes) in the buffer.
    #[must_use]
    pub const fn len(self) -> usize {
        match self {
            Self::U8(slice) => slice.len(),
            Self::I8(slice) => slice.len(),
            Self::U16(slice) => slice.len(),
            Self::I16(slice) => slice.len(),
            Self::U32(slice) => slice.len(),
            Self::I32(slice) => slice.len(),
            Self::F32(slice) => slice.len(),
        }
    }

    /// Returns whether the buffer contains no samples.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// Returns the element type of this buffer.
    #[must_use]
    pub const fn sample_type(self) -> SampleType {
        match self {
            Self::U8(_) => SampleType::U8,
            Self::I8(_) => SampleType::I8,
            Self::U16(_) => SampleType::U16,
            Self::I16(_) => SampleType::I16,
            Self::U32(_) => SampleType::U32,
            Self::I32(_) => SampleType::I32,
            Self::F32(_) => SampleType::F32,
        }
    }
}

macro_rules! impl_from_pixels {
    ($variant:ident, $ty:ty) => {
        impl<'a> From<&'a [$ty]> for Pixels<'a> {
            fn from(value: &'a [$ty]) -> Self {
                Self::$variant(value)
            }
        }

        impl<'a> From<&'a Vec<$ty>> for Pixels<'a> {
            fn from(value: &'a Vec<$ty>) -> Self {
                Self::$variant(value.as_slice())
            }
        }
    };
}

impl_from_pixels!(U8, u8);
impl_from_pixels!(I8, i8);
impl_from_pixels!(U16, u16);
impl_from_pixels!(I16, i16);
impl_from_pixels!(U32, u32);
impl_from_pixels!(I32, i32);
impl_from_pixels!(F32, f32);

/// Validates that a buffer contains exactly `expected` samples.
pub(crate) fn check_sample_count(actual: usize, expected: usize, label: &str) -> crate::Result<()> {
    if actual != expected {
        return Err(crate::Error::invalid(format!(
            "the pixel buffer holds {actual} {label} samples, expected {expected} (width * height * channels)"
        )));
    }
    Ok(())
}
