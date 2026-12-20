//! JPEG optimization.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use jpegli_bridge::{OptimizeConfig, validate_scan_script};

use crate::jpegli::encode::map_error;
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

fn build_config(options_dict: &Bound<'_, PyDict>) -> PyResult<OptimizeConfig> {
    options::check_unknown(options_dict, OPTIMIZE_KEYS, "jpeg optimizer")?;
    let mut config = OptimizeConfig::default();

    if let Some(value) = options::bool_opt(options_dict, "progressive_search")? {
        config.progressive_search = value;
    }
    if let Some(value) = options::u8_opt(options_dict, "progressive_level")? {
        if value > 2 {
            return Err(PyValueError::new_err(
                "option 'progressive_level' must be 0, 1 or 2",
            ));
        }
        config.progressive_level = value;
    }
    if let Some(value) = options::get(options_dict, "scan_script")? {
        config.scans = Some(parse_scan_script(&value)?);
        // A custom script replaces the search: there is nothing to choose.
        config.progressive_search = false;
    }
    if let Some(value) = options::bool_opt(options_dict, "optimize_huffman")? {
        config.optimize_huffman = value;
    }
    if let Some(value) = options::u16_opt(options_dict, "restart_interval")? {
        config.restart_interval = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "keep_icc")? {
        config.keep_icc = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "keep_exif")? {
        config.keep_exif = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "keep_xmp")? {
        config.keep_xmp = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "keep_comments")? {
        config.keep_comments = value;
    }
    if let Some(value) = options::usize_opt(options_dict, "threads")? {
        config.threads = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "grayscale")? {
        config.grayscale = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "convert_rgb")? {
        config.convert_rgb = value;
    }
    if config.grayscale && config.convert_rgb {
        return Err(PyValueError::new_err(
            "options 'grayscale' and 'convert_rgb' cannot be combined",
        ));
    }
    if let Some(scans) = &config.scans {
        let channels = if config.grayscale { 1 } else { 3 };
        validate_scan_script(scans, channels)
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
    }
    Ok(config)
}

/// Optimizes an existing JPEG, with optional lossy RGB conversion.
#[pyfunction]
#[pyo3(signature = (data, options))]
pub(crate) fn optimize_jpeg(
    py: Python<'_>,
    data: &Bound<'_, PyBytes>,
    options: &Bound<'_, PyDict>,
) -> PyResult<Py<PyBytes>> {
    let config = build_config(options)?;
    let owned = data.as_bytes().to_vec();
    let original = owned.clone();
    let grayscale = config.grayscale;
    let convert_rgb = config.convert_rgb;
    let output = py
        .detach(move || jpegli_bridge::optimize_jpeg(&owned, &config))
        .map_err(|error| map_error(py, error))?;
    let best = if grayscale || convert_rgb || output.len() < original.len() {
        output
    } else {
        original
    };
    Ok(PyBytes::new(py, &best).unbind())
}
