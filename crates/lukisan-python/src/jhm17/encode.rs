//! lukisan entry point for the jhm17 JPEG encoder.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::jhm17::config::Jhm17Settings;
use crate::options;

/// Encodes an interleaved 8-bit pixel buffer into a JPEG with jhm17.
#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_jhm17(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the jhm17 options")?;
    let settings = Jhm17Settings::parse(options_dict, width, height)?;

    if width == 0 || height == 0 {
        return Err(PyValueError::new_err("width and height must be non-zero"));
    }
    if width > 65535 || height > 65535 {
        return Err(PyValueError::new_err(
            "image dimensions must not exceed 65535",
        ));
    }
    let expected = width
        .checked_mul(height)
        .and_then(|samples| samples.checked_mul(settings.format.channels()))
        .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))?;
    let width = u16::try_from(width)
        .map_err(|_| PyValueError::new_err("width does not fit into 16 bits"))?;
    let height = u16::try_from(height)
        .map_err(|_| PyValueError::new_err("height does not fit into 16 bits"))?;

    // jhm17 writes into any std::io::Write, so the encode fills a Vec with the
    // GIL released and the bytes are copied out once afterwards.
    let output = buffer::with_u8(py, data, expected, move |pixels| {
        settings.encode(pixels, width, height)
    })?;
    let output = output.map_err(|error| errors::jhm17(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}
