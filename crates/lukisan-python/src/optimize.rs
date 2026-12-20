//! Lossless PNG optimization through oxipng.

use std::num::NonZeroU64;
use std::time::Duration;

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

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

fn filter_choice(name: &str) -> PyResult<oxipng::FilterStrategy> {
    Ok(match name {
        "none" => oxipng::FilterStrategy::Basic(oxipng::RowFilter::None),
        "sub" => oxipng::FilterStrategy::Basic(oxipng::RowFilter::Sub),
        "up" => oxipng::FilterStrategy::Basic(oxipng::RowFilter::Up),
        "average" => oxipng::FilterStrategy::Basic(oxipng::RowFilter::Average),
        "paeth" => oxipng::FilterStrategy::Basic(oxipng::RowFilter::Paeth),
        "min_sum" => oxipng::FilterStrategy::MinSum,
        "entropy" => oxipng::FilterStrategy::Entropy,
        "bigrams" => oxipng::FilterStrategy::Bigrams,
        "big_entropy" => oxipng::FilterStrategy::BigEnt,
        "brute_force" => oxipng::FilterStrategy::Brute {
            num_lines: 4,
            level: 1,
        },
        other => {
            return Err(PyValueError::new_err(format!(
                "unknown filter {other:?}; expected none, sub, up, average, paeth, min_sum, \
                 entropy, bigrams, big_entropy or brute_force"
            )));
        }
    })
}

fn chunk_set(names: &[String]) -> PyResult<oxipng::IndexSet<[u8; 4]>> {
    let mut set = oxipng::IndexSet::new();
    for name in names {
        let bytes = name.as_bytes();
        if bytes.len() != 4 {
            return Err(PyValueError::new_err(format!(
                "chunk name {name:?} must be exactly four characters"
            )));
        }
        set.insert([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    Ok(set)
}

fn build_options(options_dict: &Bound<'_, PyDict>) -> PyResult<oxipng::Options> {
    options::check_unknown(options_dict, PNG_KEYS, "png optimizer")?;
    let level = options::u8_opt(options_dict, "level")?.unwrap_or(2);
    if level > 6 {
        return Err(PyValueError::new_err("option 'level' must be in 0..=6"));
    }
    let mut opts = oxipng::Options::from_preset(level);

    if let Some(value) = options::get(options_dict, "filters")? {
        let names = value
            .extract::<Vec<String>>()
            .map_err(|_| PyTypeError::new_err("option 'filters' must be a list of filter names"))?;
        if names.is_empty() {
            return Err(PyValueError::new_err("option 'filters' must not be empty"));
        }
        let mut set = oxipng::IndexSet::new();
        for name in &names {
            set.insert(filter_choice(options::normalize(name).as_str())?);
        }
        opts.filters = set;
    }

    if let Some(value) = options::bool_opt(options_dict, "interlace")? {
        opts.interlace = Some(value);
    }
    if let Some(value) = options::bool_opt(options_dict, "optimize_alpha")? {
        opts.optimize_alpha = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "bit_depth_reduction")? {
        opts.bit_depth_reduction = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "color_type_reduction")? {
        opts.color_type_reduction = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "palette_reduction")? {
        opts.palette_reduction = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "grayscale_reduction")? {
        opts.grayscale_reduction = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "idat_recoding")? {
        opts.idat_recoding = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "scale_16")? {
        opts.scale_16 = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "fast_evaluation")? {
        opts.fast_evaluation = value;
    }
    if let Some(value) = options::bool_opt(options_dict, "fix_errors")? {
        opts.fix_errors = value;
    }

    if let Some(value) = options::get(options_dict, "strip")? {
        if let Ok(name) = value.extract::<String>() {
            match options::choice(options::normalize(&name).as_str(), "strip", STRIP_CHOICES)? {
                0 => opts.strip = oxipng::StripChunks::None,
                1 => opts.strip = oxipng::StripChunks::Safe,
                _ => opts.strip = oxipng::StripChunks::All,
            }
        } else if let Ok(names) = value.extract::<Vec<String>>() {
            opts.strip = oxipng::StripChunks::Strip(chunk_set(&names)?);
        } else {
            return Err(PyTypeError::new_err(
                "option 'strip' must be \"none\", \"safe\", \"all\" or a list of chunk names",
            ));
        }
    }

    if let Some(name) = options::str_opt(options_dict, "deflate")? {
        match options::choice(
            options::normalize(&name).as_str(),
            "deflate",
            DEFLATE_CHOICES,
        )? {
            0 => {
                let compression = options::u8_opt(options_dict, "compression")?.unwrap_or(11);
                if compression > 12 {
                    return Err(PyValueError::new_err(
                        "option 'compression' must be in 0..=12",
                    ));
                }
                opts.deflater = oxipng::Deflater::Libdeflater { compression };
            }
            _ => {
                let iterations = options::u32_opt(options_dict, "zopfli_iterations")?.unwrap_or(15);
                let iteration_count = NonZeroU64::new(u64::from(iterations)).ok_or_else(|| {
                    PyValueError::new_err("option 'zopfli_iterations' must be at least 1")
                })?;
                opts.deflater = oxipng::Deflater::Zopfli(oxipng::ZopfliOptions {
                    iteration_count,
                    ..Default::default()
                });
            }
        }
    } else if let Some(compression) = options::u8_opt(options_dict, "compression")? {
        if compression > 12 {
            return Err(PyValueError::new_err(
                "option 'compression' must be in 0..=12",
            ));
        }
        opts.deflater = oxipng::Deflater::Libdeflater { compression };
    }

    if let Some(seconds) = options::f32_opt(options_dict, "timeout")? {
        if seconds <= 0.0 || !seconds.is_finite() {
            return Err(PyValueError::new_err("option 'timeout' must be positive"));
        }
        opts.timeout = Some(Duration::from_secs_f32(seconds));
    }
    if let Some(value) = options::usize_opt(options_dict, "max_decompressed_size")? {
        opts.max_decompressed_size = Some(value);
    }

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
    let parsed = build_options(options)?;
    let original = data.as_bytes().to_vec();
    let source = original.clone();
    let result = py.detach(move || oxipng::optimize_from_memory(&source, &parsed));
    match result {
        Ok(output) if output.len() < original.len() => Ok(PyBytes::new(py, &output).unbind()),
        Ok(_) => Ok(PyBytes::new(py, &original).unbind()),
        Err(error) => Err(PyValueError::new_err(format!("invalid PNG: {error}"))),
    }
}
