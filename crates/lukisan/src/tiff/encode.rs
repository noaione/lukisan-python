//! lukisan entry point for the TIFF encoder.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer::{self, InputSample};
use crate::errors;
use crate::options;
use crate::tiff::config::{Samples, TiffSettings};

/// Encodes an interleaved pixel buffer into a TIFF file.
///
/// bit_depth 8 takes 8-bit samples, 16 takes 16-bit samples and 32 takes
/// float, unsigned or signed samples; the buffer's dtype picks which.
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
    let settings = TiffSettings::parse(options_dict)?;
    let expected = settings.check_size(width, height)?;
    let sample = InputSample::of(data)?;
    if settings.uses_predictor() && sample.is_float() {
        return Err(PyValueError::new_err(
            "option 'predictor' needs integer samples",
        ));
    }
    // check_size bounds both dimensions to 32 bits.
    let (w, h) = (width as u32, height as u32);

    let output = match (settings.bit_depth, sample) {
        (8, InputSample::U8) => buffer::with_u8(py, data, expected, |pixels| {
            settings.encode(Samples::Eight(pixels), w, h)
        })?,
        (8, InputSample::I8) => buffer::with_i8(py, data, expected, |pixels| {
            settings.encode(Samples::SignedEight(pixels), w, h)
        })?,
        (16, InputSample::U16) => buffer::with_u16(py, data, expected, |pixels| {
            settings.encode(Samples::Sixteen(pixels), w, h)
        })?,
        (16, InputSample::I16) => buffer::with_i16(py, data, expected, |pixels| {
            settings.encode(Samples::SignedSixteen(pixels), w, h)
        })?,
        (32, InputSample::U32) => buffer::with_u32(py, data, expected, |pixels| {
            settings.encode(Samples::ThirtyTwo(pixels), w, h)
        })?,
        (32, InputSample::I32) => buffer::with_i32(py, data, expected, |pixels| {
            settings.encode(Samples::SignedThirtyTwo(pixels), w, h)
        })?,
        (32, InputSample::F32) => buffer::with_f32(py, data, expected, |pixels| {
            settings.encode(Samples::Float(pixels), w, h)
        })?,
        (depth, sample) => {
            return Err(PyTypeError::new_err(format!(
                "bit_depth {depth} cannot take {} samples",
                sample.label()
            )));
        }
    };
    let output = output.map_err(|error| errors::tiff(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}
