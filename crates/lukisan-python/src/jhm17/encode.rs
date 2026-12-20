//! lukisan-python entry point for jhm17 JPEG encoding.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::jhm17::config;
use crate::options;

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
    let encoder = config::parse_encoder(py, options_dict)?;
    let expected = encoder
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;

    let output = buffer::with_u8(py, data, expected, move |pixels| {
        encoder.encode(pixels, width, height)
    })?;
    let output = output.map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &output).unbind())
}
