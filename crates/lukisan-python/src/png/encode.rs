//! lukisan-python entry point for PNG encoding.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::options;
use crate::png::config;

#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_png(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the png options")?;
    let encoder = config::parse_encoder(py, options_dict)?;
    let expected = encoder
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;

    let output = if encoder.bit_depth() <= 8 {
        buffer::with_u8(py, data, expected, |pixels| {
            encoder.encode_u8(pixels, width, height)
        })?
    } else {
        buffer::with_u16(py, data, expected, |pixels| {
            encoder.encode_u16(pixels, width, height)
        })?
    };
    let output = output.map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &output).unbind())
}
