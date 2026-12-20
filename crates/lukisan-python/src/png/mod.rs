//! PNG (image-png) encoder bindings.

mod config;
mod encode;

use pyo3::prelude::*;

/// Registers the PNG entry points on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_png, module)?)?;
    Ok(())
}
