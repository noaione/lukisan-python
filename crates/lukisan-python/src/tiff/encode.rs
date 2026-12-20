//! lukisan-python entry point for TIFF encoding.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer::{self, InputSample};
use crate::errors;
use crate::options;
use crate::tiff::config;

#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_tiff(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the tiff options")?;
    let encoder = config::parse_encoder(py, options_dict)?;
    let expected = encoder
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;
    let sample = InputSample::of(data)?;

    let output = match (encoder.bit_depth(), sample) {
        (8, InputSample::U8) => buffer::with_u8(py, data, expected, |pixels| {
            encoder.encode(pixels, width, height)
        })?,
        (8, InputSample::I8) => buffer::with_i8(py, data, expected, |pixels| {
            encoder.encode(pixels, width, height)
        })?,
        (16, InputSample::U16) => buffer::with_u16(py, data, expected, |pixels| {
            encoder.encode(pixels, width, height)
        })?,
        (16, InputSample::I16) => buffer::with_i16(py, data, expected, |pixels| {
            encoder.encode(pixels, width, height)
        })?,
        (32, InputSample::U32) => buffer::with_u32(py, data, expected, |pixels| {
            encoder.encode(pixels, width, height)
        })?,
        (32, InputSample::I32) => buffer::with_i32(py, data, expected, |pixels| {
            encoder.encode(pixels, width, height)
        })?,
        (32, InputSample::F32) => buffer::with_f32(py, data, expected, |pixels| {
            encoder.encode(pixels, width, height)
        })?,
        (depth, sample) => {
            return Err(PyTypeError::new_err(format!(
                "bit_depth {depth} cannot take {} samples",
                sample.label()
            )));
        }
    };
    let output = output.map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &output).unbind())
}
