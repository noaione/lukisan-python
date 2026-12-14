use thiserror::Error;

/// Failures from the libaom bridge or the AVIF writer.
#[derive(Debug, Error)]
pub enum AomError {
    /// libaom (or the bridge around it) rejected the encode.
    #[error("{message}")]
    Encoder { code: i32, message: String },
    /// The caller passed a geometry or buffer the encoder cannot take.
    #[error("{0}")]
    Invalid(String),
    /// libaom produced a stream the AVIF writer cannot describe.
    #[error("{0}")]
    Stream(String),
    /// Reading an AVIF file failed.
    #[error("{message}")]
    Io {
        /// The kind of the underlying `std::io::Error`.
        kind: std::io::ErrorKind,
        /// The operating system's message.
        message: String,
    },
}

impl From<std::io::Error> for AomError {
    fn from(error: std::io::Error) -> Self {
        Self::Io {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl AomError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}
