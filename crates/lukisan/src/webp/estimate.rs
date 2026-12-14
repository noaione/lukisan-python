//! Quality estimation for WebP files.

use std::path::PathBuf;

use libwebp_bridge::WebpError;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::source;

/// Converts a bridge estimate into the tuple the Python wrapper unpacks.
fn unpack(estimate: libwebp_bridge::WebpEstimate) -> (bool, u8, Vec<u8>, Option<f32>) {
    (
        estimate.lossless,
        estimate.base_q,
        estimate.segment_q,
        estimate.quality,
    )
}

/// Reads (lossless, base y_ac_qi, per-segment quantizer indices, quality) from a WebP file's VP8 frame header.
#[pyfunction]
pub(crate) fn estimate_webp_quantizers(
    py: Python<'_>,
    data: &[u8],
) -> PyResult<(bool, u8, Vec<u8>, Option<f32>)> {
    let estimate = py
        .detach(|| libwebp_bridge::estimate_webp(data))
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(unpack(estimate))
}

/// Reads the same values from a WebP file, loading only the first partition.
#[pyfunction]
pub(crate) fn estimate_webp_quantizers_path(
    py: Python<'_>,
    path: PathBuf,
) -> PyResult<(bool, u8, Vec<u8>, Option<f32>)> {
    let estimate = py
        .detach(|| libwebp_bridge::estimate_webp_file(&path))
        .map_err(|error| match error {
            WebpError::Io { kind, message } => source::io_error(kind, message, &path),
            other => PyValueError::new_err(other.to_string()),
        })?;
    Ok(unpack(estimate))
}
