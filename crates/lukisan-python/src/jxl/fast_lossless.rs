//! Fast lossless JPEG XL encoding (jixel's fast-lossless path).

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use jixel::FlMeta;

use crate::buffer;
use crate::errors;
use crate::jxl::config::{
    COLOR_ENCODING_CHOICES, INTENT_CHOICES, ORIENTATION_CHOICES, PRIMARIES_CHOICES,
    TRANSFER_CHOICES, WHITE_POINT_CHOICES,
};
use crate::options;
use crate::sample::SampleType;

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

struct FastLosslessFormat {
    channels: usize,
    alpha: bool,
    bits: u8,
    sample: SampleType,
}

fn parse_fast_lossless_format(value: &str) -> PyResult<FastLosslessFormat> {
    let normalized = options::normalize(value);
    let (channels, alpha) = match normalized.as_str() {
        "gray8" | "gray10" | "gray12" | "gray16" => (1, false),
        "graya8" | "graya10" | "graya12" | "graya16" => (2, true),
        "rgb8" | "rgb10" | "rgb12" | "rgb16" => (3, false),
        "rgba8" | "rgba10" | "rgba12" | "rgba16" => (4, true),
        _ => {
            return Err(PyValueError::new_err(format!(
                "invalid value '{value}' for option 'format'; expected one of: rgb8, rgba8, gray8, graya8, rgb10, rgba10, gray10, graya10, rgb12, rgba12, gray12, graya12, rgb16, rgba16, gray16, graya16"
            )));
        }
    };
    let (bits, sample) = if normalized.ends_with('8') {
        (8, SampleType::U8)
    } else if normalized.ends_with("10") {
        (10, SampleType::U16)
    } else if normalized.ends_with("12") {
        (12, SampleType::U16)
    } else {
        (16, SampleType::U16)
    };
    Ok(FastLosslessFormat {
        channels,
        alpha,
        bits,
        sample,
    })
}

/// Fast lossless JPEG XL encoding through jixel's fast-lossless path.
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

    if width == 0 || height == 0 {
        return Err(PyValueError::new_err("width and height must be non-zero"));
    }

    let format_name =
        options::str_opt(options_dict, "format")?.unwrap_or_else(|| "rgb8".to_string());
    let format = parse_fast_lossless_format(&format_name)?;
    let expected = width
        .checked_mul(height)
        .and_then(|samples| samples.checked_mul(format.channels))
        .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))?;

    let mut meta =
        match options::str_choice_opt(options_dict, "color_space", COLOR_ENCODING_CHOICES)? {
            Some(encoding) => FlMeta {
                white_point: encoding.white_point,
                primaries: encoding.primaries,
                transfer: encoding.transfer,
                rendering_intent: encoding.rendering_intent,
                ..FlMeta::default()
            },
            None => FlMeta::default(),
        };
    if let Some(value) = options::str_choice_opt(options_dict, "white_point", WHITE_POINT_CHOICES)?
    {
        meta.white_point = value;
    }
    if let Some(value) = options::str_choice_opt(options_dict, "primaries", PRIMARIES_CHOICES)? {
        meta.primaries = value;
    }
    if let Some(value) =
        options::str_choice_opt(options_dict, "transfer_function", TRANSFER_CHOICES)?
    {
        meta.transfer = value;
    }
    if let Some(value) = options::str_choice_opt(options_dict, "rendering_intent", INTENT_CHOICES)?
    {
        meta.rendering_intent = value;
    }
    if let Some(value) = options::str_choice_opt(options_dict, "orientation", ORIENTATION_CHOICES)?
    {
        meta.orientation = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "alpha_premultiplied")? {
        meta.alpha_premultiplied = value;
    }
    if let Some(value) = options::get(options_dict, "intrinsic_size")? {
        let (x, y) = value
            .extract::<(usize, usize)>()
            .map_err(|_| PyValueError::new_err("intrinsic_size must be a 2-tuple of integers"))?;
        if x == 0 || y == 0 {
            return Err(PyValueError::new_err(
                "intrinsic_size values must be greater than zero",
            ));
        }
        meta.intrinsic_size = Some((x, y));
    }
    if let Some(value) = options::bytes_opt(options_dict, "icc_profile")? {
        meta.icc = Some(value);
    }
    if let Some(value) = options::bytes_opt(options_dict, "exif")? {
        meta.exif = Some(value);
    }
    if let Some(value) = options::bytes_opt(options_dict, "xmp")? {
        meta.xmp = Some(value);
    }

    let color_space = if format.channels >= 3 {
        jixel::ColorSpace::Rgb
    } else {
        jixel::ColorSpace::Gray
    };
    let alpha = format.alpha;
    let bits = u32::from(format.bits);

    let bytes = match format.sample {
        SampleType::U8 => buffer::with_u8(py, data, expected, move |pixels| {
            jixel::encode_fast_lossless(pixels, width, height, color_space, alpha, &meta)
        })?,
        SampleType::U16 => buffer::with_u16(py, data, expected, move |pixels| {
            jixel::encode_fast_lossless_u16(pixels, width, height, color_space, alpha, bits, &meta)
        })?,
        SampleType::F32 => {
            return Err(PyValueError::new_err(
                "fast lossless encoding does not support float formats",
            ));
        }
    };
    let bytes = bytes.map_err(|error| errors::jxl(error.to_string()))?;
    Ok(PyBytes::new(py, &bytes).unbind())
}
