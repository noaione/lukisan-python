//! Convenience entry point for JPEG XL encoding.

use crate::Result;
use crate::jxl::config::{JxlEncoder, JxlOptions};
use crate::pixels::Pixels;

/// Encodes an interleaved pixel buffer into a JPEG XL codestream or container.
pub fn encode<'a>(
    pixels: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
    options: &JxlOptions,
) -> Result<Vec<u8>> {
    let encoder = JxlEncoder::new(options.clone())?;
    encoder.encode(pixels, width, height)
}
