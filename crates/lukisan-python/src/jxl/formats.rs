//! JPEG XL pixel formats.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;
use crate::sample::SampleType;

pub(crate) const JXL_FORMAT_NAMES: &[&str] = &[
    "rgb8", "rgba8", "gray8", "graya8", "rgb10", "rgba10", "gray10", "graya10", "rgb12", "rgba12",
    "gray12", "graya12", "rgb16", "rgba16", "gray16", "graya16", "rgb_f32", "rgba_f32", "gray_f32",
    "rgb_f16", "rgba_f16", "gray_f16", "cmyk8", "cmyk16",
];

/// JPEG XL pixel formats, grouped by sample type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JxlFormat {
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
    pub(crate) fn parse(value: &str) -> Option<Self> {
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

    pub(crate) fn channels(self) -> usize {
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

    pub(crate) fn sample(self) -> SampleType {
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

    pub(crate) fn is_cmyk(self) -> bool {
        matches!(self, Self::Cmyk8 | Self::Cmyk16)
    }

    pub(crate) fn bits(self) -> u8 {
        match self {
            Self::Gray10 | Self::Rgba10 | Self::Rgb10 | Self::GrayAlpha10 => 10,
            Self::Gray12 | Self::Rgba12 | Self::Rgb12 | Self::GrayAlpha12 => 12,
            _ => 16,
        }
    }
}

/// JPEG XL pixel format option (defaults to rgb8).
pub(crate) fn jxl_format(options_dict: &Bound<'_, PyDict>) -> PyResult<JxlFormat> {
    let value = options::str_opt(options_dict, "format")?.unwrap_or_else(|| "rgb8".to_string());
    JxlFormat::parse(&options::normalize(&value)).ok_or_else(|| {
        PyValueError::new_err(format!(
            "invalid value '{value}' for option 'format'; expected one of: {}",
            JXL_FORMAT_NAMES.join(", ")
        ))
    })
}
