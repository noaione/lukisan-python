//! Strict parsing helpers for the option dictionaries the Python facade sends.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::buffer;

/// Downcasts an option object to a dict with a helpful error.
pub(crate) fn as_dict<'a, 'py>(
    object: &'a Bound<'py, PyAny>,
    what: &str,
) -> PyResult<&'a Bound<'py, PyDict>> {
    object
        .cast::<PyDict>()
        .map_err(|_| PyTypeError::new_err(format!("{what} must be a dict of options")))
}

/// Rejects option names the encoder does not know.
pub(crate) fn check_unknown(
    options: &Bound<'_, PyDict>,
    allowed: &[&str],
    what: &str,
) -> PyResult<()> {
    for (key, _) in options.iter() {
        let name = key
            .extract::<String>()
            .map_err(|_| PyTypeError::new_err(format!("{what} option names must be strings")))?;
        if !allowed.contains(&name.as_str()) {
            return Err(PyTypeError::new_err(format!(
                "unknown {what} option '{name}'"
            )));
        }
    }
    Ok(())
}

/// Fetches one option, treating a missing key and None identically.
pub(crate) fn get<'py>(
    options: &Bound<'py, PyDict>,
    key: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    match options.get_item(key)? {
        Some(value) if !value.is_none() => Ok(Some(value)),
        _ => Ok(None),
    }
}

fn type_error(key: &str, expected: &str) -> PyErr {
    PyTypeError::new_err(format!("option '{key}' must be {expected}"))
}

/// Parses an optional boolean option.
pub(crate) fn bool_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<bool>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<bool>()
            .map(Some)
            .map_err(|_| type_error(key, "a bool")),
    }
}

/// Parses an optional f32 option.
pub(crate) fn f32_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<f32>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<f32>()
            .map(Some)
            .map_err(|_| type_error(key, "a float")),
    }
}

/// Parses an optional u8 option.
pub(crate) fn u8_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<u8>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<u8>()
            .map(Some)
            .map_err(|_| type_error(key, "an integer in 0..=255")),
    }
}

/// Parses an optional u16 option.
pub(crate) fn u16_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<u16>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<u16>()
            .map(Some)
            .map_err(|_| type_error(key, "an integer in 0..=65535")),
    }
}

/// Parses an optional u32 option.
pub(crate) fn u32_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<u32>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<u32>()
            .map(Some)
            .map_err(|_| type_error(key, "a positive integer")),
    }
}

/// Parses an optional usize option.
pub(crate) fn usize_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<usize>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<usize>()
            .map(Some)
            .map_err(|_| type_error(key, "a positive integer")),
    }
}

/// Parses an optional string option (Python str subclasses such as StrEnum
/// work as-is).
pub(crate) fn str_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<String>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<String>()
            .map(Some)
            .map_err(|_| type_error(key, "a string")),
    }
}

/// Parses an optional bytes-like option.
pub(crate) fn bytes_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<Vec<u8>>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => buffer::bytes_of(&value, &format!("option '{key}'")).map(Some),
    }
}

/// Parses an optional (f32, f32, f32) tuple.
pub(crate) fn f32_triple_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<[f32; 3]>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => match value.extract::<(f32, f32, f32)>() {
            Ok((a, b, c)) => Ok(Some([a, b, c])),
            Err(_) => Err(type_error(key, "a 3-tuple of floats")),
        },
    }
}

/// Parses an optional (u16, u16) tuple.
pub(crate) fn u16_pair_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<(u16, u16)>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<(u16, u16)>()
            .map(Some)
            .map_err(|_| type_error(key, "a 2-tuple of integers")),
    }
}

/// Parses an optional list of u32 values.
pub(crate) fn u32_list_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<Vec<u32>>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<Vec<u32>>()
            .map(Some)
            .map_err(|_| type_error(key, "a list of positive integers")),
    }
}

/// Parses an optional list of f32 values.
pub(crate) fn f32_list_opt(options: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<Vec<f32>>> {
    match get(options, key)? {
        None => Ok(None),
        Some(value) => value
            .extract::<Vec<f32>>()
            .map(Some)
            .map_err(|_| type_error(key, "a list of floats")),
    }
}

/// Normalizes an enum-like string: trimmed, lowercased, dashes and spaces
/// become underscores.
pub(crate) fn normalize(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace(['-', ' '], "_")
}

/// Resolves a normalized string against a table of accepted values.
pub(crate) fn choice<T: Copy>(value: &str, key: &str, choices: &[(&str, T)]) -> PyResult<T> {
    let normalized = normalize(value);
    if let Some((_, parsed)) = choices.iter().find(|(name, _)| *name == normalized) {
        return Ok(*parsed);
    }
    let names = choices
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ");
    Err(PyValueError::new_err(format!(
        "invalid value '{value}' for option '{key}'; expected one of: {names}"
    )))
}

/// Parses an optional enum-like string using a value table.
pub(crate) fn str_choice_opt<T: Copy>(
    options: &Bound<'_, PyDict>,
    key: &str,
    choices: &[(&str, T)],
) -> PyResult<Option<T>> {
    match str_opt(options, key)? {
        None => Ok(None),
        Some(value) => choice(&value, key, choices).map(Some),
    }
}
