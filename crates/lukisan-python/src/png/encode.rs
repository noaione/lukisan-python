//! lukisan entry point for the PNG encoder.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::options;
use crate::png::config::{PngSettings, Samples};

/// Rejects samples the depth or the palette cannot hold.
fn check_range<T: Copy + Into<u32>>(pixels: &[T], limit: u32) -> PyResult<()> {
    if pixels.iter().any(|&sample| sample.into() > limit) {
        return Err(PyValueError::new_err(format!(
            "pixel values must be in 0..={limit}"
        )));
    }
    Ok(())
}

/// Encodes an interleaved pixel buffer into a PNG file.
///
/// Depths up to 8 take a buffer of bytes (palette indices for "indexed"); 10,
/// 12 and 16-bit input is 16-bit samples. Values must be below 2^depth.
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
    let settings = PngSettings::parse(options_dict)?;
    let expected = settings.check_size(width, height)?;
    // check_size bounds both dimensions to 31 bits.
    let (w, h) = (width as u32, height as u32);

    let limit = settings.limit();
    let output = if settings.bit_depth <= 8 {
        buffer::with_u8(py, data, expected, |pixels| {
            // Every byte is valid at the full 8-bit range, so skip the scan.
            if limit < 255 {
                check_range(pixels, limit)?;
            }
            Ok::<_, PyErr>(settings.encode(Samples::Eight(pixels), w, h))
        })??
    } else {
        buffer::with_u16(py, data, expected, |pixels| {
            check_range(pixels, limit)?;
            Ok::<_, PyErr>(settings.encode(Samples::Wide(pixels), w, h))
        })??
    };
    let output = output.map_err(|error| errors::png(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}
