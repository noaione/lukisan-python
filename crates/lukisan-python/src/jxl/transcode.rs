//! Lossless JPEG to JPEG XL transcoding.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use crate::buffer;
use crate::errors;
use crate::jxl::brotli::BrotliCodec;
use crate::jxl::config::SPEED_CHOICES;
use crate::options;

const TRANSCODE_KEYS: &[&str] = &[
    "jpeg_reconstruction",
    "num_threads",
    "speed",
    "brotli_metadata",
    "brotli_quality",
    "brotli_lgwin",
];

fn parse_brotli(options_dict: &Bound<'_, PyDict>) -> PyResult<BrotliCodec> {
    let quality = options::u8_opt(options_dict, "brotli_quality")?.unwrap_or(9);
    let lgwin = options::u8_opt(options_dict, "brotli_lgwin")?.unwrap_or(22);
    if quality > 11 {
        return Err(PyValueError::new_err("brotli_quality must be in 0..=11"));
    }
    if !(10..=24).contains(&lgwin) {
        return Err(PyValueError::new_err("brotli_lgwin must be in 10..=24"));
    }
    Ok(BrotliCodec {
        quality: i32::from(quality),
        lgwin: i32::from(lgwin),
    })
}

/// Losslessly transcodes a JPEG file into JPEG XL.
#[pyfunction]
#[pyo3(signature = (jpeg, options))]
pub(crate) fn transcode_jpeg_lossless(
    py: Python<'_>,
    jpeg: &Bound<'_, PyAny>,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the transcode options")?;
    options::check_unknown(options_dict, TRANSCODE_KEYS, "transcode")?;

    let mut config = jixel::JpegTranscodeConfig {
        num_threads: options::usize_opt(options_dict, "num_threads")?
            .unwrap_or(1)
            .max(1),
        ..Default::default()
    };
    if let Some(value) = options::bool_opt(options_dict, "jpeg_reconstruction")? {
        config.jpeg_reconstruction = value;
    }
    if let Some(speed) = options::str_choice_opt(options_dict, "speed", SPEED_CHOICES)? {
        config.speed = speed;
    }
    if options::bool_opt(options_dict, "brotli_metadata")?.unwrap_or(false) {
        config.brotli_compression = Some(Box::new(parse_brotli(options_dict)?));
    }

    let input = buffer::bytes_of(jpeg, "the JPEG input")?;
    let bytes = py
        .detach(|| jixel::encode_jpeg_lossless_with_config(&input, &config))
        .map_err(|error| errors::jxl(error.to_string()))?;
    Ok(PyBytes::new(py, &bytes).unbind())
}
