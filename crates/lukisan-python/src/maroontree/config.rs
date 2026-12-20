//! Dict parsing helpers for maroontree options delegated to `lukisan::maroontree`.

use lukisan::maroontree::{
    ChromaFormat, MaroontreeCodec, MaroontreeColor, MaroontreeEncoder, MaroontreeFormat,
    MaroontreeOptions, Orientation, Speed,
};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors;
use crate::options;

const MAROONTREE_KEYS: &[&str] = &[
    "codec",
    "format",
    "bit_depth",
    "quality",
    "alpha_quality",
    "chroma",
    "speed",
    "threads",
    "color",
    "icc_profile",
    "exif",
    "orientation",
    "content_light_level",
    "adaptive_quant",
    "variance_boost",
    "dark_aq",
    "cdef",
    "wiener",
    "quantization_matrices",
    "qmatrix_level",
    "screen_content",
    "intrabc",
    "updating_cdf",
];

const CODEC_CHOICES: &[(&str, MaroontreeCodec)] =
    &[("av1", MaroontreeCodec::Av1), ("av2", MaroontreeCodec::Av2)];

const FORMAT_CHOICES: &[(&str, MaroontreeFormat)] = &[
    ("gray", MaroontreeFormat::Gray),
    ("graya", MaroontreeFormat::GrayAlpha),
    ("rgb", MaroontreeFormat::Rgb),
    ("rgba", MaroontreeFormat::Rgba),
];

const CHROMA_CHOICES: &[(&str, ChromaFormat)] = &[
    ("420", ChromaFormat::Yuv420),
    ("422", ChromaFormat::Yuv422),
    ("444", ChromaFormat::Yuv444),
];

const SPEED_CHOICES: &[(&str, Speed)] = &[
    ("extra_slow", Speed::ExtraSlow),
    ("slow", Speed::Slow),
    ("medium", Speed::Medium),
    ("fast", Speed::Fast),
];

const COLOR_CHOICES: &[(&str, MaroontreeColor)] = &[
    ("srgb_ycbcr", MaroontreeColor::SrgbYcbcr),
    ("srgb", MaroontreeColor::Srgb),
    ("bt709", MaroontreeColor::Bt709),
    ("bt2020_pq", MaroontreeColor::Bt2020Pq),
    ("unspecified", MaroontreeColor::Unspecified),
    ("none", MaroontreeColor::None),
];

const ORIENTATION_CHOICES: &[(&str, Orientation)] = &[
    ("normal", Orientation::Normal),
    ("flip_h", Orientation::FlipH),
    ("rotate_180", Orientation::Rotate180),
    ("flip_v", Orientation::FlipV),
    ("transpose", Orientation::Transpose),
    ("rotate_90", Orientation::Rotate90),
    ("transverse", Orientation::Transverse),
    ("rotate_270", Orientation::Rotate270),
];

pub(crate) fn parse_encoder(
    py: Python<'_>,
    options_dict: &Bound<'_, PyDict>,
) -> PyResult<MaroontreeEncoder> {
    options::check_unknown(options_dict, MAROONTREE_KEYS, "maroontree")?;
    let opts = MaroontreeOptions {
        codec: options::str_choice_opt(options_dict, "codec", CODEC_CHOICES)?
            .unwrap_or(MaroontreeCodec::Av1),
        format: options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
            .unwrap_or(MaroontreeFormat::Rgb),
        bit_depth: options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8),
        quality: options::u8_opt(options_dict, "quality")?,
        alpha_quality: options::u8_opt(options_dict, "alpha_quality")?,
        chroma: options::str_choice_opt(options_dict, "chroma", CHROMA_CHOICES)?,
        speed: options::str_choice_opt(options_dict, "speed", SPEED_CHOICES)?,
        threads: options::usize_opt(options_dict, "threads")?,
        color: options::str_choice_opt(options_dict, "color", COLOR_CHOICES)?,
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        exif: options::bytes_opt(options_dict, "exif")?,
        orientation: options::str_choice_opt(options_dict, "orientation", ORIENTATION_CHOICES)?,
        content_light_level: options::u16_pair_opt(options_dict, "content_light_level")?,
        adaptive_quant: options::bool_opt(options_dict, "adaptive_quant")?,
        variance_boost: options::bool_opt(options_dict, "variance_boost")?,
        dark_aq: options::bool_opt(options_dict, "dark_aq")?,
        cdef: options::bool_opt(options_dict, "cdef")?,
        wiener: options::bool_opt(options_dict, "wiener")?,
        quantization_matrices: options::bool_opt(options_dict, "quantization_matrices")?,
        qmatrix_level: options::u8_opt(options_dict, "qmatrix_level")?,
        screen_content: options::bool_opt(options_dict, "screen_content")?,
        intrabc: options::bool_opt(options_dict, "intrabc")?,
        updating_cdf: options::bool_opt(options_dict, "updating_cdf")?,
    };
    MaroontreeEncoder::new(opts).map_err(|error| errors::map_error(py, error))
}
