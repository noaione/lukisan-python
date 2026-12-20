//! lukisan native module: thin PyO3 bindings over the pure-Rust `lukisan` crate.
//!
//! The Python-facing API lives in the lukisan package; this module only
//! validates buffers and option dictionaries and hands the work to `lukisan`
//! with the GIL released.

mod buffer;
mod errors;
mod gambaran;
mod jhm17;
mod jpegli;
mod jxl;
mod libaom;
mod maroontree;
mod metrics;
mod optimize;
mod options;
mod png;
mod source;
mod tiff;
mod webp;

use pyo3::prelude::*;
use pyo3::types::PyDict;

/// Encoder versions and build information.
fn build_info(py: Python<'_>) -> PyResult<Py<PyDict>> {
    let dictionary = PyDict::new(py);
    dictionary.set_item("lukisan", lukisan::VERSION)?;
    let version = lukisan::jpegli::version();
    dictionary.set_item("jpegli", version.version_string())?;
    dictionary.set_item("jpegli_git_sha", version.git_sha)?;
    dictionary.set_item("libjpeg_version", version.libjpeg_version)?;
    dictionary.set_item("libaom", lukisan::libaom::version())?;
    dictionary.set_item("libwebp", lukisan::webp::version())?;
    dictionary.set_item("python", Python::version_str())?;
    Ok(dictionary.unbind())
}

#[pymodule]
fn _lukisan(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("__version__", lukisan::VERSION)?;
    module.add("__build_info__", build_info(module.py())?)?;
    module.add_function(wrap_pyfunction!(gambaran::gambaran_layout, module)?)?;
    jxl::register(module)?;
    jpegli::register(module)?;
    metrics::register(module)?;
    module.add_function(wrap_pyfunction!(optimize::optimize_png, module)?)?;
    jhm17::register(module)?;
    maroontree::register(module)?;
    libaom::register(module)?;
    png::register(module)?;
    tiff::register(module)?;
    webp::register(module)?;
    errors::register(module)?;
    Ok(())
}
