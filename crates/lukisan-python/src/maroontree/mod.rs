//! AVIF (maroontree) encoder bindings.

mod config;
mod encode;
mod estimate;

pub(crate) use estimate::quality_from_q_idx;
use pyo3::prelude::*;

/// Registers the maroontree entry points on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_maroontree, module)?)?;
    module.add_function(wrap_pyfunction!(encode::encode_maroontree_yuv, module)?)?;
    Ok(())
}
