//! lukisan entry point for JPEG encoding.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use jpegli_bridge::JpegError;

use crate::buffer;
use crate::errors;
use crate::jpegli::config::JpegSettings;
use crate::options;
use crate::sample::SampleType;

pub(crate) fn map_error(py: Python<'_>, error: JpegError) -> PyErr {
    match error {
        JpegError::Jpegli { code, message } => errors::jpegli(py, code, message),
        other => PyValueError::new_err(other.to_string()),
    }
}

/// Encodes an interleaved pixel buffer into a baseline or progressive JPEG.
#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_jpeg(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the jpegli options")?;
    let settings = JpegSettings::parse(options_dict, width, height)?;

    if width == 0 || height == 0 {
        return Err(PyValueError::new_err("width and height must be non-zero"));
    }
    if width > 65500 || height > 65500 {
        return Err(PyValueError::new_err(
            "image dimensions must not exceed 65500",
        ));
    }
    let expected = width
        .checked_mul(height)
        .and_then(|samples| samples.checked_mul(settings.format.channels()))
        .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))?;

    let bytes = match settings.format.sample() {
        SampleType::U8 => {
            buffer::with_u8(py, data, expected, move |pixels| settings.encode_u8(pixels))?
        }
        SampleType::U16 => buffer::with_u16(py, data, expected, move |pixels| {
            settings.encode_u16(pixels)
        })?,
        SampleType::F32 => buffer::with_f32(py, data, expected, move |pixels| {
            settings.encode_f32(pixels)
        })?,
    };
    let output = bytes.map_err(|error| map_error(py, error))?;
    Ok(PyBytes::new(py, &output.data).unbind())
}
