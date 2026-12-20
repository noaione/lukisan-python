//! Convenience entry point for jpegli JPEG encoding.

use crate::Result;
use crate::jpegli::config::{JpegEncoder, JpegOptions};
use crate::pixels::Pixels;

/// Encodes an interleaved pixel buffer into a baseline or progressive JPEG.
pub fn encode<'a>(
    pixels: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
    options: &JpegOptions,
) -> Result<Vec<u8>> {
    let encoder = JpegEncoder::new(options.clone(), width, height)?;
    encoder.encode(pixels)
}
