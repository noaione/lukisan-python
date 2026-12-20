//! lukisan entry point for JPEG XL encoding.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::jxl::config::JxlSettings;
use crate::options;
use crate::sample::SampleType;

/// Encodes an interleaved pixel buffer into a JPEG XL codestream.
#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_jxl(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the jixel options")?;
    let settings = JxlSettings::parse(options_dict)?;

    if width == 0 || height == 0 {
        return Err(PyValueError::new_err("width and height must be non-zero"));
    }
    if width > (1 << 30) - 1 || height > (1 << 30) - 1 {
        return Err(PyValueError::new_err(
            "image dimensions must not exceed 1073741823",
        ));
    }
    let expected = width
        .checked_mul(height)
        .and_then(|samples| samples.checked_mul(settings.format.channels()))
        .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))?;

    let bytes = match settings.format.sample() {
        SampleType::U8 => buffer::with_u8(py, data, expected, move |pixels| {
            settings.encode_u8(pixels, width, height)
        })?,
        SampleType::U16 => buffer::with_u16(py, data, expected, move |pixels| {
            settings.encode_u16(pixels, width, height)
        })?,
        SampleType::F32 => buffer::with_f32(py, data, expected, move |pixels| {
            settings.encode_f32(pixels, width, height)
        })?,
    };
    let bytes = bytes.map_err(|error| errors::jxl(error.to_string()))?;
    Ok(PyBytes::new(py, &bytes).unbind())
}
