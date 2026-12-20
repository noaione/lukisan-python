//! HDR gain-map options for JPEG XL encodes.

use jixel::{ColorEncoding, GainMap, GainMapFloats, IsoGainMap};

use crate::{Error, Result};

/// Pixel format of a gain map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GainMapFormat {
    #[default]
    Gray8,
    Rgb8,
    Gray10,
    Rgb10,
    Gray12,
    Rgb12,
    Gray16,
    Rgb16,
}

impl GainMapFormat {
    /// Parses a normalized gain-map format name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "gray8" => Self::Gray8,
            "rgb8" => Self::Rgb8,
            "gray10" => Self::Gray10,
            "rgb10" => Self::Rgb10,
            "gray12" => Self::Gray12,
            "rgb12" => Self::Rgb12,
            "gray16" => Self::Gray16,
            "rgb16" => Self::Rgb16,
            _ => return None,
        })
    }

    /// Channels per pixel.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray8 | Self::Gray10 | Self::Gray12 | Self::Gray16 => 1,
            Self::Rgb8 | Self::Rgb10 | Self::Rgb12 | Self::Rgb16 => 3,
        }
    }

    /// Bit depth per sample.
    #[must_use]
    pub const fn bits(self) -> u8 {
        match self {
            Self::Gray8 | Self::Rgb8 => 8,
            Self::Gray10 | Self::Rgb10 => 10,
            Self::Gray12 | Self::Rgb12 => 12,
            Self::Gray16 | Self::Rgb16 => 16,
        }
    }

    /// Expected sample count for the given dimensions.
    pub fn expected_samples(self, width: usize, height: usize) -> Result<usize> {
        if width == 0 || height == 0 {
            return Err(Error::invalid("gain map dimensions must be non-zero"));
        }
        width
            .checked_mul(height)
            .and_then(|count| count.checked_mul(self.channels()))
            .ok_or_else(|| Error::invalid("gain map dimensions overflow"))
    }
}

/// Owned gain-map sample storage.
#[derive(Debug, Clone)]
pub enum GainMapPixels {
    U8(Vec<u8>),
    U16(Vec<u16>),
}

/// ISO 21496-1 gain-map metadata.
#[derive(Debug, Clone)]
pub enum GainMapMetadataOptions {
    /// Pre-serialized ISO 21496-1 metadata payload.
    Raw(Vec<u8>),
    /// Floating-point parameters converted to ISO 21496-1 representation.
    Floats(GainMapFloats),
}

impl Default for GainMapMetadataOptions {
    fn default() -> Self {
        Self::Floats(GainMapFloats::default())
    }
}

/// Validated gain-map specification attached to a [`super::JxlOptions`].
#[derive(Debug, Clone)]
pub struct GainMapOptions {
    pub pixels: GainMapPixels,
    pub width: usize,
    pub height: usize,
    pub format: GainMapFormat,
    pub metadata: Option<GainMapMetadataOptions>,
    pub distance: Option<f32>,
    pub lossless: bool,
    pub color_space: Option<ColorEncoding>,
    pub alternate_color_space: Option<ColorEncoding>,
    pub alternate_icc_profile: Option<Vec<u8>>,
}

impl GainMapOptions {
    /// Validates and consumes this struct into a [`jixel::GainMap`].
    pub fn into_gain_map(self) -> Result<GainMap> {
        let expected = self.format.expected_samples(self.width, self.height)?;
        let metadata = match self.metadata {
            Some(GainMapMetadataOptions::Raw(ref raw)) if !raw.is_empty() => {
                IsoGainMap::from_metadata(raw).map_err(|error| {
                    Error::invalid(format!("invalid gain map metadata: {error}"))
                })?
            }
            Some(GainMapMetadataOptions::Floats(ref floats)) => IsoGainMap::from_floats(floats)
                .map_err(|error| Error::invalid(format!("invalid gain map metadata: {error}")))?,
            Some(GainMapMetadataOptions::Raw(_)) | None => {
                IsoGainMap::from_floats(&GainMapFloats::default()).map_err(|error| {
                    Error::invalid(format!("invalid gain map metadata: {error}"))
                })?
            }
        };

        let mut map = match (self.format, self.pixels) {
            (GainMapFormat::Gray8, GainMapPixels::U8(pixels)) => {
                if pixels.len() != expected {
                    return Err(Error::invalid(format!(
                        "gain map pixels holds {} samples, expected {expected}",
                        pixels.len()
                    )));
                }
                GainMap::gray8(pixels, self.width, self.height, metadata)
            }
            (GainMapFormat::Rgb8, GainMapPixels::U8(pixels)) => {
                if pixels.len() != expected {
                    return Err(Error::invalid(format!(
                        "gain map pixels holds {} samples, expected {expected}",
                        pixels.len()
                    )));
                }
                GainMap::rgb8(pixels, self.width, self.height, metadata)
            }
            (
                GainMapFormat::Gray10 | GainMapFormat::Gray12 | GainMapFormat::Gray16,
                GainMapPixels::U16(pixels),
            ) => {
                if pixels.len() != expected {
                    return Err(Error::invalid(format!(
                        "gain map pixels holds {} samples, expected {expected}",
                        pixels.len()
                    )));
                }
                GainMap::gray16(
                    pixels,
                    self.format.bits(),
                    self.width,
                    self.height,
                    metadata,
                )
            }
            (
                GainMapFormat::Rgb10 | GainMapFormat::Rgb12 | GainMapFormat::Rgb16,
                GainMapPixels::U16(pixels),
            ) => {
                if pixels.len() != expected {
                    return Err(Error::invalid(format!(
                        "gain map pixels holds {} samples, expected {expected}",
                        pixels.len()
                    )));
                }
                GainMap::rgb16(
                    pixels,
                    self.format.bits(),
                    self.width,
                    self.height,
                    metadata,
                )
            }
            _ => {
                return Err(Error::invalid(
                    "gain map pixel buffer does not match the format sample type",
                ));
            }
        };

        if let Some(color_space) = self.color_space {
            map.color_encoding = color_space;
        }
        if let Some(alternate) = self.alternate_color_space {
            map.alternate_color_encoding = Some(alternate);
        }
        if let Some(profile) = self.alternate_icc_profile {
            if profile.is_empty() {
                return Err(Error::invalid("alternate_icc_profile must not be empty"));
            }
            map.alternate_icc_profile = Some(profile);
        }
        if let Some(distance) = self.distance {
            if !distance.is_finite() || distance <= 0.0 {
                return Err(Error::invalid(
                    "gain_map distance must be a finite positive number",
                ));
            }
            map.distance = Some(distance);
        }
        map.lossless = self.lossless;
        Ok(map)
    }
}
