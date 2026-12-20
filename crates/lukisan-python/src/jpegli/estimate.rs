//! Quality estimation for JPEG files delegated to `lukisan::jpegli`.

use std::path::PathBuf;

use lukisan::jpegli::QualityEstimate;
use pyo3::prelude::*;

use crate::errors;

fn unpack(estimate: QualityEstimate) -> (Option<u8>, &'static str, Option<f32>, bool) {
    (
        estimate.quality,
        estimate.table,
        estimate.distance,
        estimate.xyb,
    )
}

#[pyfunction]
pub(crate) fn estimate_jpeg_quality(
    py: Python<'_>,
    data: &[u8],
) -> PyResult<(Option<u8>, &'static str, Option<f32>, bool)> {
    let estimate =
        lukisan::estimate_jpeg_quality(data).map_err(|error| errors::map_error(py, error))?;
    Ok(unpack(estimate))
}

#[pyfunction]
pub(crate) fn estimate_jpeg_quality_path(
    py: Python<'_>,
    path: PathBuf,
) -> PyResult<(Option<u8>, &'static str, Option<f32>, bool)> {
    let estimate = py
        .detach(|| lukisan::estimate_jpeg_quality_file(&path))
        .map_err(|error| errors::map_path_error(py, error, &path))?;
    Ok(unpack(estimate))
}
