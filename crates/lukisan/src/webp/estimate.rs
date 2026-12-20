//! Quality estimation for WebP files.

use std::path::Path;

use libwebp_bridge::{WebpError, WebpEstimate};

use crate::{Error, Result};

fn map_estimate_error(error: WebpError) -> Error {
    match error {
        WebpError::Io { kind, message } => Error::Io { kind, message },
        other => Error::InvalidInput(other.to_string()),
    }
}

/// Reads quantizer and quality information from a WebP file's VP8 frame header.
pub fn estimate_quantizers(data: &[u8]) -> Result<WebpEstimate> {
    libwebp_bridge::estimate_webp(data).map_err(map_estimate_error)
}

/// Reads quantizer and quality information from a WebP file on disk.
pub fn estimate_quantizers_file(path: impl AsRef<Path>) -> Result<WebpEstimate> {
    libwebp_bridge::estimate_webp_file(path.as_ref()).map_err(map_estimate_error)
}
