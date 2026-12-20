//! Quality estimation for WebP files delegated to `lukisan::webp`.

use std::path::PathBuf;

use lukisan::webp::WebpEstimate;
use pyo3::prelude::*;

use crate::errors;

fn unpack(estimate: WebpEstimate) -> (bool, u8, Vec<u8>, Option<f32>) {
    (
        estimate.lossless,
        estimate.base_q,
        estimate.segment_q,
        estimate.quality,
    )
}

#[pyfunction]
pub(crate) fn estimate_webp_quantizers(
    py: Python<'_>,
    data: &[u8],
) -> PyResult<(bool, u8, Vec<u8>, Option<f32>)> {
    let estimate = py
        .detach(|| lukisan::estimate_webp_quantizers(data))
        .map_err(|error| errors::map_error(py, error))?;
    Ok(unpack(estimate))
}

#[pyfunction]
pub(crate) fn estimate_webp_quantizers_path(
    py: Python<'_>,
    path: PathBuf,
) -> PyResult<(bool, u8, Vec<u8>, Option<f32>)> {
    let estimate = py
        .detach(|| lukisan::estimate_webp_quantizers_file(&path))
        .map_err(|error| errors::map_path_error(py, error, &path))?;
    Ok(unpack(estimate))
}
