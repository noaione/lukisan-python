//! Convenience entry point for TIFF encoding.

use crate::Result;
use crate::pixels::Pixels;
use crate::tiff::config::{TiffEncoder, TiffOptions};

/// Encodes an interleaved pixel buffer into a TIFF file.
pub fn encode<'a>(
    pixels: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
    options: &TiffOptions,
) -> Result<Vec<u8>> {
    let encoder = TiffEncoder::new(options.clone())?;
    encoder.encode(pixels, width, height)
}
