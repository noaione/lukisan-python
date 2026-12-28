//! Dict parsing helpers for PNG options delegated to `lukisan::png`.

use lukisan::png::{
    PngColor, PngEncoder, PngFilter, PngFormat, PngIntent, PngOptions, TransparentColor,
};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors;
use crate::options;

const PNG_KEYS: &[&str] = &[
    "format",
    "bit_depth",
    "compression",
    "ultra_fast",
    "pack_gray",
    "filter",
    "palette",
    "transparency",
    "transparent_color",
    "dpi",
    "gamma",
    "chromaticities",
    "srgb_intent",
    "text",
    "compress_text",
    "color",
    "icc_profile",
    "exif",
];

const FORMAT_CHOICES: &[(&str, PngFormat)] = &[
    ("gray", PngFormat::Gray),
    ("graya", PngFormat::GrayAlpha),
    ("rgb", PngFormat::Rgb),
    ("rgba", PngFormat::Rgba),
    ("indexed", PngFormat::Indexed),
];

const FILTER_CHOICES: &[(&str, PngFilter)] = &[
    ("none", PngFilter::None),
    ("sub", PngFilter::Sub),
    ("up", PngFilter::Up),
    ("avg", PngFilter::Avg),
    ("paeth", PngFilter::Paeth),
    ("adaptive", PngFilter::Adaptive),
    ("min_entropy", PngFilter::MinEntropy),
];

const INTENT_CHOICES: &[(&str, PngIntent)] = &[
    ("perceptual", PngIntent::Perceptual),
    ("relative", PngIntent::Relative),
    ("saturation", PngIntent::Saturation),
    ("absolute", PngIntent::Absolute),
];

const COLOR_CHOICES: &[(&str, PngColor)] = &[
    ("srgb", PngColor::Srgb),
    ("bt709", PngColor::Bt709),
    ("display_p3", PngColor::DisplayP3),
    ("bt2020_pq", PngColor::Bt2020Pq),
    ("bt2020_hlg", PngColor::Bt2020Hlg),
];

fn parse_transparent_color(
    options_dict: &Bound<'_, PyDict>,
    format: PngFormat,
    bit_depth: u8,
) -> PyResult<Option<TransparentColor>> {
    let Some(value) = options::get(options_dict, "transparent_color")? else {
        return Ok(None);
    };
    let samples = value
        .extract::<u16>()
        .map(|gray| vec![gray])
        .or_else(|_| value.extract::<Vec<u16>>())
        .map_err(|_| PyTypeError::new_err("option 'transparent_color' must be an int or 3 ints"))?;
    match format {
        PngFormat::Gray => match samples.as_slice() {
            [gray] => Ok(Some(TransparentColor::Gray(*gray))),
            _ => {
                let limit = (1u32 << bit_depth) - 1;
                Err(PyValueError::new_err(format!(
                    "option 'transparent_color' needs 1 value(s) in 0..={limit}"
                )))
            }
        },
        PngFormat::Rgb => match samples.as_slice() {
            [r, g, b] => Ok(Some(TransparentColor::Rgb([*r, *g, *b]))),
            _ => {
                let limit = (1u32 << bit_depth) - 1;
                Err(PyValueError::new_err(format!(
                    "option 'transparent_color' needs 3 value(s) in 0..={limit}"
                )))
            }
        },
        _ => Err(PyValueError::new_err(
            "'transparent_color' needs format \"gray\" or \"rgb\"",
        )),
    }
}

fn parse_text(options_dict: &Bound<'_, PyDict>) -> PyResult<Vec<(String, String)>> {
    let Some(value) = options::get(options_dict, "text")? else {
        return Ok(Vec::new());
    };
    let error = || PyTypeError::new_err("option 'text' must be a dict of str to str");
    value
        .cast::<PyDict>()
        .map_err(|_| error())?
        .iter()
        .map(|(key, text)| {
            Ok((
                key.extract().map_err(|_| error())?,
                text.extract().map_err(|_| error())?,
            ))
        })
        .collect()
}

pub(crate) fn parse_encoder(
    py: Python<'_>,
    options_dict: &Bound<'_, PyDict>,
) -> PyResult<PngEncoder> {
    options::check_unknown(options_dict, PNG_KEYS, "png")?;
    let format =
        options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?.unwrap_or(PngFormat::Rgb);
    let bit_depth = options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8);
    let chromaticities = match options::f32_list_opt(options_dict, "chromaticities")? {
        None => None,
        Some(values) => Some(
            values
                .try_into()
                .map_err(|_| PyValueError::new_err("option 'chromaticities' needs 8 values"))?,
        ),
    };
    let opts = PngOptions {
        format,
        bit_depth,
        compression: options::u8_opt(options_dict, "compression")?,
        ultra_fast: options::bool_opt(options_dict, "ultra_fast")?.unwrap_or(false),
        pack_gray: options::bool_opt(options_dict, "pack_gray")?.unwrap_or(false),
        filter: options::str_choice_opt(options_dict, "filter", FILTER_CHOICES)?,
        palette: options::bytes_opt(options_dict, "palette")?,
        transparency: options::bytes_opt(options_dict, "transparency")?,
        transparent_color: parse_transparent_color(options_dict, format, bit_depth)?,
        dpi: options::f32_opt(options_dict, "dpi")?,
        gamma: options::f32_opt(options_dict, "gamma")?,
        chromaticities,
        srgb_intent: options::str_choice_opt(options_dict, "srgb_intent", INTENT_CHOICES)?,
        text: parse_text(options_dict)?,
        compress_text: options::bool_opt(options_dict, "compress_text")?.unwrap_or(false),
        color: options::str_choice_opt(options_dict, "color", COLOR_CHOICES)?,
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        exif: options::bytes_opt(options_dict, "exif")?,
    };
    PngEncoder::new(opts).map_err(|error| errors::map_error(py, error))
}
