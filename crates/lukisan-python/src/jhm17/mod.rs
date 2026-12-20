//! JPEG (jhm17) encoder Python bindings.

mod config;
mod encode;

use pyo3::prelude::*;

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_jhm17, module)?)?;
    Ok(())
}
