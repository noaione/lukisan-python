//! Fast lossless JPEG XL encoding (jixel's fast-lossless path).

use jixel::{
    ColorEncoding, FlMeta, Orientation, Primaries, RenderingIntent, TransferFunction, WhitePoint,
};

use crate::pixels::{Pixels, SampleType, check_sample_count};
use crate::{Error, Result};

/// Supported fast-lossless pixel format names.
pub const FAST_LOSSLESS_FORMAT_NAMES: &[&str] = &[
    "rgb8", "rgba8", "gray8", "graya8", "rgb10", "rgba10", "gray10", "graya10", "rgb12", "rgba12",
    "gray12", "graya12", "rgb16", "rgba16", "gray16", "graya16",
];

/// Pixel formats supported by the fast-lossless JPEG XL path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FastLosslessFormat {
    #[default]
    Rgb8,
    Rgba8,
    Gray8,
    GrayAlpha8,
    Rgb10,
    Rgba10,
    Gray10,
    GrayAlpha10,
    Rgb12,
    Rgba12,
    Gray12,
    GrayAlpha12,
    Rgb16,
    Rgba16,
    Gray16,
    GrayAlpha16,
}

impl FastLosslessFormat {
    /// Parses a normalized format name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "rgb8" => Self::Rgb8,
            "rgba8" => Self::Rgba8,
            "gray8" => Self::Gray8,
            "graya8" => Self::GrayAlpha8,
            "rgb10" => Self::Rgb10,
            "rgba10" => Self::Rgba10,
            "gray10" => Self::Gray10,
            "graya10" => Self::GrayAlpha10,
            "rgb12" => Self::Rgb12,
            "rgba12" => Self::Rgba12,
            "gray12" => Self::Gray12,
            "graya12" => Self::GrayAlpha12,
            "rgb16" => Self::Rgb16,
            "rgba16" => Self::Rgba16,
            "gray16" => Self::Gray16,
            "graya16" => Self::GrayAlpha16,
            _ => return None,
        })
    }

    /// Channels per pixel.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray8 | Self::Gray10 | Self::Gray12 | Self::Gray16 => 1,
            Self::GrayAlpha8 | Self::GrayAlpha10 | Self::GrayAlpha12 | Self::GrayAlpha16 => 2,
            Self::Rgb8 | Self::Rgb10 | Self::Rgb12 | Self::Rgb16 => 3,
            Self::Rgba8 | Self::Rgba10 | Self::Rgba12 | Self::Rgba16 => 4,
        }
    }

    /// Whether the format includes an alpha channel.
    #[must_use]
    pub const fn has_alpha(self) -> bool {
        matches!(self.channels(), 2 | 4)
    }

    /// Bit depth per sample.
    #[must_use]
    pub const fn bits(self) -> u8 {
        match self {
            Self::Rgb8 | Self::Rgba8 | Self::Gray8 | Self::GrayAlpha8 => 8,
            Self::Rgb10 | Self::Rgba10 | Self::Gray10 | Self::GrayAlpha10 => 10,
            Self::Rgb12 | Self::Rgba12 | Self::Gray12 | Self::GrayAlpha12 => 12,
            Self::Rgb16 | Self::Rgba16 | Self::Gray16 | Self::GrayAlpha16 => 16,
        }
    }

    /// Expected input buffer sample type.
    #[must_use]
    pub const fn sample_type(self) -> SampleType {
        if self.bits() == 8 {
            SampleType::U8
        } else {
            SampleType::U16
        }
    }
}

/// Options for fast lossless JPEG XL encoding.
#[derive(Debug, Clone, Default)]
pub struct FastLosslessOptions {
    pub format: FastLosslessFormat,
    pub alpha_premultiplied: Option<bool>,
    pub orientation: Option<Orientation>,
    pub color_space: Option<ColorEncoding>,
    pub white_point: Option<WhitePoint>,
    pub primaries: Option<Primaries>,
    pub transfer_function: Option<TransferFunction>,
    pub rendering_intent: Option<RenderingIntent>,
    pub intrinsic_size: Option<(usize, usize)>,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
}

/// Validated fast-lossless JPEG XL encoder.
pub struct FastLosslessEncoder {
    format: FastLosslessFormat,
    meta: FlMeta,
}

