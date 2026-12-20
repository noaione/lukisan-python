//! HDR gain-map options for JPEG XL encodes.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use jixel::{GainMap, GainMapFloats, IsoGainMap};

use crate::buffer;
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

/// Parses the nested gain_map object emitted by the Python facade.
pub(crate) fn parse_gain_map(object: &Bound<'_, PyAny>) -> PyResult<GainMap> {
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
    let pixels = options::get(options_dict, "pixels")?
        .ok_or_else(|| PyValueError::new_err("gain_map requires pixels"))?;

    let metadata = match options::get(options_dict, "metadata")? {
        Some(meta) => parse_gain_map_metadata(&meta)?,
        None => identity_gain_map_metadata()?,
    };

    let format = options::str_opt(options_dict, "format")?.unwrap_or_else(|| "gray8".to_string());
    let normalized = options::normalize(&format);
    let sample_count = width
        .checked_mul(height)
        .ok_or_else(|| PyValueError::new_err("gain map dimensions overflow"))?;
    let rgb_count = sample_count
        .checked_mul(3)
        .ok_or_else(|| PyValueError::new_err("gain map dimensions overflow"))?;

    let mut map = match normalized.as_str() {
        "gray8" => GainMap::gray8(
            buffer::copy_u8(&pixels, sample_count, "gain map pixels")?,
            width,
            height,
            metadata,
        ),
        "rgb8" => GainMap::rgb8(
            buffer::copy_u8(&pixels, rgb_count, "gain map pixels")?,
            width,
            height,
            metadata,
        ),
        "gray10" | "gray12" | "gray16" => {
            let bits = match normalized.as_str() {
                "gray10" => 10,
                "gray12" => 12,
                _ => 16,
            };
            GainMap::gray16(
                buffer::copy_u16(&pixels, sample_count, "gain map pixels")?,
                bits,
                width,
                height,
                metadata,
            )
        }
        "rgb10" | "rgb12" | "rgb16" => {
            let bits = match normalized.as_str() {
                "rgb10" => 10,
                "rgb12" => 12,
                _ => 16,
            };
            GainMap::rgb16(
                buffer::copy_u16(&pixels, rgb_count, "gain map pixels")?,
                bits,
                width,
                height,
                metadata,
            )
        }
        _ => return Err(gain_map_format_error(&format)),
    };

    if let Some(value) =
        options::str_choice_opt(options_dict, "color_space", COLOR_ENCODING_CHOICES)?
    {
        map.color_encoding = value;
    }
    if let Some(value) = options::str_choice_opt(
        options_dict,
        "alternate_color_space",
        COLOR_ENCODING_CHOICES,
    )? {
        map.alternate_color_encoding = Some(value);
    }
    if let Some(value) = options::bytes_opt(options_dict, "alternate_icc_profile")? {
        if value.is_empty() {
            return Err(PyValueError::new_err(
                "alternate_icc_profile must not be empty",
            ));
        }
        map.alternate_icc_profile = Some(value);
    }
    if let Some(distance) = options::f32_opt(options_dict, "distance")? {
        if !distance.is_finite() || distance <= 0.0 {
            return Err(PyValueError::new_err(
                "gain_map distance must be a finite positive number",
            ));
        }
        map.distance = Some(distance);
    }
    if let Some(value) = options::bool_opt(options_dict, "lossless")? {
        map.lossless = value;
    }
    Ok(map)
}

fn identity_gain_map_metadata() -> PyResult<IsoGainMap> {
    IsoGainMap::from_floats(&GainMapFloats::default())
        .map_err(|error| PyValueError::new_err(format!("invalid gain map metadata: {error}")))
}

fn parse_gain_map_metadata(object: &Bound<'_, PyAny>) -> PyResult<IsoGainMap> {
    let options_dict = options::as_dict(object, "gain_map metadata")?;
    options::check_unknown(options_dict, GAIN_MAP_METADATA_KEYS, "gain_map metadata")?;

    if let Some(raw) = options::bytes_opt(options_dict, "raw")?
        && !raw.is_empty()
    {
        return IsoGainMap::from_metadata(&raw)
            .map_err(|error| PyValueError::new_err(format!("invalid gain map metadata: {error}")));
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

    IsoGainMap::from_floats(&floats)
        .map_err(|error| PyValueError::new_err(format!("invalid gain map metadata: {error}")))
}
