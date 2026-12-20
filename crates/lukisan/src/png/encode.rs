//! Convenience entry point for PNG encoding.

use crate::Result;
use crate::pixels::Pixels;
use crate::png::config::{PngEncoder, PngOptions};

/// Encodes an interleaved pixel buffer into a PNG file.
pub fn encode<'a>(
    pixels: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
    options: &PngOptions,
) -> Result<Vec<u8>> {
    let encoder = PngEncoder::new(options.clone())?;
    encoder.encode(pixels, width, height)
}
