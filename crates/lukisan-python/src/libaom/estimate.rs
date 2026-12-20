//! Quality estimation for AVIF files delegated to `lukisan::libaom`.

use std::path::PathBuf;

use lukisan::libaom::AvifEncoder;
use pyo3::prelude::*;

use crate::errors;
use crate::libaom::config::TUNE_CHOICES;
use crate::options;

const ENCODER_CHOICES: &[(&str, AvifEncoder)] = &[
    ("libaom", AvifEncoder::Libaom),
    ("maroontree", AvifEncoder::Maroontree),
];

#[pyfunction]
#[pyo3(signature = (data, encoder, tune))]
pub(crate) fn estimate_avif_quality(
    py: Python<'_>,
    data: &[u8],
    encoder: &str,
    tune: &str,
) -> PyResult<(u8, u8, (u8, u8))> {
    let encoder = options::choice(encoder, "encoder", ENCODER_CHOICES)?;
    let tune = options::choice(tune, "tune", TUNE_CHOICES)?;
    let estimate = py
        .detach(|| lukisan::estimate_avif_quality(data, encoder, tune))
        .map_err(|error| errors::map_error(py, error))?;
    Ok((estimate.base_q_idx, estimate.quantizer, estimate.quality))
}

#[pyfunction]
#[pyo3(signature = (path, encoder, tune))]
pub(crate) fn estimate_avif_quality_path(
    py: Python<'_>,
    path: PathBuf,
    encoder: &str,
    tune: &str,
) -> PyResult<(u8, u8, (u8, u8))> {
    let encoder = options::choice(encoder, "encoder", ENCODER_CHOICES)?;
    let tune = options::choice(tune, "tune", TUNE_CHOICES)?;
    let estimate = py
        .detach(|| lukisan::estimate_avif_quality_file(&path, encoder, tune))
        .map_err(|error| errors::map_path_error(py, error, &path))?;
    Ok((estimate.base_q_idx, estimate.quantizer, estimate.quality))
}
