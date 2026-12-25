//! Perceptual quality metrics over decoded RGB or grayscale images.
//!
//! These work on plain interleaved sRGB samples, so they are encoder agnostic:
//! score jixel output, jpegli output, or an image decoded from anywhere else.

mod gray;

use ssimu2_lite::{Error as MetricError, RgbImage};

use crate::pixels::{Pixels, check_sample_count};
use crate::{Error, Result};

/// Formats accepted by the metric entry points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricFormat {
    Rgb8,
    Rgb16,
    RgbF32,
    Gray8,
    Gray16,
    GrayF32,
}

impl MetricFormat {
    /// Parses a metric format name (`"rgb8"`, `"rgb16"`, `"rgb_f32"`, `"gray8"`,
    /// `"gray16"`, `"gray_f32"`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "rgb8" => Some(Self::Rgb8),
            "rgb16" => Some(Self::Rgb16),
            "rgb_f32" => Some(Self::RgbF32),
            "gray8" => Some(Self::Gray8),
            "gray16" => Some(Self::Gray16),
            "gray_f32" => Some(Self::GrayF32),
            _ => None,
        }
    }

    /// Interleaved samples per pixel.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Rgb8 | Self::Rgb16 | Self::RgbF32 => 3,
            Self::Gray8 | Self::Gray16 | Self::GrayF32 => 1,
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
    let (reference, distorted) = (reference.into(), distorted.into());
    check_images(reference, distorted, width, height, 3)?;
    let stride = width * 3;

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
        (r, d) => return Err(unsupported_samples(r, d)),
    };

    outcome.map_err(metric_error)
}

/// Computes SSIMULACRA2 between two single-channel images.
///
/// Same scale and requirements as [`ssimulacra2`] with the gray value repeated
/// in all three channels, but roughly 3-4 times faster: only luma can differ then.
/// Scores also carry less rounding noise, so near 100 the two differ slightly.
pub fn ssimulacra2_gray<'a>(
    reference: impl Into<Pixels<'a>>,
    distorted: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
) -> Result<f64> {
    let (reference, distorted) = (reference.into(), distorted.into());
    check_images(reference, distorted, width, height, 1)?;
    if width < gray::MIN_SIZE || height < gray::MIN_SIZE {
        return Err(metric_error(MetricError::ImageTooSmall));
    }

    match (reference, distorted) {
        (Pixels::U8(r), Pixels::U8(d)) => Ok(gray::score_integer(
            [r, d],
            width,
            height,
            gray::Tables::u8(),
        )),
        (Pixels::U16(r), Pixels::U16(d)) => Ok(gray::score_integer(
            [r, d],
            width,
            height,
            gray::Tables::u16(),
        )),
        (Pixels::F32(r), Pixels::F32(d)) => {
            if r.iter().chain(d).any(|v| !v.is_finite()) {
                return Err(metric_error(MetricError::NonFiniteSample));
            }
            Ok(gray::score_f32([r, d], width, height))
        }
        (r, d) => Err(unsupported_samples(r, d)),
    }
}

fn check_images(
    reference: Pixels<'_>,
    distorted: Pixels<'_>,
    width: usize,
    height: usize,
    channels: usize,
) -> Result<()> {
    if width == 0 || height == 0 {
        return Err(Error::invalid("width and height must be non-zero"));
    }
    let samples = width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(channels))
        .ok_or_else(|| Error::invalid("width * height * channels overflows"))?;
    check_sample_count(reference.len(), samples, "reference")?;
    check_sample_count(distorted.len(), samples, "distorted")
}

fn unsupported_samples(reference: Pixels<'_>, distorted: Pixels<'_>) -> Error {
    let (reference, distorted) = (reference.sample_type(), distorted.sample_type());
    if reference == distorted {
        Error::invalid(format!(
            "ssimulacra2 only supports u8, u16, or f32 samples, got {}",
            reference.label()
        ))
    } else {
        Error::invalid(format!(
            "reference ({}) and distorted ({}) must use the same sample type",
            reference.label(),
            distorted.label()
        ))
    }
}

fn metric_error(error: MetricError) -> Error {
    Error::invalid(format!("ssimulacra2 failed: {error}"))
}

fn compare<'a, 'b>(
    reference: std::result::Result<RgbImage<'a>, MetricError>,
    distorted: std::result::Result<RgbImage<'b>, MetricError>,
) -> std::result::Result<f64, MetricError> {
    ssimu2_lite::compare(reference?, distorted?)
}
