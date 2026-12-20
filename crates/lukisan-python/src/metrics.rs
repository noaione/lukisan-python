//! Perceptual quality metrics over decoded RGB images.
//!
//! These work on plain interleaved sRGB samples, so they are encoder agnostic:
//! score jixel output, jpegli output, or an image decoded from anywhere else.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use ssimu2_lite::{Error as MetricError, RgbImage};

use crate::buffer;

/// Formats accepted by the metric entry points.
const METRIC_FORMATS: &[&str] = &["rgb8", "rgb16", "rgb_f32"];

/// Computes SSIMULACRA2 between two interleaved RGB images.
///
/// The score is 100 for identical images and lower for worse ones; roughly 90
/// is visually lossless, 70 is high quality and 50 is medium. Both images must
/// have the same dimensions and be at least 8x8 pixels.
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
    let stride = width
        .checked_mul(3)
        .ok_or_else(|| PyValueError::new_err("width * channels overflows"))?;
    let samples = width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(3))
        .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))?;

    let outcome = match format {
        "rgb8" => {
            buffer::with_two_u8(py, reference, distorted, samples, |reference, distorted| {
                compare(
                    RgbImage::srgb8(reference, width, height, stride),
                    RgbImage::srgb8(distorted, width, height, stride),
                )
            })?
        }
        "rgb16" => {
            buffer::with_two_u16(py, reference, distorted, samples, |reference, distorted| {
                compare(
                    RgbImage::srgb16(reference, width, height, stride),
                    RgbImage::srgb16(distorted, width, height, stride),
                )
            })?
        }
        "rgb_f32" => {
            buffer::with_two_f32(py, reference, distorted, samples, |reference, distorted| {
                compare(
                    RgbImage::srgb_f32(reference, width, height, stride),
                    RgbImage::srgb_f32(distorted, width, height, stride),
                )
            })?
        }
        other => {
            return Err(PyValueError::new_err(format!(
                "invalid value '{other}' for option 'format'; expected one of: {}",
                METRIC_FORMATS.join(", ")
            )));
        }
    };

    outcome.map_err(|error| PyValueError::new_err(format!("ssimulacra2 failed: {error}")))
}

/// Builds both views and compares them, keeping the metric errors intact.
fn compare<'a, 'b>(
    reference: Result<RgbImage<'a>, MetricError>,
    distorted: Result<RgbImage<'b>, MetricError>,
) -> Result<f64, MetricError> {
    ssimu2_lite::compare(reference?, distorted?)
}

/// Registers the metric entry points on the module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(ssimulacra2, module)?)?;
    Ok(())
}
