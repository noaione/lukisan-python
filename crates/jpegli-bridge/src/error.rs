//! Error types returned by the jpegli bridge.

use thiserror::Error;

/// Errors returned while encoding a JPEG with jpegli or reading one back.
#[derive(Debug, Clone, Error)]
#[non_exhaustive]
pub enum JpegError {
    /// The pixel buffer does not hold exactly width * height * channels samples.
    #[error("input buffer size mismatch: expected {expected} samples, got {got}")]
    BufferMismatch {
        /// Number of samples the configured image and colour space require.
        expected: usize,
        /// Number of samples actually supplied.
        got: usize,
    },

    /// A configuration value was rejected before reaching the encoder.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// The underlying libjpegli encoder failed. The code is a libjpeg JERR_*
    /// value (or a bridge specific value for early validation failures).
    #[error("jpegli error {code}: {message}")]
    Jpegli {
        /// libjpeg message code (JERR_*).
        code: i32,
        /// Human readable message formatted by libjpeg.
        message: String,
    },

    /// Reading a JPEG from a file failed.
    #[error("{message}")]
    Io {
        /// The kind of the underlying `std::io::Error`.
        kind: std::io::ErrorKind,
        /// The operating system's message.
        message: String,
    },
}

impl From<std::io::Error> for JpegError {
    fn from(error: std::io::Error) -> Self {
        Self::Io {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}
