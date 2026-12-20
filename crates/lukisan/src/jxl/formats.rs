//! JPEG XL pixel formats.

use crate::pixels::SampleType;

/// All supported JPEG XL pixel format names.
pub const JXL_FORMAT_NAMES: &[&str] = &[
    "rgb8", "rgba8", "gray8", "graya8", "rgb10", "rgba10", "gray10", "graya10", "rgb12", "rgba12",
    "gray12", "graya12", "rgb16", "rgba16", "gray16", "graya16", "rgb_f32", "rgba_f32", "gray_f32",
    "rgb_f16", "rgba_f16", "gray_f16", "cmyk8", "cmyk16",
];

/// JPEG XL pixel formats, grouped by sample type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JxlFormat {
    #[default]
    Rgb8,
    Rgba8,
    Gray8,
    GrayAlpha8,
    Rgb10,
    Rgba10,
    Gray10,
    GrayAlpha10,
    Rgb12,
    Rgba12,
    Gray12,
    GrayAlpha12,
    Rgb16,
    Rgba16,
    Gray16,
    GrayAlpha16,
    RgbF32,
    RgbaF32,
    GrayF32,
    RgbF16,
    RgbaF16,
    GrayF16,
    Cmyk8,
    Cmyk16,
}

impl JxlFormat {
    /// Parses a normalized format name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "rgb8" => Self::Rgb8,
            "rgba8" => Self::Rgba8,
            "gray8" => Self::Gray8,
            "graya8" => Self::GrayAlpha8,
            "rgb10" => Self::Rgb10,
            "rgba10" => Self::Rgba10,
            "gray10" => Self::Gray10,
            "graya10" => Self::GrayAlpha10,
            "rgb12" => Self::Rgb12,
            "rgba12" => Self::Rgba12,
            "gray12" => Self::Gray12,
            "graya12" => Self::GrayAlpha12,
            "rgb16" => Self::Rgb16,
            "rgba16" => Self::Rgba16,
            "gray16" => Self::Gray16,
            "graya16" => Self::GrayAlpha16,
            "rgb_f32" => Self::RgbF32,
            "rgba_f32" => Self::RgbaF32,
            "gray_f32" => Self::GrayF32,
            "rgb_f16" => Self::RgbF16,
            "rgba_f16" => Self::RgbaF16,
            "gray_f16" => Self::GrayF16,
            "cmyk8" => Self::Cmyk8,
            "cmyk16" => Self::Cmyk16,
            _ => return None,
        })
    }

    /// Channels per pixel.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray8
            | Self::Gray10
            | Self::Gray12
            | Self::Gray16
            | Self::GrayF32
            | Self::GrayF16 => 1,
            Self::GrayAlpha8 | Self::GrayAlpha10 | Self::GrayAlpha12 | Self::GrayAlpha16 => 2,
            Self::Rgb8 | Self::Rgb10 | Self::Rgb12 | Self::Rgb16 | Self::RgbF32 | Self::RgbF16 => 3,
            Self::Rgba8
            | Self::Rgba10
            | Self::Rgba12
            | Self::Rgba16
            | Self::RgbaF32
            | Self::RgbaF16
            | Self::Cmyk8
            | Self::Cmyk16 => 4,
        }
    }

    /// Expected input buffer sample type.
    #[must_use]
    pub const fn sample_type(self) -> SampleType {
        match self {
            Self::Rgb8 | Self::Rgba8 | Self::Gray8 | Self::GrayAlpha8 | Self::Cmyk8 => {
                SampleType::U8
            }
            Self::Rgb10
            | Self::Rgba10
            | Self::Gray10
            | Self::GrayAlpha10
            | Self::Rgb12
            | Self::Rgba12
            | Self::Gray12
            | Self::GrayAlpha12
            | Self::Rgb16
            | Self::Rgba16
            | Self::Gray16
            | Self::GrayAlpha16
            | Self::Cmyk16 => SampleType::U16,
            Self::RgbF32
            | Self::RgbaF32
            | Self::GrayF32
            | Self::RgbF16
            | Self::RgbaF16
            | Self::GrayF16 => SampleType::F32,
        }
    }

    /// Returns whether this format is CMYK.
    #[must_use]
    pub const fn is_cmyk(self) -> bool {
        matches!(self, Self::Cmyk8 | Self::Cmyk16)
    }

    /// Significant bits per sample for integer formats.
    #[must_use]
    pub const fn bits(self) -> u8 {
        match self {
            Self::Gray10 | Self::Rgba10 | Self::Rgb10 | Self::GrayAlpha10 => 10,
            Self::Gray12 | Self::Rgba12 | Self::Rgb12 | Self::GrayAlpha12 => 12,
            _ => 16,
        }
    }
}
