//! Dict parsing helpers for TIFF options delegated to `lukisan::tiff`.

use lukisan::tiff::{TiffCompression, TiffEncoder, TiffFormat, TiffLevel, TiffOptions};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors;
use crate::options;

const TIFF_KEYS: &[&str] = &[
    "format",
    "bit_depth",
    "compression",
    "level",
    "predictor",
    "rows_per_strip",
    "dpi",
    "icc_profile",
    "xmp",
];

const FORMAT_CHOICES: &[(&str, TiffFormat)] = &[
    ("gray", TiffFormat::Gray),
    ("graya", TiffFormat::GrayAlpha),
    ("rgb", TiffFormat::Rgb),
    ("rgba", TiffFormat::Rgba),
    ("cmyk", TiffFormat::Cmyk),
];

const COMPRESSION_CHOICES: &[(&str, TiffCompression)] = &[
    ("none", TiffCompression::None),
    ("lzw", TiffCompression::Lzw),
    ("deflate", TiffCompression::Deflate),
    ("packbits", TiffCompression::Packbits),
];

const LEVEL_CHOICES: &[(&str, TiffLevel)] = &[
    ("fast", TiffLevel::Fast),
    ("balanced", TiffLevel::Balanced),
    ("best", TiffLevel::Best),
];

pub(crate) fn parse_encoder(
    py: Python<'_>,
    options_dict: &Bound<'_, PyDict>,
) -> PyResult<TiffEncoder> {
    options::check_unknown(options_dict, TIFF_KEYS, "tiff")?;
    let opts = TiffOptions {
        format: options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
            .unwrap_or(TiffFormat::Rgb),
        bit_depth: options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8),
        compression: options::str_choice_opt(options_dict, "compression", COMPRESSION_CHOICES)?
            .unwrap_or(TiffCompression::Deflate),
        level: options::str_choice_opt(options_dict, "level", LEVEL_CHOICES)?,
        predictor: options::bool_opt(options_dict, "predictor")?,
        rows_per_strip: options::u32_opt(options_dict, "rows_per_strip")?,
        dpi: options::f32_opt(options_dict, "dpi")?,
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        xmp: options::bytes_opt(options_dict, "xmp")?,
    };
    TiffEncoder::new(opts).map_err(|error| errors::map_error(py, error))
}
