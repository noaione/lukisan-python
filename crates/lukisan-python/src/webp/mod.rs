//! WebP (libwebp) encoder Python bindings.

mod config;
mod encode;
mod estimate;

use pyo3::prelude::*;

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_webp, module)?)?;
    module.add_function(wrap_pyfunction!(encode::encode_webp_yuv, module)?)?;
    module.add_function(wrap_pyfunction!(
        estimate::estimate_webp_quantizers,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        estimate::estimate_webp_quantizers_path,
        module
    )?)?;
    Ok(())
}
