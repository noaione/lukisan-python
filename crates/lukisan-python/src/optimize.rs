//! Lossless PNG optimization delegated to `lukisan::optimize_png`.

use std::time::Duration;

use lukisan::{PngDeflate, PngFilterStrategy, PngOptimizeOptions, PngStripChunks};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use crate::errors;
use crate::options;

const PNG_KEYS: &[&str] = &[
    "level",
    "filters",
    "interlace",
    "optimize_alpha",
    "bit_depth_reduction",
    "color_type_reduction",
    "palette_reduction",
    "grayscale_reduction",
    "idat_recoding",
    "scale_16",
    "strip",
    "deflate",
    "compression",
    "zopfli_iterations",
    "fast_evaluation",
    "timeout",
    "max_decompressed_size",
    "fix_errors",
];

const STRIP_CHOICES: &[(&str, u8)] = &[("none", 0), ("safe", 1), ("all", 2)];
const DEFLATE_CHOICES: &[(&str, u8)] = &[("libdeflater", 0), ("zopfli", 1)];

fn chunk_names(names: &[String]) -> PyResult<Vec<[u8; 4]>> {
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let bytes = name.as_bytes();
        if bytes.len() != 4 {
            return Err(PyValueError::new_err(format!(
                "chunk name {name:?} must be exactly four characters"
            )));
        }
        out.push([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    Ok(out)
}

fn parse_options(options_dict: &Bound<'_, PyDict>) -> PyResult<PngOptimizeOptions> {
    options::check_unknown(options_dict, PNG_KEYS, "png optimizer")?;
    let mut opts = PngOptimizeOptions::default();
    if let Some(level) = options::u8_opt(options_dict, "level")? {
        opts.level = level;
    }
    if let Some(value) = options::get(options_dict, "filters")? {
        let names = value
            .extract::<Vec<String>>()
            .map_err(|_| PyTypeError::new_err("option 'filters' must be a list of filter names"))?;
        let mut filters = Vec::with_capacity(names.len());
        for name in &names {
            let normalized = options::normalize(name);
            let parsed = PngFilterStrategy::parse(&normalized).ok_or_else(|| {
                PyValueError::new_err(format!(
                    "unknown filter {normalized:?}; expected none, sub, up, average, paeth, min_sum, \
                     entropy, bigrams, big_entropy or brute_force"
                ))
            })?;
            filters.push(parsed);
        }
        opts.filters = Some(filters);
    }

    opts.interlace = options::bool_opt(options_dict, "interlace")?;
    opts.optimize_alpha = options::bool_opt(options_dict, "optimize_alpha")?;
    opts.bit_depth_reduction = options::bool_opt(options_dict, "bit_depth_reduction")?;
    opts.color_type_reduction = options::bool_opt(options_dict, "color_type_reduction")?;
    opts.palette_reduction = options::bool_opt(options_dict, "palette_reduction")?;
    opts.grayscale_reduction = options::bool_opt(options_dict, "grayscale_reduction")?;
    opts.idat_recoding = options::bool_opt(options_dict, "idat_recoding")?;
    opts.scale_16 = options::bool_opt(options_dict, "scale_16")?;
    opts.fast_evaluation = options::bool_opt(options_dict, "fast_evaluation")?;
    opts.fix_errors = options::bool_opt(options_dict, "fix_errors")?;

    if let Some(value) = options::get(options_dict, "strip")? {
        if let Ok(name) = value.extract::<String>() {
            opts.strip = Some(
                match options::choice(options::normalize(&name).as_str(), "strip", STRIP_CHOICES)? {
                    0 => PngStripChunks::None,
                    1 => PngStripChunks::Safe,
                    _ => PngStripChunks::All,
                },
            );
        } else if let Ok(names) = value.extract::<Vec<String>>() {
            opts.strip = Some(PngStripChunks::Strip(chunk_names(&names)?));
        } else {
            return Err(PyTypeError::new_err(
                "option 'strip' must be \"none\", \"safe\", \"all\" or a list of chunk names",
            ));
        }
    }

    if let Some(name) = options::str_opt(options_dict, "deflate")? {
        opts.deflate = Some(
            match options::choice(
                options::normalize(&name).as_str(),
                "deflate",
                DEFLATE_CHOICES,
            )? {
                0 => PngDeflate::Libdeflater {
                    compression: options::u8_opt(options_dict, "compression")?.unwrap_or(11),
                },
                _ => PngDeflate::Zopfli {
                    iterations: options::u32_opt(options_dict, "zopfli_iterations")?.unwrap_or(15),
                },
            },
        );
    } else if let Some(compression) = options::u8_opt(options_dict, "compression")? {
        opts.deflate = Some(PngDeflate::Libdeflater { compression });
    }

    if let Some(seconds) = options::f32_opt(options_dict, "timeout")? {
        if seconds <= 0.0 || !seconds.is_finite() {
            return Err(PyValueError::new_err("option 'timeout' must be positive"));
        }
        opts.timeout = Some(Duration::from_secs_f32(seconds));
    }
    opts.max_decompressed_size = options::usize_opt(options_dict, "max_decompressed_size")?;
    Ok(opts)
}

/// Re-compresses an existing PNG losslessly.
#[pyfunction]
#[pyo3(signature = (data, options))]
pub(crate) fn optimize_png(
    py: Python<'_>,
    data: &Bound<'_, PyBytes>,
    options: &Bound<'_, PyDict>,
) -> PyResult<Py<PyBytes>> {
    let parsed = parse_options(options)?;
    let source = data.as_bytes().to_vec();
    let result = py
        .detach(move || lukisan::optimize_png(&source, &parsed))
        .map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &result).unbind())
}
