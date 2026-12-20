//! jhm17 pixel formats: the byte layouts its input colour type accepts.

/// jhm17's input colour types. Unlike jpegli's layouts these are all 8-bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Jhm17Format {
    Gray,
    #[default]
    Rgb,
    Rgba,
    Bgr,
    Bgra,
    Ycbcr,
    Cmyk,
    CmykAsYcck,
    Ycck,
}

impl Jhm17Format {
    /// Parses a normalized format name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "gray" => Self::Gray,
            "rgb" => Self::Rgb,
            "rgba" => Self::Rgba,
            "bgr" => Self::Bgr,
            "bgra" => Self::Bgra,
            "ycbcr" => Self::Ycbcr,
            "cmyk" => Self::Cmyk,
            "cmyk_as_ycck" => Self::CmykAsYcck,
            "ycck" => Self::Ycck,
            _ => return None,
        })
    }

    /// Samples per pixel of the interleaved buffer.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb | Self::Bgr | Self::Ycbcr => 3,
            Self::Rgba | Self::Bgra | Self::Cmyk | Self::CmykAsYcck | Self::Ycck => 4,
        }
    }

    /// Matching input colour type for the encoder.
    #[must_use]
    pub const fn color_type(self) -> jhm17::ColorType {
        match self {
            Self::Gray => jhm17::ColorType::Luma,
            Self::Rgb => jhm17::ColorType::Rgb,
            Self::Rgba => jhm17::ColorType::Rgba,
            Self::Bgr => jhm17::ColorType::Bgr,
            Self::Bgra => jhm17::ColorType::Bgra,
            Self::Ycbcr => jhm17::ColorType::Ycbcr,
            Self::Cmyk => jhm17::ColorType::Cmyk,
            Self::CmykAsYcck => jhm17::ColorType::CmykAsYcck,
            Self::Ycck => jhm17::ColorType::Ycck,
        }
    }
}
