//! lukisan-python entry point for JPEG XL encoding.

use lukisan::SampleType;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::jxl::config;
use crate::options;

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
    let encoder = config::parse_encoder(py, options_dict)?;
    let expected = encoder
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;

    let bytes = match encoder.format().sample_type() {
        SampleType::U8 => buffer::with_u8(py, data, expected, move |pixels| {
            encoder.encode_u8(pixels, width, height)
        })?,
        SampleType::U16 => buffer::with_u16(py, data, expected, move |pixels| {
            encoder.encode_u16(pixels, width, height)
        })?,
        SampleType::F32 => buffer::with_f32(py, data, expected, move |pixels| {
            encoder.encode_f32(pixels, width, height)
        })?,
        _ => unreachable!("JxlFormat only uses U8, U16, or F32"),
    };
    let bytes = bytes.map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &bytes).unbind())
}
