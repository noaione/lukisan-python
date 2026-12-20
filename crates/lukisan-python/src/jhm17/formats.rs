//! jhm17 pixel formats: the byte layouts its input colour type accepts.

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;

pub(crate) const JHM17_FORMAT_CHOICES: &[(&str, Jhm17Format)] = &[
    ("gray", Jhm17Format::Gray),
    ("rgb", Jhm17Format::Rgb),
    ("rgba", Jhm17Format::Rgba),
    ("bgr", Jhm17Format::Bgr),
    ("bgra", Jhm17Format::Bgra),
    ("ycbcr", Jhm17Format::Ycbcr),
    ("cmyk", Jhm17Format::Cmyk),
    ("cmyk_as_ycck", Jhm17Format::CmykAsYcck),
    ("ycck", Jhm17Format::Ycck),
];

/// jhm17's input colour types. Unlike jpegli's layouts these are all 8-bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Jhm17Format {
    Gray,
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
    /// Samples per pixel of the interleaved buffer.
    pub(crate) fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb | Self::Bgr | Self::Ycbcr => 3,
            Self::Rgba | Self::Bgra | Self::Cmyk | Self::CmykAsYcck | Self::Ycck => 4,
        }
    }

    /// Matching input colour type for the encoder.
    pub(crate) fn color_type(self) -> jhm17::ColorType {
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

/// Reads the format option, defaulting to interleaved RGB.
pub(crate) fn jhm17_format(options_dict: &Bound<'_, PyDict>) -> PyResult<Jhm17Format> {
    Ok(
        options::str_choice_opt(options_dict, "format", JHM17_FORMAT_CHOICES)?
            .unwrap_or(Jhm17Format::Rgb),
    )
}
