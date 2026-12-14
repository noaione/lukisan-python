//! Shared filesystem error mapping for the entry points that read a path.

use std::io::ErrorKind;
use std::path::Path;

use pyo3::exceptions::{
    PyFileNotFoundError, PyIsADirectoryError, PyNotADirectoryError, PyOSError, PyPermissionError,
};
use pyo3::prelude::*;

/// Maps an `io::ErrorKind` from a path read onto the `OSError` subclass Python's own `open` raises.
pub(crate) fn io_error(kind: ErrorKind, message: String, path: &Path) -> PyErr {
    let message = format!("{}: {message}", path.display());
    match kind {
        ErrorKind::NotFound => PyFileNotFoundError::new_err(message),
        ErrorKind::PermissionDenied => PyPermissionError::new_err(message),
        ErrorKind::IsADirectory => PyIsADirectoryError::new_err(message),
        ErrorKind::NotADirectory => PyNotADirectoryError::new_err(message),
        _ => PyOSError::new_err(message),
    }
}
