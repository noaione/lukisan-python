//! Fast lossless JPEG XL encoding delegated to `lukisan::jxl`.

use lukisan::SampleType;
use lukisan::jxl::{
    FAST_LOSSLESS_FORMAT_NAMES, FastLosslessEncoder, FastLosslessFormat, FastLosslessOptions,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::jxl::config::{
    COLOR_ENCODING_CHOICES, INTENT_CHOICES, ORIENTATION_CHOICES, PRIMARIES_CHOICES,
    TRANSFER_CHOICES, WHITE_POINT_CHOICES,
};
use crate::options;

const FAST_LOSSLESS_KEYS: &[&str] = &[
    "format",
    "alpha_premultiplied",
    "orientation",
    "color_space",
    "white_point",
    "primaries",
    "transfer_function",
    "rendering_intent",
    "intrinsic_size",
    "icc_profile",
    "exif",
    "xmp",
];

#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_fast_lossless(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the fast lossless options")?;
    options::check_unknown(options_dict, FAST_LOSSLESS_KEYS, "fast lossless")?;

    let format_name =
        options::str_opt(options_dict, "format")?.unwrap_or_else(|| "rgb8".to_string());
    let format = FastLosslessFormat::parse(&options::normalize(&format_name)).ok_or_else(|| {
        PyValueError::new_err(format!(
            "invalid value '{format_name}' for option 'format'; expected one of: {}",
            FAST_LOSSLESS_FORMAT_NAMES.join(", ")
        ))
    })?;

    let intrinsic_size =
        match options::get(options_dict, "intrinsic_size")? {
            Some(value) => Some(value.extract::<(usize, usize)>().map_err(|_| {
                PyValueError::new_err("intrinsic_size must be a 2-tuple of integers")
            })?),
            None => None,
        };

    let opts = FastLosslessOptions {
        format,
        alpha_premultiplied: options::bool_opt(options_dict, "alpha_premultiplied")?,
        orientation: options::str_choice_opt(options_dict, "orientation", ORIENTATION_CHOICES)?,
        color_space: options::str_choice_opt(options_dict, "color_space", COLOR_ENCODING_CHOICES)?,
        white_point: options::str_choice_opt(options_dict, "white_point", WHITE_POINT_CHOICES)?,
        primaries: options::str_choice_opt(options_dict, "primaries", PRIMARIES_CHOICES)?,
        transfer_function: options::str_choice_opt(
            options_dict,
            "transfer_function",
            TRANSFER_CHOICES,
        )?,
        rendering_intent: options::str_choice_opt(
            options_dict,
            "rendering_intent",
            INTENT_CHOICES,
        )?,
        intrinsic_size,
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        exif: options::bytes_opt(options_dict, "exif")?,
        xmp: options::bytes_opt(options_dict, "xmp")?,
    };

    let encoder = FastLosslessEncoder::new(opts).map_err(|error| errors::map_error(py, error))?;
    let expected = encoder
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;

    let bytes = match encoder.format().sample_type() {
        SampleType::U8 => buffer::with_u8(py, data, expected, move |pixels| {
            encoder.encode_u8(pixels, width, height)
        })?,
        SampleType::U16 => buffer::with_u16(py, data, expected, move |pixels| {
            encoder.encode_u16(pixels, width, height)
        })?,
        _ => unreachable!("FastLosslessFormat only uses U8 or U16"),
    };
    let bytes = bytes.map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &bytes).unbind())
}
