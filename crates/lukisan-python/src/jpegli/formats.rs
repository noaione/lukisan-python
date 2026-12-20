//! JPEG pixel formats (an input colour space plus a sample type).

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;
use crate::sample::SampleType;

pub(crate) const JPEG_FORMAT_NAMES: &[&str] = &[
    "gray", "rgb", "ycbcr", "cmyk", "ycck", "ext_rgb", "ext_rgbx", "ext_bgr", "ext_bgrx",
    "ext_xbgr", "ext_xrgb", "ext_rgba", "ext_bgra", "ext_abgr", "ext_argb", "gray16", "rgb16",
    "rgba16", "gray_f32", "rgb_f32", "rgba_f32",
];

/// JPEG pixel formats: an input colour space plus a sample type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JpegFormat {
    Gray,
    Rgb,
    YCbCr,
    Cmyk,
    Ycck,
    ExtRgb,
    ExtRgbx,
    ExtBgr,
    ExtBgrx,
    ExtXbgr,
    ExtXrgb,
    ExtRgba,
    ExtBgra,
    ExtAbgr,
    ExtArgb,
    Gray16,
    Rgb16,
    Rgba16,
    GrayF32,
    RgbF32,
    RgbaF32,
}

impl JpegFormat {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "gray" => Self::Gray,
            "rgb" => Self::Rgb,
            "ycbcr" => Self::YCbCr,
            "cmyk" => Self::Cmyk,
            "ycck" => Self::Ycck,
            "ext_rgb" => Self::ExtRgb,
            "ext_rgbx" => Self::ExtRgbx,
            "ext_bgr" => Self::ExtBgr,
            "ext_bgrx" => Self::ExtBgrx,
            "ext_xbgr" => Self::ExtXbgr,
            "ext_xrgb" => Self::ExtXrgb,
            "ext_rgba" => Self::ExtRgba,
            "ext_bgra" => Self::ExtBgra,
            "ext_abgr" => Self::ExtAbgr,
            "ext_argb" => Self::ExtArgb,
            "gray16" => Self::Gray16,
            "rgb16" => Self::Rgb16,
            "rgba16" => Self::Rgba16,
            "gray_f32" => Self::GrayF32,
            "rgb_f32" => Self::RgbF32,
            "rgba_f32" => Self::RgbaF32,
            _ => return None,
        })
    }

    pub(crate) fn color_space(self) -> jpegli_bridge::ColorSpace {
        use jpegli_bridge::ColorSpace;
        match self {
            Self::Gray | Self::Gray16 | Self::GrayF32 => ColorSpace::Gray,
            Self::Rgb | Self::Rgb16 | Self::RgbF32 => ColorSpace::Rgb,
            Self::YCbCr => ColorSpace::YCbCr,
            Self::Cmyk => ColorSpace::Cmyk,
            Self::Ycck => ColorSpace::Ycck,
            Self::ExtRgb => ColorSpace::ExtRgb,
            Self::ExtRgbx => ColorSpace::ExtRgbx,
            Self::ExtBgr => ColorSpace::ExtBgr,
            Self::ExtBgrx => ColorSpace::ExtBgrx,
            Self::ExtXbgr => ColorSpace::ExtXbgr,
            Self::ExtXrgb => ColorSpace::ExtXrgb,
            Self::ExtRgba | Self::Rgba16 | Self::RgbaF32 => ColorSpace::ExtRgba,
            Self::ExtBgra => ColorSpace::ExtBgra,
            Self::ExtAbgr => ColorSpace::ExtAbgr,
            Self::ExtArgb => ColorSpace::ExtArgb,
        }
    }

    pub(crate) fn sample(self) -> SampleType {
        match self {
            Self::Gray16 | Self::Rgb16 | Self::Rgba16 => SampleType::U16,
            Self::GrayF32 | Self::RgbF32 | Self::RgbaF32 => SampleType::F32,
            _ => SampleType::U8,
        }
    }

    pub(crate) fn channels(self) -> usize {
        self.color_space().channels()
    }
}

/// JPEG pixel format option (defaults to rgb).
pub(crate) fn jpeg_format(options_dict: &Bound<'_, PyDict>) -> PyResult<JpegFormat> {
    let value = options::str_opt(options_dict, "format")?.unwrap_or_else(|| "rgb".to_string());
    JpegFormat::parse(&options::normalize(&value)).ok_or_else(|| {
        PyValueError::new_err(format!(
            "invalid value '{value}' for option 'format'; expected one of: {}",
            JPEG_FORMAT_NAMES.join(", ")
        ))
    })
}
