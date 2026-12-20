//! Options and validated encoder for TIFF encoding.

use std::io::Cursor;

use tiff::TiffResult;
use tiff::encoder::colortype::{self, ColorType};
use tiff::encoder::{
    Compression, DeflateLevel, Predictor, Rational, TiffEncoder as InnerEncoder, TiffKind,
    TiffValue,
};
use tiff::tags::{ResolutionUnit, Tag};

use super::colortype::{
    CMYKI8, CMYKI16, CMYKI32, GrayAlpha8, GrayAlpha16, GrayAlpha32, GrayAlpha32Float, GrayAlphaI8,
    GrayAlphaI16, GrayAlphaI32, RGBAI8, RGBAI16, RGBAI32, RGBI8, RGBI16, RGBI32,
};
use crate::pixels::{Pixels, SampleType, check_sample_count};
use crate::{Error, Result};

/// Above this many input bytes the file could outgrow the 32-bit offsets of
/// classic TIFF: LZW expands noise by up to half, so 2.5 GiB can reach 3.75 GiB.
const BIG_TIFF_BYTES: u64 = 0xA000_0000;

/// The ExtraSamples value for alpha that is not premultiplied.
const UNASSOCIATED_ALPHA: u16 = 2;

/// The XMP packet tag.
const XMP_TAG: u16 = 700;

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

impl TiffLevel {
    fn to_tiff(self) -> DeflateLevel {
        match self {
            Self::Fast => DeflateLevel::Fast,
            Self::Balanced => DeflateLevel::Balanced,
            Self::Best => DeflateLevel::Best,
        }
    }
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
    compression: Compression,
    predictor: Predictor,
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
        // PackBits must not run across rows, so image-tiff writes one per strip.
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
            compression: match options.compression {
                TiffCompression::None => Compression::Uncompressed,
                TiffCompression::Lzw => Compression::Lzw,
                TiffCompression::Deflate => {
                    Compression::Deflate(options.level.map(TiffLevel::to_tiff).unwrap_or_default())
                }
                TiffCompression::Packbits => Compression::Packbits,
            },
            predictor: if predictor {
                Predictor::Horizontal
            } else {
                Predictor::None
            },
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
        matches!(self.predictor, Predictor::Horizontal)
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
        macro_rules! dispatch {
            ($slice:expr, $gray:ty, $gray_alpha:ty, $rgb:ty, $rgba:ty, $cmyk:ty) => {
                match self.format {
                    TiffFormat::Gray => self.write::<$gray>($slice, w, h),
                    TiffFormat::GrayAlpha => self.write::<$gray_alpha>($slice, w, h),
                    TiffFormat::Rgb => self.write::<$rgb>($slice, w, h),
                    TiffFormat::Rgba => self.write::<$rgba>($slice, w, h),
                    TiffFormat::Cmyk => self.write::<$cmyk>($slice, w, h),
                }
            };
        }
        let result = match pixels {
            Pixels::U8(slice) => dispatch!(
                slice,
                colortype::Gray8,
                GrayAlpha8,
                colortype::RGB8,
                colortype::RGBA8,
                colortype::CMYK8
            ),
            Pixels::I8(slice) => {
                dispatch!(slice, colortype::GrayI8, GrayAlphaI8, RGBI8, RGBAI8, CMYKI8)
            }
            Pixels::U16(slice) => dispatch!(
                slice,
                colortype::Gray16,
                GrayAlpha16,
                colortype::RGB16,
                colortype::RGBA16,
                colortype::CMYK16
            ),
            Pixels::I16(slice) => dispatch!(
                slice,
                colortype::GrayI16,
                GrayAlphaI16,
                RGBI16,
                RGBAI16,
                CMYKI16
            ),
            Pixels::U32(slice) => dispatch!(
                slice,
                colortype::Gray32,
                GrayAlpha32,
                colortype::RGB32,
                colortype::RGBA32,
                colortype::CMYK32
            ),
            Pixels::I32(slice) => dispatch!(
                slice,
                colortype::GrayI32,
                GrayAlphaI32,
                RGBI32,
                RGBAI32,
                CMYKI32
            ),
            Pixels::F32(slice) => dispatch!(
                slice,
                colortype::Gray32Float,
                GrayAlpha32Float,
                colortype::RGB32Float,
                colortype::RGBA32Float,
                colortype::CMYK32Float
            ),
        };
        result.map_err(|error| Error::Tiff(error.to_string()))
    }

    fn write<C: ColorType>(
        &self,
        pixels: &[C::Inner],
        width: u32,
        height: u32,
    ) -> TiffResult<Vec<u8>>
    where
        [C::Inner]: TiffValue,
    {
        let mut output = Cursor::new(Vec::new());
        let metadata = [&self.icc_profile, &self.xmp];
        let input = size_of_val(pixels)
            + metadata
                .iter()
                .copied()
                .flatten()
                .map(Vec::len)
                .sum::<usize>();
        let big = input as u64 > BIG_TIFF_BYTES;
        if big {
            self.write_to::<C, _>(InnerEncoder::new_big(&mut output)?, pixels, width, height)?;
        } else {
            self.write_to::<C, _>(InnerEncoder::new(&mut output)?, pixels, width, height)?;
        }
        Ok(output.into_inner())
    }

    fn write_to<C: ColorType, K: TiffKind>(
        &self,
        encoder: InnerEncoder<&mut Cursor<Vec<u8>>, K>,
        pixels: &[C::Inner],
        width: u32,
        height: u32,
    ) -> TiffResult<()>
    where
        [C::Inner]: TiffValue,
    {
        let mut encoder = encoder
            .with_compression(self.compression)
            .with_predictor(self.predictor);
        let mut image = encoder.new_image::<C>(width, height)?;
        if let Some(rows) = self.rows_per_strip {
            image.rows_per_strip(rows)?;
        }
        if matches!(self.format, TiffFormat::GrayAlpha | TiffFormat::Rgba) {
            image
                .encoder()
                .write_tag(Tag::ExtraSamples, &[UNASSOCIATED_ALPHA][..])?;
        }
        if let Some(dpi) = self.dpi {
            let value = Rational {
                n: (f64::from(dpi) * 10_000.0).round() as u32,
                d: 10_000,
            };
            image.resolution(ResolutionUnit::Inch, value);
        }
        if let Some(icc) = &self.icc_profile {
            image.encoder().write_tag(Tag::IccProfile, &icc[..])?;
        }
        if let Some(xmp) = &self.xmp {
            image.encoder().write_tag(Tag::Unknown(XMP_TAG), &xmp[..])?;
        }
        image.write_data(pixels)
    }
}
