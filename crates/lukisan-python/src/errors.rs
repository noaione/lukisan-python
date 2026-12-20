//! Python exception types raised by lukisan.

use std::path::Path;

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyValueError};
use pyo3::prelude::*;

use crate::source;

create_exception!(
    lukisan,
    EncodeError,
    PyException,
    "Base class for every encoder failure raised by lukisan."
);
create_exception!(
    lukisan,
    JxlEncodeError,
    EncodeError,
    "Raised when the JPEG XL encoder (jixel) fails."
);
create_exception!(
    lukisan,
    JpegliError,
    EncodeError,
    "Raised when the JPEG encoder (jpegli) fails. Exposes code and message."
);
create_exception!(
    lukisan,
    Jhm17Error,
    EncodeError,
    "Raised when the JPEG encoder (jhm17) fails."
);
create_exception!(
    lukisan,
    MaroontreeError,
    EncodeError,
    "Raised when the AVIF encoder (maroontree) fails."
);
create_exception!(
    lukisan,
    LibaomError,
    EncodeError,
    "Raised when the AVIF encoder (libaom) fails."
);
create_exception!(
    lukisan,
    PngError,
    EncodeError,
    "Raised when the PNG encoder fails."
);
create_exception!(
    lukisan,
    TiffError,
    EncodeError,
    "Raised when the TIFF encoder fails."
);
create_exception!(
    lukisan,
    WebpError,
    EncodeError,
    "Raised when the WebP encoder (libwebp) fails."
);

/// Builds a JPEG encoder error carrying the libjpeg message code.
fn jpegli(py: Python<'_>, code: i32, message: String) -> PyErr {
    let error = PyErr::new::<JpegliError, _>(message.clone());
    {
        let value = error.value(py);
        let _ = value.setattr("code", code);
        let _ = value.setattr("message", message);
    }
    error
}

/// Maps a [`lukisan::Error`] onto the matching Python exception type.
pub(crate) fn map_error(py: Python<'_>, error: lukisan::Error) -> PyErr {
    match error {
        lukisan::Error::InvalidInput(message) => PyValueError::new_err(message),
        lukisan::Error::Io { message, .. } => pyo3::exceptions::PyOSError::new_err(message),
        lukisan::Error::Jxl(message) => PyErr::new::<JxlEncodeError, _>(message),
        lukisan::Error::Jpegli { code, message } => jpegli(py, code, message),
        lukisan::Error::Jhm17(message) => PyErr::new::<Jhm17Error, _>(message),
        lukisan::Error::Maroontree(message) => PyErr::new::<MaroontreeError, _>(message),
        lukisan::Error::Libaom(message) => PyErr::new::<LibaomError, _>(message),
        lukisan::Error::Png(message) => PyErr::new::<PngError, _>(message),
        lukisan::Error::Tiff(message) => PyErr::new::<TiffError, _>(message),
        lukisan::Error::Webp(message) => PyErr::new::<WebpError, _>(message),
    }
}

/// Maps a [`lukisan::Error`] from a path-reading entry point, turning I/O
/// failures into the matching `OSError` subclass.
pub(crate) fn map_path_error(py: Python<'_>, error: lukisan::Error, path: &Path) -> PyErr {
    match error {
        lukisan::Error::Io { kind, message } => source::io_error(kind, message, path),
        other => map_error(py, other),
    }
}

/// Registers the exception types on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    module.add("EncodeError", py.get_type::<EncodeError>())?;
    module.add("JxlEncodeError", py.get_type::<JxlEncodeError>())?;
    module.add("JpegliError", py.get_type::<JpegliError>())?;
    module.add("Jhm17Error", py.get_type::<Jhm17Error>())?;
    module.add("MaroontreeError", py.get_type::<MaroontreeError>())?;
    module.add("LibaomError", py.get_type::<LibaomError>())?;
    module.add("PngError", py.get_type::<PngError>())?;
    module.add("TiffError", py.get_type::<TiffError>())?;
    module.add("WebpError", py.get_type::<WebpError>())?;
    Ok(())
}
