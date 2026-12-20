//! JPEG XL (jixel) encoder bindings.

mod brotli;
pub(crate) mod config;
mod encode;
mod fast_lossless;
mod formats;
mod gain_map;
mod transcode;

use pyo3::prelude::*;

/// Registers the JPEG XL entry points on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_jxl, module)?)?;
    module.add_function(wrap_pyfunction!(
        transcode::transcode_jpeg_lossless,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(
        fast_lossless::encode_fast_lossless,
        module
    )?)?;
    Ok(())
}
