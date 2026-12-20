//! Convenience entry point for jhm17 JPEG encoding.

use crate::Result;
use crate::jhm17::config::{Jhm17Encoder, Jhm17Options};

/// Encodes an interleaved 8-bit pixel buffer into a JPEG with jhm17.
pub fn encode(
    pixels: &[u8],
    width: usize,
    height: usize,
    options: &Jhm17Options,
) -> Result<Vec<u8>> {
    let encoder = Jhm17Encoder::new(options.clone())?;
    encoder.encode(pixels, width, height)
}
