//! Perceptual quality metrics over decoded RGB images.
//!
//! These work on plain interleaved sRGB samples, so they are encoder agnostic:
//! score jixel output, jpegli output, or an image decoded from anywhere else.

use ssimu2_lite::{Error as MetricError, RgbImage};

use crate::pixels::{Pixels, check_sample_count};
use crate::{Error, Result};

/// Formats accepted by the metric entry points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricFormat {
    Rgb8,
    Rgb16,
    RgbF32,
}

impl MetricFormat {
    /// Parses a metric format name (`"rgb8"`, `"rgb16"`, `"rgb_f32"`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "rgb8" => Some(Self::Rgb8),
            "rgb16" => Some(Self::Rgb16),
            "rgb_f32" => Some(Self::RgbF32),
            _ => None,
        }
    }
}

/// Computes SSIMULACRA2 between two interleaved RGB images.
///
/// The score is 100 for identical images and lower for worse ones; roughly 90
/// is visually lossless, 70 is high quality and 50 is medium. Both images must
/// have the same dimensions (at least 8x8 pixels) and matching sample types
/// (`u8`, `u16`, or `f32`).
pub fn ssimulacra2<'a>(
    reference: impl Into<Pixels<'a>>,
    distorted: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
) -> Result<f64> {
    if width == 0 || height == 0 {
        return Err(Error::invalid("width and height must be non-zero"));
    }
    let stride = width
        .checked_mul(3)
        .ok_or_else(|| Error::invalid("width * channels overflows"))?;
    let samples = width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(3))
        .ok_or_else(|| Error::invalid("width * height * channels overflows"))?;

    let reference = reference.into();
    let distorted = distorted.into();
    check_sample_count(reference.len(), samples, "reference")?;
    check_sample_count(distorted.len(), samples, "distorted")?;

    let outcome = match (reference, distorted) {
        (Pixels::U8(r), Pixels::U8(d)) => compare(
            RgbImage::srgb8(r, width, height, stride),
            RgbImage::srgb8(d, width, height, stride),
        ),
        (Pixels::U16(r), Pixels::U16(d)) => compare(
            RgbImage::srgb16(r, width, height, stride),
            RgbImage::srgb16(d, width, height, stride),
        ),
        (Pixels::F32(r), Pixels::F32(d)) => compare(
            RgbImage::srgb_f32(r, width, height, stride),
            RgbImage::srgb_f32(d, width, height, stride),
        ),
        (r, d) if r.sample_type() != d.sample_type() => {
            return Err(Error::invalid(format!(
                "reference ({}) and distorted ({}) must use the same sample type",
                r.sample_type().label(),
                d.sample_type().label()
            )));
        }
        (other, _) => {
            return Err(Error::invalid(format!(
                "ssimulacra2 only supports u8, u16, or f32 RGB samples, got {}",
                other.sample_type().label()
            )));
        }
    };

    outcome.map_err(|error| Error::invalid(format!("ssimulacra2 failed: {error}")))
}

fn compare<'a, 'b>(
    reference: std::result::Result<RgbImage<'a>, MetricError>,
    distorted: std::result::Result<RgbImage<'b>, MetricError>,
) -> std::result::Result<f64, MetricError> {
    ssimu2_lite::compare(reference?, distorted?)
}
