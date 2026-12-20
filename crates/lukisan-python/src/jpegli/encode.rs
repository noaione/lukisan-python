//! lukisan-python entry point for jpegli JPEG encoding.

use lukisan::SampleType;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::jpegli::config;
use crate::options;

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
    let encoder = config::parse_encoder(py, options_dict, width, height)?;
    let expected = encoder
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;

    let bytes = match encoder.format().sample_type() {
        SampleType::U8 => {
            buffer::with_u8(py, data, expected, move |pixels| encoder.encode_u8(pixels))?
        }
        SampleType::U16 => {
            buffer::with_u16(py, data, expected, move |pixels| encoder.encode_u16(pixels))?
        }
        SampleType::F32 => {
            buffer::with_f32(py, data, expected, move |pixels| encoder.encode_f32(pixels))?
        }
        _ => unreachable!("JpegFormat only uses U8, U16, or F32"),
    };
    let output = bytes.map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &output).unbind())
}
