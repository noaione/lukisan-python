//! Perceptual quality metrics over decoded RGB or grayscale images.

use lukisan::MetricFormat;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::buffer;
use crate::errors;

const METRIC_FORMATS: &[&str] = &["rgb8", "rgb16", "rgb_f32", "gray8", "gray16", "gray_f32"];

/// Computes SSIMULACRA2 between two interleaved RGB or single-channel images.
#[pyfunction]
#[pyo3(signature = (reference, distorted, width, height, *, format = "rgb8"))]
fn ssimulacra2(
    py: Python<'_>,
    reference: &Bound<'_, PyAny>,
    distorted: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    format: &str,
) -> PyResult<f64> {
    if width == 0 || height == 0 {
        return Err(PyValueError::new_err("width and height must be non-zero"));
    }
    let format = MetricFormat::parse(format).ok_or_else(|| {
        PyValueError::new_err(format!(
            "invalid value '{format}' for option 'format'; expected one of: {}",
            METRIC_FORMATS.join(", ")
        ))
    })?;
    let samples = width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(format.channels()))
        .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))?;

    let outcome = match format {
        MetricFormat::Rgb8 => {
            buffer::with_two_u8(py, reference, distorted, samples, |reference, distorted| {
                lukisan::ssimulacra2(reference, distorted, width, height)
            })?
        }
        MetricFormat::Rgb16 => {
            buffer::with_two_u16(py, reference, distorted, samples, |reference, distorted| {
                lukisan::ssimulacra2(reference, distorted, width, height)
            })?
        }
        MetricFormat::RgbF32 => {
            buffer::with_two_f32(py, reference, distorted, samples, |reference, distorted| {
                lukisan::ssimulacra2(reference, distorted, width, height)
            })?
        }
        MetricFormat::Gray8 => {
            buffer::with_two_u8(py, reference, distorted, samples, |reference, distorted| {
                lukisan::ssimulacra2_gray(reference, distorted, width, height)
            })?
        }
        MetricFormat::Gray16 => {
            buffer::with_two_u16(py, reference, distorted, samples, |reference, distorted| {
                lukisan::ssimulacra2_gray(reference, distorted, width, height)
            })?
        }
        MetricFormat::GrayF32 => {
            buffer::with_two_f32(py, reference, distorted, samples, |reference, distorted| {
                lukisan::ssimulacra2_gray(reference, distorted, width, height)
            })?
        }
    };

    outcome.map_err(|error| errors::map_error(py, error))
}

/// Registers the metric entry points on the module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(ssimulacra2, module)?)?;
    Ok(())
}
