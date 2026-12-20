//! HDR gain-map dict parsing for JPEG XL encodes.

use lukisan::jxl::{
    GainMap, GainMapFloats, GainMapFormat, GainMapMetadataOptions, GainMapOptions, GainMapPixels,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::buffer;
use crate::errors;
use crate::jxl::config::COLOR_ENCODING_CHOICES;
use crate::options;

const GAIN_MAP_KEYS: &[&str] = &[
    "pixels",
    "width",
    "height",
    "format",
    "metadata",
    "distance",
    "lossless",
    "color_space",
    "alternate_color_space",
    "alternate_icc_profile",
];

const GAIN_MAP_METADATA_KEYS: &[&str] = &[
    "min",
    "max",
    "gamma",
    "base_offset",
    "alternate_offset",
    "base_hdr_headroom",
    "alternate_hdr_headroom",
    "backward_direction",
    "use_base_color_space",
    "raw",
];

fn gain_map_format_error(value: &str) -> PyErr {
    PyValueError::new_err(format!(
        "invalid value '{value}' for option 'format' of gain_map; expected one of: gray8, rgb8, gray10, rgb10, gray12, rgb12, gray16, rgb16"
    ))
}

pub(crate) fn parse_gain_map(py: Python<'_>, object: &Bound<'_, PyAny>) -> PyResult<GainMap> {
    let options_dict = options::as_dict(object, "gain_map")?;
    options::check_unknown(options_dict, GAIN_MAP_KEYS, "gain_map")?;

    let width = options::usize_opt(options_dict, "width")?
        .ok_or_else(|| PyValueError::new_err("gain_map requires width"))?;
    let height = options::usize_opt(options_dict, "height")?
        .ok_or_else(|| PyValueError::new_err("gain_map requires height"))?;
    if width == 0 || height == 0 {
        return Err(PyValueError::new_err(
            "gain map dimensions must be non-zero",
        ));
    }
    let pixels_obj = options::get(options_dict, "pixels")?
        .ok_or_else(|| PyValueError::new_err("gain_map requires pixels"))?;

    let metadata = match options::get(options_dict, "metadata")? {
        Some(meta) => Some(parse_gain_map_metadata(&meta)?),
        None => None,
    };

    let format_name =
        options::str_opt(options_dict, "format")?.unwrap_or_else(|| "gray8".to_string());
    let format = GainMapFormat::parse(&options::normalize(&format_name))
        .ok_or_else(|| gain_map_format_error(&format_name))?;
    let expected = format
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;

    let pixels = if format.bits() == 8 {
        GainMapPixels::U8(buffer::copy_u8(&pixels_obj, expected, "gain map pixels")?)
    } else {
        GainMapPixels::U16(buffer::copy_u16(&pixels_obj, expected, "gain map pixels")?)
    };

    let opts = GainMapOptions {
        pixels,
        width,
        height,
        format,
        metadata,
        distance: options::f32_opt(options_dict, "distance")?,
        lossless: options::bool_opt(options_dict, "lossless")?.unwrap_or(false),
        color_space: options::str_choice_opt(options_dict, "color_space", COLOR_ENCODING_CHOICES)?,
        alternate_color_space: options::str_choice_opt(
            options_dict,
            "alternate_color_space",
            COLOR_ENCODING_CHOICES,
        )?,
        alternate_icc_profile: options::bytes_opt(options_dict, "alternate_icc_profile")?,
    };
    opts.into_gain_map()
        .map_err(|error| errors::map_error(py, error))
}

fn parse_gain_map_metadata(object: &Bound<'_, PyAny>) -> PyResult<GainMapMetadataOptions> {
    let options_dict = options::as_dict(object, "gain_map metadata")?;
    options::check_unknown(options_dict, GAIN_MAP_METADATA_KEYS, "gain_map metadata")?;

    if let Some(raw) = options::bytes_opt(options_dict, "raw")?
        && !raw.is_empty()
    {
        return Ok(GainMapMetadataOptions::Raw(raw));
    }

    let mut floats = GainMapFloats::default();
    if let Some(value) = options::f32_triple_opt(options_dict, "min")? {
        floats.min = value;
    }
    if let Some(value) = options::f32_triple_opt(options_dict, "max")? {
        floats.max = value;
    }
    if let Some(value) = options::f32_triple_opt(options_dict, "gamma")? {
        floats.gamma = value;
    }
    if let Some(value) = options::f32_triple_opt(options_dict, "base_offset")? {
        floats.base_offset = value;
    }
    if let Some(value) = options::f32_triple_opt(options_dict, "alternate_offset")? {
        floats.alternate_offset = value;
    }
    if let Some(value) = options::f32_opt(options_dict, "base_hdr_headroom")? {
        floats.base_hdr_headroom = value;
    }
    if let Some(value) = options::f32_opt(options_dict, "alternate_hdr_headroom")? {
        floats.alternate_hdr_headroom = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "backward_direction")? {
        floats.backward_direction = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "use_base_color_space")? {
        floats.use_base_color_space = value;
    }

    Ok(GainMapMetadataOptions::Floats(floats))
}
