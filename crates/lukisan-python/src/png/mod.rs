//! PNG (image-png) encoder Python bindings.

mod config;
mod encode;

use pyo3::prelude::*;

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_png, module)?)?;
    Ok(())
}
