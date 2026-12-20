//! JPEG (jpegli) encoder bindings.

mod config;
mod encode;
mod estimate;
mod formats;
mod optimize;

use jpegli_bridge::Scan;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;

/// Parses a Python list/tuple of `(components, ss, se, ah, al)` scan entries.
pub(crate) fn parse_scan_script(value: &Bound<'_, PyAny>) -> PyResult<Vec<Scan>> {
    let parsed = value
        .extract::<Vec<(Vec<u8>, u8, u8, u8, u8)>>()
        .map_err(|_| {
            PyTypeError::new_err(
                "option 'scan_script' must be a list of (components, ss, se, ah, al) tuples",
            )
        })?;
    Ok(parsed
        .into_iter()
        .map(|(components, ss, se, ah, al)| Scan {
            components,
            spectral: (ss, se),
            approximation: (ah, al),
        })
        .collect())
}

/// Returns (jpegli version, libjpeg ABI version, git sha) of the JPEG encoder.
#[pyfunction]
fn jpegli_version() -> (String, u32, Option<&'static str>) {
    let version = jpegli_bridge::get_version();
    (
        version.version_string(),
        version.libjpeg_version,
        version.git_sha,
    )
}

/// Maps a libjpeg-style quality (1..100) onto jpegli's butteraugli distance.
#[pyfunction]
fn quality_to_distance(quality: u8) -> f32 {
    jpegli_bridge::quality_to_distance(quality)
}

/// Registers the JPEG entry points on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_jpeg, module)?)?;
    module.add_function(wrap_pyfunction!(optimize::optimize_jpeg, module)?)?;
    module.add_function(wrap_pyfunction!(jpegli_version, module)?)?;
    module.add_function(wrap_pyfunction!(quality_to_distance, module)?)?;
    module.add_function(wrap_pyfunction!(estimate::estimate_jpeg_quality, module)?)?;
    module.add_function(wrap_pyfunction!(
        estimate::estimate_jpeg_quality_path,
        module
    )?)?;
    Ok(())
}
