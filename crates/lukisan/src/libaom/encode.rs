//! Convenience entry points for libaom AVIF encoding.

use crate::Result;
use crate::libaom::config::{LibaomEncoder, LibaomOptions};
use crate::pixels::Pixels;
use crate::yuv::{YuvDescriptor, YuvSamples};

/// Encodes an interleaved pixel buffer into an AVIF file with libaom.
pub fn encode<'a>(
    pixels: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
    options: &LibaomOptions,
) -> Result<Vec<u8>> {
    let encoder = LibaomEncoder::new(options.clone())?;
    encoder.encode(pixels, width, height)
}

/// Encodes planar YUV (and optional alpha) planes without converting them.
pub fn encode_yuv(
    descriptor: &YuvDescriptor,
    samples: YuvSamples,
    options: &LibaomOptions,
) -> Result<Vec<u8>> {
    let mut encoder = LibaomEncoder::new(options.clone())?;
    let yuv = encoder.use_yuv_planes(descriptor)?;
    encoder.encode_planes(descriptor, yuv.chroma, samples)
}
