//! Quality estimation for JPEG files.

use std::path::Path;

use jpegli_bridge::QualityEstimate;

use crate::Result;
use crate::jpegli::config::map_jpeg_error;

/// Estimates JPEG quality and encoder provenance from a JPEG's quantization tables.
pub fn estimate_quality(data: &[u8]) -> Result<QualityEstimate> {
    jpegli_bridge::estimate_quality(data).map_err(map_jpeg_error)
}

/// Estimates JPEG quality from a file on disk, reading only its header segments.
pub fn estimate_quality_file(path: impl AsRef<Path>) -> Result<QualityEstimate> {
    jpegli_bridge::estimate_quality_file(path.as_ref()).map_err(map_jpeg_error)
}
