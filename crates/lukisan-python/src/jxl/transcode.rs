//! Lossless JPEG to JPEG XL transcoding delegated to `lukisan::jxl`.

use lukisan::jxl::TranscodeOptions;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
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

#[pyfunction]
#[pyo3(signature = (jpeg, options))]
pub(crate) fn transcode_jpeg_lossless(
    py: Python<'_>,
    jpeg: &Bound<'_, PyAny>,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the transcode options")?;
    options::check_unknown(options_dict, TRANSCODE_KEYS, "transcode")?;

    let opts = TranscodeOptions {
        jpeg_reconstruction: options::bool_opt(options_dict, "jpeg_reconstruction")?,
        num_threads: options::usize_opt(options_dict, "num_threads")?,
        speed: options::str_choice_opt(options_dict, "speed", SPEED_CHOICES)?,
        brotli_metadata: options::bool_opt(options_dict, "brotli_metadata")?.unwrap_or(false),
        brotli_quality: options::u8_opt(options_dict, "brotli_quality")?,
        brotli_lgwin: options::u8_opt(options_dict, "brotli_lgwin")?,
    };

    let input = buffer::bytes_of(jpeg, "the JPEG input")?;
    let bytes = py
        .detach(|| lukisan::transcode_jpeg_lossless(&input, &opts))
        .map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &bytes).unbind())
}
