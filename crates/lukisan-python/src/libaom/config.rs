//! Dict parsing helpers for libaom options delegated to `lukisan::libaom`.

use lukisan::libaom::{
    Color, DEFAULT_SPEED, LibaomEncoder, LibaomOptions, LibaomTiling, SourceFormat, Subsampling,
    Tune,
};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors;
use crate::options;

const LIBAOM_KEYS: &[&str] = &[
    "format",
    "bit_depth",
    "quality",
    "alpha_quality",
    "chroma",
    "speed",
    "threads",
    "tune",
    "row_mt",
    "tile_columns_log2",
    "tile_rows_log2",
    "tiling",
    "sharpness",
    "deltaq_mode",
    "enable_qm",
    "qm_min",
    "qm_max",
    "color",
    "icc_profile",
    "exif",
    "orientation",
    "content_light_level",
];

const FORMAT_CHOICES: &[(&str, SourceFormat)] = &[
    ("gray", SourceFormat::Gray),
    ("graya", SourceFormat::GrayAlpha),
    ("rgb", SourceFormat::Rgb),
    ("rgba", SourceFormat::Rgba),
];

const CHROMA_CHOICES: &[(&str, Subsampling)] = &[
    ("420", Subsampling::S420),
    ("422", Subsampling::S422),
    ("444", Subsampling::S444),
];

pub(super) const TUNE_CHOICES: &[(&str, Tune)] = &[
    ("psnr", Tune::Psnr),
    ("ssim", Tune::Ssim),
    ("butteraugli", Tune::Butteraugli),
    ("iq", Tune::Iq),
    ("ssimulacra2", Tune::Ssimulacra2),
];

const TILING_CHOICES: &[(&str, LibaomTiling)] = &[
    ("none", LibaomTiling::None),
    ("libavif", LibaomTiling::Libavif),
    ("libaom", LibaomTiling::Libaom),
];

const COLOR_CHOICES: &[(&str, Color)] = &[
    ("srgb_ycbcr", Color::srgb_ycbcr()),
    ("srgb", Color::srgb_identity()),
    ("bt709", Color::bt709()),
    ("bt2020_pq", Color::bt2020_pq()),
];

const ORIENTATION_CHOICES: &[(&str, u8)] = &[
    ("normal", 1),
    ("flip_h", 2),
    ("rotate_180", 3),
    ("flip_v", 4),
    ("transpose", 5),
    ("rotate_90", 6),
    ("transverse", 7),
    ("rotate_270", 8),
];

pub(crate) fn parse_encoder(
    py: Python<'_>,
    options_dict: &Bound<'_, PyDict>,
) -> PyResult<LibaomEncoder> {
    options::check_unknown(options_dict, LIBAOM_KEYS, "libaom")?;
    let opts = LibaomOptions {
        format: options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
            .unwrap_or(SourceFormat::Rgb),
        bit_depth: options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8),
        quality: options::u8_opt(options_dict, "quality")?,
        alpha_quality: options::u8_opt(options_dict, "alpha_quality")?,
        chroma: options::str_choice_opt(options_dict, "chroma", CHROMA_CHOICES)?
            .unwrap_or(Subsampling::S420),
        speed: options::u8_opt(options_dict, "speed")?.unwrap_or(DEFAULT_SPEED),
        threads: options::usize_opt(options_dict, "threads")?.unwrap_or(0),
        tune: options::str_choice_opt(options_dict, "tune", TUNE_CHOICES)?.unwrap_or(Tune::Iq),
        row_mt: options::bool_opt(options_dict, "row_mt")?,
        tile_columns_log2: options::u8_opt(options_dict, "tile_columns_log2")?,
        tile_rows_log2: options::u8_opt(options_dict, "tile_rows_log2")?,
        tiling: options::str_choice_opt(options_dict, "tiling", TILING_CHOICES)?
            .unwrap_or(LibaomTiling::None),
        sharpness: options::u8_opt(options_dict, "sharpness")?,
        deltaq_mode: options::u8_opt(options_dict, "deltaq_mode")?,
        enable_qm: options::bool_opt(options_dict, "enable_qm")?,
        qm_min: options::u8_opt(options_dict, "qm_min")?,
        qm_max: options::u8_opt(options_dict, "qm_max")?,
        color: options::str_choice_opt(options_dict, "color", COLOR_CHOICES)?
            .unwrap_or(Color::srgb_ycbcr()),
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        exif: options::bytes_opt(options_dict, "exif")?,
        orientation: options::str_choice_opt(options_dict, "orientation", ORIENTATION_CHOICES)?
            .unwrap_or(1),
        content_light_level: options::u16_pair_opt(options_dict, "content_light_level")?,
    };
    LibaomEncoder::new(opts).map_err(|error| errors::map_error(py, error))
}
