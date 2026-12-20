//! JPEG optimization delegated to `lukisan::optimize_jpeg`.

use lukisan::JpegOptimizeOptions;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use crate::errors;
use crate::jpegli::parse_scan_script;
use crate::options;

const OPTIMIZE_KEYS: &[&str] = &[
    "progressive_search",
    "progressive_level",
    "scan_script",
    "optimize_huffman",
    "restart_interval",
    "keep_icc",
    "keep_exif",
    "keep_xmp",
    "keep_comments",
    "threads",
    "grayscale",
    "convert_rgb",
];

fn parse_options(options_dict: &Bound<'_, PyDict>) -> PyResult<JpegOptimizeOptions> {
    options::check_unknown(options_dict, OPTIMIZE_KEYS, "jpeg optimizer")?;
    let mut opts = JpegOptimizeOptions::default();

    if let Some(value) = options::bool_opt(options_dict, "progressive_search")? {
        opts.progressive_search = value;
    }
    if let Some(value) = options::u8_opt(options_dict, "progressive_level")? {
        opts.progressive_level = value;
    }
    if let Some(value) = options::get(options_dict, "scan_script")? {
        opts.scan_script = Some(parse_scan_script(&value)?);
    }
    if let Some(value) = options::bool_opt(options_dict, "optimize_huffman")? {
        opts.optimize_huffman = value;
    }
    if let Some(value) = options::u16_opt(options_dict, "restart_interval")? {
        opts.restart_interval = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "keep_icc")? {
        opts.keep_icc = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "keep_exif")? {
        opts.keep_exif = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "keep_xmp")? {
        opts.keep_xmp = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "keep_comments")? {
        opts.keep_comments = value;
    }
    if let Some(value) = options::usize_opt(options_dict, "threads")? {
        opts.threads = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "grayscale")? {
        opts.grayscale = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "convert_rgb")? {
        opts.convert_rgb = value;
    }
    Ok(opts)
}

#[pyfunction]
#[pyo3(signature = (data, options))]
pub(crate) fn optimize_jpeg(
    py: Python<'_>,
    data: &Bound<'_, PyBytes>,
    options: &Bound<'_, PyDict>,
) -> PyResult<Py<PyBytes>> {
    let opts = parse_options(options)?;
    let owned = data.as_bytes().to_vec();
    let best = py
        .detach(move || lukisan::optimize_jpeg(&owned, &opts))
        .map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &best).unbind())
}
