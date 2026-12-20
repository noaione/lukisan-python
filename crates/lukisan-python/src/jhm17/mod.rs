//! JPEG (jhm17) encoder bindings.

mod config;
mod encode;
mod formats;

use pyo3::prelude::*;

/// Registers the jhm17 entry points on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_jhm17, module)?)?;
    Ok(())
}
