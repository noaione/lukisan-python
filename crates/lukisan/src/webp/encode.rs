//! Convenience entry points for WebP encoding.

use crate::Result;
use crate::webp::config::{WebpEncoder, WebpOptions};
use crate::yuv::YuvDescriptor;

/// Encodes an interleaved 8-bit pixel buffer into a WebP file.
pub fn encode(
    pixels: &[u8],
    width: usize,
    height: usize,
    options: &WebpOptions,
) -> Result<Vec<u8>> {
    let encoder = WebpEncoder::new(options.clone())?;
    encoder.encode(pixels, width, height)
}

/// Encodes ready 8-bit 4:2:0 BT.601 limited-range YUV planes into a lossy WebP file.
pub fn encode_yuv(
    descriptor: &YuvDescriptor,
    planes: [Vec<u8>; 4],
    options: &WebpOptions,
) -> Result<Vec<u8>> {
    let encoder = WebpEncoder::new(options.clone())?;
    encoder.encode_yuv(descriptor, planes)
}