impl FastLosslessEncoder {
    /// Validates `options` and constructs a reusable fast-lossless encoder.
    pub fn new(options: FastLosslessOptions) -> Result<Self> {
        let mut meta = match options.color_space {
            Some(encoding) => FlMeta {
                white_point: encoding.white_point,
                primaries: encoding.primaries,
                transfer: encoding.transfer,
                rendering_intent: encoding.rendering_intent,
                ..FlMeta::default()
            },
            None => FlMeta::default(),
        };
        if let Some(value) = options.white_point {
            meta.white_point = value;
        }
        if let Some(value) = options.primaries {
            meta.primaries = value;
        }
        if let Some(value) = options.transfer_function {
            meta.transfer = value;
        }
        if let Some(value) = options.rendering_intent {
            meta.rendering_intent = value;
        }
        if let Some(value) = options.orientation {
            meta.orientation = value;
        }
        if let Some(value) = options.alpha_premultiplied {
            meta.alpha_premultiplied = value;
        }
        if let Some((x, y)) = options.intrinsic_size {
            if x == 0 || y == 0 {
                return Err(Error::invalid(
                    "intrinsic_size values must be greater than zero",
                ));
            }
            meta.intrinsic_size = Some((x, y));
        }
        if let Some(value) = options.icc_profile {
            meta.icc = Some(value);
        }
        if let Some(value) = options.exif {
            meta.exif = Some(value);
        }
        if let Some(value) = options.xmp {
            meta.xmp = Some(value);
        }
        Ok(Self {
            format: options.format,
            meta,
        })
    }

    /// Configured pixel format.
    #[must_use]
    pub const fn format(&self) -> FastLosslessFormat {
        self.format
    }

    /// Validates dimensions and returns the expected sample count.
    pub fn expected_samples(&self, width: usize, height: usize) -> Result<usize> {
        if width == 0 || height == 0 {
            return Err(Error::invalid("width and height must be non-zero"));
        }
        width
            .checked_mul(height)
            .and_then(|samples| samples.checked_mul(self.format.channels()))
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    /// Encodes a borrowed [`Pixels`] buffer with the fast-lossless encoder.
    pub fn encode<'a>(
        &self,
        pixels: impl Into<Pixels<'a>>,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        let pixels = pixels.into();
        let expected_sample = self.format.sample_type();
        if pixels.sample_type() != expected_sample {
            return Err(Error::invalid(format!(
                "expected {} samples for this format, got {}",
                expected_sample.label(),
                pixels.sample_type().label()
            )));
        }
        check_sample_count(pixels.len(), expected, expected_sample.label())?;
        match pixels {
            Pixels::U8(slice) => self.encode_u8(slice, width, height),
            Pixels::U16(slice) => self.encode_u16(slice, width, height),
            _ => unreachable!("checked sample_type above"),
        }
    }

    /// Encodes an 8-bit buffer.
    pub fn encode_u8(&self, pixels: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U8.label())?;
        let color_space = if self.format.channels() >= 3 {
            jixel::ColorSpace::Rgb
        } else {
            jixel::ColorSpace::Gray
        };
        jixel::encode_fast_lossless(
            pixels,
            width,
            height,
            color_space,
            self.format.has_alpha(),
            &self.meta,
        )
        .map_err(|error| Error::Jxl(error.to_string()))
    }

    /// Encodes a 10, 12, or 16-bit buffer.
    pub fn encode_u16(&self, pixels: &[u16], width: usize, height: usize) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U16.label())?;
        let color_space = if self.format.channels() >= 3 {
            jixel::ColorSpace::Rgb
        } else {
            jixel::ColorSpace::Gray
        };
        jixel::encode_fast_lossless_u16(
            pixels,
            width,
            height,
            color_space,
            self.format.has_alpha(),
            u32::from(self.format.bits()),
            &self.meta,
        )
        .map_err(|error| Error::Jxl(error.to_string()))
    }
}

/// Convenience entry point for fast lossless JPEG XL encoding.
pub fn encode_fast_lossless<'a>(
    pixels: impl Into<Pixels<'a>>,
    width: usize,
    height: usize,
    options: &FastLosslessOptions,
) -> Result<Vec<u8>> {
    let encoder = FastLosslessEncoder::new(options.clone())?;
    encoder.encode(pixels, width, height)
}
