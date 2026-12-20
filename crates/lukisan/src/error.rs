//! Unified error types for lukisan encoders, optimizers, and metrics.

use std::io::ErrorKind;

use thiserror::Error;

/// Unified error type returned by every lukisan operation.
#[derive(Debug, Error)]
pub enum Error {
    /// Invalid option, dimension, buffer length, sample range, or unsupported image layout.
    #[error("{0}")]
    InvalidInput(String),
    /// Filesystem failure while reading an input path.
    #[error("{message}")]
    Io { kind: ErrorKind, message: String },
    /// JPEG XL (jixel) encoder failure.
    #[error("{0}")]
    Jxl(String),
    /// JPEG (jpegli) encoder failure carrying the libjpeg message code.
    #[error("{message}")]
    Jpegli { code: i32, message: String },
    /// JPEG (jhm17) encoder failure.
    #[error("{0}")]
    Jhm17(String),
    /// AVIF (maroontree) encoder failure.
    #[error("{0}")]
    Maroontree(String),
    /// AVIF (libaom) encoder failure.
    #[error("{0}")]
    Libaom(String),
    /// PNG encoder failure.
    #[error("{0}")]
    Png(String),
    /// TIFF encoder failure.
    #[error("{0}")]
    Tiff(String),
    /// WebP (libwebp) encoder failure.
    #[error("{0}")]
    Webp(String),
}

impl Error {
    /// Constructs an [`Error::InvalidInput`] error.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidInput(message.into())
    }
}

/// Convenience result alias using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
