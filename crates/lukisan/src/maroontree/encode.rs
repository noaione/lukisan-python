//! Convenience entry points for maroontree AVIF encoding.

use crate::Result;
use crate::maroontree::config::{MaroontreeEncoder, MaroontreeOptions};
use crate::pixels::Pixels;
use crate::yuv::{YuvDescriptor, YuvSamples};

/// Encodes an interleaved pixel buffer into an AVIF file with maroontree.
pub fn encode<'a>(
    pixels: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
    options: &MaroontreeOptions,
) -> Result<Vec<u8>> {
    let encoder = MaroontreeEncoder::new(options.clone())?;
    encoder.encode(pixels, width, height)
}

/// Encodes planar YUV (and optional alpha) planes without converting them.
pub fn encode_yuv(
    descriptor: &YuvDescriptor,
    samples: YuvSamples,
    options: &MaroontreeOptions,
) -> Result<Vec<u8>> {
    let mut encoder = MaroontreeEncoder::new(options.clone())?;
    let yuv = encoder.use_yuv_planes(descriptor)?;
    encoder.encode_planes(descriptor, yuv.chroma, samples)
}
