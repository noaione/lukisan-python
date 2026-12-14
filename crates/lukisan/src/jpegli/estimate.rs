//! Quality estimation for JPEG files.

use std::path::PathBuf;

use jpegli_bridge::JpegError;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::source;

/// Converts a bridge estimate into the tuple the Python wrapper unpacks.
fn unpack(
    estimate: jpegli_bridge::QualityEstimate,
) -> (Option<u8>, &'static str, Option<f32>, bool) {
    (
        estimate.quality,
        estimate.table,
        estimate.distance,
        estimate.xyb,
    )
}

/// Estimates (quality, table, distance, xyb) from a JPEG's quantization tables.
#[pyfunction]
pub(crate) fn estimate_jpeg_quality(
    data: &[u8],
) -> PyResult<(Option<u8>, &'static str, Option<f32>, bool)> {
    let estimate = jpegli_bridge::estimate_quality(data)
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(unpack(estimate))
}

/// Estimates the same values from a JPEG file, reading only its header segments.
#[pyfunction]
pub(crate) fn estimate_jpeg_quality_path(
    py: Python<'_>,
    path: PathBuf,
) -> PyResult<(Option<u8>, &'static str, Option<f32>, bool)> {
    let estimate = py
        .detach(|| jpegli_bridge::estimate_quality_file(&path))
        .map_err(|error| match error {
            JpegError::Io { kind, message } => source::io_error(kind, message, &path),
            other => PyValueError::new_err(other.to_string()),
        })?;
    Ok(unpack(estimate))
}
