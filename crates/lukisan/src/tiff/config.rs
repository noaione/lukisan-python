//! Options and validated encoder for TIFF encoding.

use super::sample::Sample;
use super::writer::{self, ImageSpec};
use crate::pixels::{Pixels, SampleType, check_sample_count};
use crate::{Error, Result};

/// TIFF pixel layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TiffFormat {
    Gray,
    GrayAlpha,
    #[default]
    Rgb,
    Rgba,
    Cmyk,
}

impl TiffFormat {
    /// Channels per pixel.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba | Self::Cmyk => 4,
        }
    }
}

/// TIFF compression method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TiffCompression {
    None,
    Lzw,
    #[default]
    Deflate,
    Packbits,
}

/// Deflate compression level for TIFF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiffLevel {
    Fast,
    Balanced,
    Best,
}

/// Options for one TIFF encode.
#[derive(Debug, Clone)]
pub struct TiffOptions {
    pub format: TiffFormat,
    pub bit_depth: u8,
    pub compression: TiffCompression,
    pub level: Option<TiffLevel>,
    pub predictor: Option<bool>,
    pub rows_per_strip: Option<u32>,
    pub dpi: Option<f32>,
    pub icc_profile: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
}

impl Default for TiffOptions {
    fn default() -> Self {
        Self {
            format: TiffFormat::Rgb,
            bit_depth: 8,
            compression: TiffCompression::Deflate,
            level: None,
            predictor: None,
            rows_per_strip: None,
            dpi: None,
            icc_profile: None,
            xmp: None,
        }
    }
}

impl TiffOptions {
    /// Creates default options for the given pixel format.
    #[must_use]
    pub fn new(format: TiffFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_format(mut self, format: TiffFormat) -> Self {
        self.format = format;
        self
    }

    #[must_use]
    pub fn with_bit_depth(mut self, bit_depth: u8) -> Self {
        self.bit_depth = bit_depth;
        self
    }

    #[must_use]
    pub fn with_compression(mut self, compression: TiffCompression) -> Self {
        self.compression = compression;
        self
    }

    #[must_use]
    pub fn with_level(mut self, level: TiffLevel) -> Self {
        self.level = Some(level);
        self
    }

    #[must_use]
    pub fn with_icc_profile(mut self, icc_profile: Vec<u8>) -> Self {
        self.icc_profile = Some(icc_profile);
        self
    }

    #[must_use]
    pub fn with_xmp(mut self, xmp: Vec<u8>) -> Self {
        self.xmp = Some(xmp);
        self
    }
}

/// Validated TIFF encoder.
pub struct TiffEncoder {
    format: TiffFormat,
    bit_depth: u8,
    compression: TiffCompression,
    level: Option<TiffLevel>,
    predictor: bool,
    rows_per_strip: Option<u32>,
    dpi: Option<f32>,
    icc_profile: Option<Vec<u8>>,
    xmp: Option<Vec<u8>>,
}

impl TiffEncoder {
    /// Validates `options` and constructs a reusable TIFF encoder.
    pub fn new(options: TiffOptions) -> Result<Self> {
        if !matches!(options.bit_depth, 8 | 16 | 32) {
            return Err(Error::invalid(format!(
                "option 'bit_depth' must be 8, 16 or 32 (float), got {}",
                options.bit_depth
            )));
        }
        if options.level.is_some() && options.compression != TiffCompression::Deflate {
            return Err(Error::invalid(
                "option 'level' only applies to compression \"deflate\"",
            ));
        }
        let compressible = matches!(
            options.compression,
            TiffCompression::Lzw | TiffCompression::Deflate
        );
        if options.predictor == Some(true) && !compressible {
            return Err(Error::invalid(
                "option 'predictor' needs lzw or deflate compression and integer samples",
            ));
        }
        let predictor = options
            .predictor
            .unwrap_or(compressible && options.bit_depth != 32);
        if options.rows_per_strip == Some(0) {
            return Err(Error::invalid("option 'rows_per_strip' must be at least 1"));
        }
        // PackBits must not run across rows, so the writer emits one row per strip.
        if options.rows_per_strip.is_some() && options.compression == TiffCompression::Packbits {
            return Err(Error::invalid(
                "option 'rows_per_strip' does not apply to packbits",
            ));
        }
        if options
            .dpi
            .is_some_and(|dpi| !(0.001..=400_000.0).contains(&dpi))
        {
            return Err(Error::invalid("option 'dpi' must be in 0.001..=400000"));
        }

        Ok(Self {
            format: options.format,
            bit_depth: options.bit_depth,
            compression: options.compression,
            level: options.level,
            predictor,
            rows_per_strip: options.rows_per_strip,
            dpi: options.dpi,
            icc_profile: options.icc_profile,
            xmp: options.xmp,
        })
    }

    /// Configured bit depth.
    #[must_use]
    pub const fn bit_depth(&self) -> u8 {
        self.bit_depth
    }

    /// Whether the horizontal predictor is enabled.
    #[must_use]
    pub const fn uses_predictor(&self) -> bool {
        self.predictor
    }

    /// Validates dimensions and returns the expected sample count.
    pub fn expected_samples(&self, width: usize, height: usize) -> Result<usize> {
        if width == 0 || height == 0 {
            return Err(Error::invalid("width and height must be non-zero"));
        }
        if u32::try_from(width).is_err() || u32::try_from(height).is_err() {
            return Err(Error::invalid("image dimensions must fit in 32 bits"));
        }
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(self.format.channels()))
            .filter(|&samples| samples <= isize::MAX as usize / 4)
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    /// Encodes a borrowed [`Pixels`] buffer into a TIFF file.
    pub fn encode<'a>(
        &self,
        pixels: impl Into<Pixels<'a>>,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        let pixels = pixels.into();
        let sample = pixels.sample_type();
        if self.uses_predictor() && sample.is_float() {
            return Err(Error::invalid("option 'predictor' needs integer samples"));
        }
        let valid = matches!(
            (self.bit_depth, sample),
            (8, SampleType::U8 | SampleType::I8)
                | (16, SampleType::U16 | SampleType::I16)
                | (32, SampleType::U32 | SampleType::I32 | SampleType::F32)
        );
        if !valid {
            return Err(Error::invalid(format!(
                "bit_depth {} cannot take {} samples",
                self.bit_depth,
                sample.label()
            )));
        }
        check_sample_count(pixels.len(), expected, sample.label())?;
        let (w, h) = (width as u32, height as u32);
        match pixels {
            Pixels::U8(slice) => self.write(slice, w, h),
            Pixels::I8(slice) => self.write(slice, w, h),
            Pixels::U16(slice) => self.write(slice, w, h),
            Pixels::I16(slice) => self.write(slice, w, h),
            Pixels::U32(slice) => self.write(slice, w, h),
            Pixels::I32(slice) => self.write(slice, w, h),
            Pixels::F32(slice) => self.write(slice, w, h),
        }
    }

    fn write<T: Sample>(&self, pixels: &[T], width: u32, height: u32) -> Result<Vec<u8>> {
        let spec = ImageSpec {
            format: self.format,
            compression: self.compression,
            level: self.level,
            predictor: self.predictor,
            rows_per_strip: self.rows_per_strip,
            dpi: self.dpi,
            icc_profile: self.icc_profile.as_deref(),
            xmp: self.xmp.as_deref(),
        };
        writer::encode(&spec, pixels, width, height)
    }
}
