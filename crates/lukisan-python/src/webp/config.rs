//! Dict parsing helpers for WebP options delegated to `lukisan::webp`.

use lukisan::webp::{
    ImageHint, WebpAlphaFiltering, WebpEncoder, WebpFilterType, WebpFormat, WebpOptions, WebpPreset,
};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors;
use crate::options;

const WEBP_KEYS: &[&str] = &[
    "format",
    "preset",
    "quality",
    "lossless",
    "lossless_level",
    "method",
    "near_lossless",
    "image_hint",
    "exact",
    "threads",
    "target_size",
    "target_psnr",
    "passes",
    "qmin",
    "qmax",
    "segments",
    "sns_strength",
    "filter_strength",
    "filter_sharpness",
    "filter_type",
    "autofilter",
    "sharp_yuv",
    "preprocessing",
    "partitions",
    "partition_limit",
    "emulate_jpeg_size",
    "low_memory",
    "alpha_quality",
    "alpha_compression",
    "alpha_filtering",
    "icc_profile",
    "exif",
    "xmp",
];

const PRESET_CHOICES: &[(&str, WebpPreset)] = &[
    ("default", WebpPreset::WEBP_PRESET_DEFAULT),
    ("picture", WebpPreset::WEBP_PRESET_PICTURE),
    ("photo", WebpPreset::WEBP_PRESET_PHOTO),
    ("drawing", WebpPreset::WEBP_PRESET_DRAWING),
    ("icon", WebpPreset::WEBP_PRESET_ICON),
    ("text", WebpPreset::WEBP_PRESET_TEXT),
];

const HINT_CHOICES: &[(&str, ImageHint)] = &[
    ("default", ImageHint::WEBP_HINT_DEFAULT),
    ("picture", ImageHint::WEBP_HINT_PICTURE),
    ("photo", ImageHint::WEBP_HINT_PHOTO),
    ("graph", ImageHint::WEBP_HINT_GRAPH),
];

const FILTER_TYPE_CHOICES: &[(&str, WebpFilterType)] = &[
    ("simple", WebpFilterType::Simple),
    ("strong", WebpFilterType::Strong),
];

const ALPHA_FILTERING_CHOICES: &[(&str, WebpAlphaFiltering)] = &[
    ("none", WebpAlphaFiltering::None),
    ("fast", WebpAlphaFiltering::Fast),
    ("best", WebpAlphaFiltering::Best),
];

const FORMAT_CHOICES: &[(&str, WebpFormat)] = &[
    ("gray", WebpFormat::Gray),
    ("graya", WebpFormat::GrayAlpha),
    ("rgb", WebpFormat::Rgb),
    ("rgba", WebpFormat::Rgba),
];

pub(crate) fn parse_encoder(
    py: Python<'_>,
    options_dict: &Bound<'_, PyDict>,
) -> PyResult<WebpEncoder> {
    options::check_unknown(options_dict, WEBP_KEYS, "webp")?;
    let opts = WebpOptions {
        format: options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
            .unwrap_or(WebpFormat::Rgb),
        preset: options::str_choice_opt(options_dict, "preset", PRESET_CHOICES)?,
        quality: options::f32_opt(options_dict, "quality")?,
        lossless: options::bool_opt(options_dict, "lossless")?,
        lossless_level: options::u8_opt(options_dict, "lossless_level")?,
        method: options::u8_opt(options_dict, "method")?,
        near_lossless: options::u8_opt(options_dict, "near_lossless")?,
        image_hint: options::str_choice_opt(options_dict, "image_hint", HINT_CHOICES)?,
        exact: options::bool_opt(options_dict, "exact")?,
        threads: options::bool_opt(options_dict, "threads")?,
        target_size: options::u32_opt(options_dict, "target_size")?,
        target_psnr: options::f32_opt(options_dict, "target_psnr")?,
        passes: options::u8_opt(options_dict, "passes")?,
        qmin: options::u8_opt(options_dict, "qmin")?,
        qmax: options::u8_opt(options_dict, "qmax")?,
        segments: options::u8_opt(options_dict, "segments")?,
        sns_strength: options::u8_opt(options_dict, "sns_strength")?,
        filter_strength: options::u8_opt(options_dict, "filter_strength")?,
        filter_sharpness: options::u8_opt(options_dict, "filter_sharpness")?,
        filter_type: options::str_choice_opt(options_dict, "filter_type", FILTER_TYPE_CHOICES)?,
        autofilter: options::bool_opt(options_dict, "autofilter")?,
        sharp_yuv: options::bool_opt(options_dict, "sharp_yuv")?,
        preprocessing: options::u8_opt(options_dict, "preprocessing")?,
        partitions: options::u8_opt(options_dict, "partitions")?,
        partition_limit: options::u8_opt(options_dict, "partition_limit")?,
        emulate_jpeg_size: options::bool_opt(options_dict, "emulate_jpeg_size")?,
        low_memory: options::bool_opt(options_dict, "low_memory")?,
        alpha_quality: options::u8_opt(options_dict, "alpha_quality")?,
        alpha_compression: options::bool_opt(options_dict, "alpha_compression")?,
        alpha_filtering: options::str_choice_opt(
            options_dict,
            "alpha_filtering",
            ALPHA_FILTERING_CHOICES,
        )?,
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        exif: options::bytes_opt(options_dict, "exif")?,
        xmp: options::bytes_opt(options_dict, "xmp")?,
    };
    WebpEncoder::new(opts).map_err(|error| errors::map_error(py, error))
}
