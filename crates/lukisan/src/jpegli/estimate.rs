//! Quality estimation for JPEG files.

use std::path::Path;

use jpegli_bridge::{JpegError, QualityEstimate};

use crate::{Error, Result};

fn map_estimate_error(error: JpegError) -> Error {
    match error {
        JpegError::Io { kind, message } => Error::Io { kind, message },
        other => Error::InvalidInput(other.to_string()),
    }
}

/// Estimates JPEG quality and encoder provenance from a JPEG's quantization tables.
pub fn estimate_quality(data: &[u8]) -> Result<QualityEstimate> {
    jpegli_bridge::estimate_quality(data).map_err(map_estimate_error)
}

/// Estimates JPEG quality from a file on disk, reading only its header segments.
pub fn estimate_quality_file(path: impl AsRef<Path>) -> Result<QualityEstimate> {
    jpegli_bridge::estimate_quality_file(path.as_ref()).map_err(map_estimate_error)
}
