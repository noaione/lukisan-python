//! AVIF (libaom) encoder Python bindings.

mod config;
mod encode;
mod estimate;

use pyo3::prelude::*;

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_libaom, module)?)?;
    module.add_function(wrap_pyfunction!(encode::encode_libaom_yuv, module)?)?;
    module.add_function(wrap_pyfunction!(encode::libaom_version, module)?)?;
    module.add_function(wrap_pyfunction!(estimate::estimate_avif_quality, module)?)?;
    module.add_function(wrap_pyfunction!(
        estimate::estimate_avif_quality_path,
        module
    )?)?;
    Ok(())
}
