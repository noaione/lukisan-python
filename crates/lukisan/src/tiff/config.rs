//! Parsed options for one TIFF encode.

use std::io::Cursor;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use tiff::TiffResult;
use tiff::encoder::colortype::{self, ColorType};
use tiff::encoder::{
    Compression, DeflateLevel, Predictor, Rational, TiffEncoder, TiffKind, TiffValue,
};
use tiff::tags::{ResolutionUnit, Tag};

use super::colortype::{
    CMYKI8, CMYKI16, CMYKI32, GrayAlpha8, GrayAlpha16, GrayAlpha32, GrayAlpha32Float, GrayAlphaI8,
    GrayAlphaI16, GrayAlphaI32, RGBAI8, RGBAI16, RGBAI32, RGBI8, RGBI16, RGBI32,
};
use crate::options;

/// Above this many input bytes the file could outgrow the 32-bit offsets of
/// classic TIFF: LZW expands noise by up to half, so 2.5 GiB can reach 3.75 GiB.
const BIG_TIFF_BYTES: u64 = 0xA000_0000;

/// The ExtraSamples value for alpha that is not premultiplied.
const UNASSOCIATED_ALPHA: u16 = 2;

/// The XMP packet tag.
const XMP_TAG: u16 = 700;

pub(crate) const TIFF_KEYS: &[&str] = &[
    "format",
    "bit_depth",
    "compression",
    "level",
    "predictor",
    "rows_per_strip",
    "dpi",
    "icc_profile",
    "xmp",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
    Cmyk,
}

const FORMAT_CHOICES: &[(&str, Format)] = &[
    ("gray", Format::Gray),
    ("graya", Format::GrayAlpha),
    ("rgb", Format::Rgb),
    ("rgba", Format::Rgba),
    ("cmyk", Format::Cmyk),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    None,
    Lzw,
    Deflate,
    Packbits,
}

const COMPRESSION_CHOICES: &[(&str, Method)] = &[
    ("none", Method::None),
    ("lzw", Method::Lzw),
    ("deflate", Method::Deflate),
    ("packbits", Method::Packbits),
];

const LEVEL_CHOICES: &[(&str, DeflateLevel)] = &[
    ("fast", DeflateLevel::Fast),
    ("balanced", DeflateLevel::Balanced),
    ("best", DeflateLevel::Best),
];

/// Sample storage for the input buffer.
pub(crate) enum Samples<'a> {
    Eight(&'a [u8]),
    SignedEight(&'a [i8]),
    Sixteen(&'a [u16]),
    SignedSixteen(&'a [i16]),
    ThirtyTwo(&'a [u32]),
    SignedThirtyTwo(&'a [i32]),
    Float(&'a [f32]),
}

pub(crate) struct TiffSettings {
    format: Format,
    pub(crate) bit_depth: u8,
    compression: Compression,
    predictor: Predictor,
    rows_per_strip: Option<u32>,
    dpi: Option<f32>,
    icc_profile: Option<Vec<u8>>,
    xmp: Option<Vec<u8>>,
}

impl TiffSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, TIFF_KEYS, "tiff")?;
        let bit_depth = options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8);
        if !matches!(bit_depth, 8 | 16 | 32) {
            return Err(PyValueError::new_err(format!(
                "option 'bit_depth' must be 8, 16 or 32 (float), got {bit_depth}"
            )));
        }
        let method = options::str_choice_opt(options_dict, "compression", COMPRESSION_CHOICES)?
            .unwrap_or(Method::Deflate);
        let level = options::str_choice_opt(options_dict, "level", LEVEL_CHOICES)?;
        if level.is_some() && method != Method::Deflate {
            return Err(PyValueError::new_err(
                "option 'level' only applies to compression \"deflate\"",
            ));
        }
        let compressible = matches!(method, Method::Lzw | Method::Deflate);
        let requested = options::bool_opt(options_dict, "predictor")?;
        if requested == Some(true) && !compressible {
            return Err(PyValueError::new_err(
                "option 'predictor' needs lzw or deflate compression and integer samples",
            ));
        }
        let predictor = requested.unwrap_or(compressible && bit_depth != 32);
        let rows_per_strip = options::u32_opt(options_dict, "rows_per_strip")?;
        if rows_per_strip == Some(0) {
            return Err(PyValueError::new_err(
                "option 'rows_per_strip' must be at least 1",
            ));
        }
        // PackBits must not run across rows, so image-tiff writes one per strip.
        if rows_per_strip.is_some() && method == Method::Packbits {
            return Err(PyValueError::new_err(
                "option 'rows_per_strip' does not apply to packbits",
            ));
        }
        let dpi = options::f32_opt(options_dict, "dpi")?;
        if dpi.is_some_and(|dpi| !(0.001..=400_000.0).contains(&dpi)) {
            return Err(PyValueError::new_err(
                "option 'dpi' must be in 0.001..=400000",
            ));
        }

        Ok(Self {
            format: options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
                .unwrap_or(Format::Rgb),
            bit_depth,
            compression: match method {
                Method::None => Compression::Uncompressed,
                Method::Lzw => Compression::Lzw,
                Method::Deflate => Compression::Deflate(level.unwrap_or_default()),
                Method::Packbits => Compression::Packbits,
            },
            predictor: if predictor {
                Predictor::Horizontal
            } else {
                Predictor::None
            },
            rows_per_strip,
            dpi,
            icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
            xmp: options::bytes_opt(options_dict, "xmp")?,
        })
    }

    /// Validates the geometry and returns the sample count of the buffer.
    pub(crate) fn check_size(&self, width: usize, height: usize) -> PyResult<usize> {
        if width == 0 || height == 0 {
            return Err(PyValueError::new_err("width and height must be non-zero"));
        }
        if u32::try_from(width).is_err() || u32::try_from(height).is_err() {
            return Err(PyValueError::new_err(
                "image dimensions must fit in 32 bits",
            ));
        }
        let channels = match self.format {
            Format::Gray => 1,
            Format::GrayAlpha => 2,
            Format::Rgb => 3,
            Format::Rgba | Format::Cmyk => 4,
        };
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(channels))
            .filter(|&samples| samples <= isize::MAX as usize / 4)
            .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))
    }

    /// Whether the horizontal predictor is on.
    pub(crate) fn uses_predictor(&self) -> bool {
        matches!(self.predictor, Predictor::Horizontal)
    }

    pub(crate) fn encode(
        &self,
        samples: Samples<'_>,
        width: u32,
        height: u32,
    ) -> TiffResult<Vec<u8>> {
        macro_rules! dispatch {
            ($pixels:ident, $gray:ty, $gray_alpha:ty, $rgb:ty, $rgba:ty, $cmyk:ty) => {
                match self.format {
                    Format::Gray => self.write::<$gray>($pixels, width, height),
                    Format::GrayAlpha => self.write::<$gray_alpha>($pixels, width, height),
                    Format::Rgb => self.write::<$rgb>($pixels, width, height),
                    Format::Rgba => self.write::<$rgba>($pixels, width, height),
                    Format::Cmyk => self.write::<$cmyk>($pixels, width, height),
                }
            };
        }
        match samples {
            Samples::Eight(pixels) => dispatch!(
                pixels,
                colortype::Gray8,
                GrayAlpha8,
                colortype::RGB8,
                colortype::RGBA8,
                colortype::CMYK8
            ),
            Samples::SignedEight(pixels) => dispatch!(
                pixels,
                colortype::GrayI8,
                GrayAlphaI8,
                RGBI8,
                RGBAI8,
                CMYKI8
            ),
            Samples::Sixteen(pixels) => dispatch!(
                pixels,
                colortype::Gray16,
                GrayAlpha16,
                colortype::RGB16,
                colortype::RGBA16,
                colortype::CMYK16
            ),
            Samples::SignedSixteen(pixels) => dispatch!(
                pixels,
                colortype::GrayI16,
                GrayAlphaI16,
                RGBI16,
                RGBAI16,
                CMYKI16
            ),
            Samples::ThirtyTwo(pixels) => dispatch!(
                pixels,
                colortype::Gray32,
                GrayAlpha32,
                colortype::RGB32,
                colortype::RGBA32,
                colortype::CMYK32
            ),
            Samples::SignedThirtyTwo(pixels) => dispatch!(
                pixels,
                colortype::GrayI32,
                GrayAlphaI32,
                RGBI32,
                RGBAI32,
                CMYKI32
            ),
            Samples::Float(pixels) => dispatch!(
                pixels,
                colortype::Gray32Float,
                GrayAlpha32Float,
                colortype::RGB32Float,
                colortype::RGBA32Float,
                colortype::CMYK32Float
            ),
        }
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
            self.write_to::<C, _>(TiffEncoder::new_big(&mut output)?, pixels, width, height)?;
        } else {
            self.write_to::<C, _>(TiffEncoder::new(&mut output)?, pixels, width, height)?;
        }
        Ok(output.into_inner())
    }

    fn write_to<C: ColorType, K: TiffKind>(
        &self,
        encoder: TiffEncoder<&mut Cursor<Vec<u8>>, K>,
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
        if matches!(self.format, Format::GrayAlpha | Format::Rgba) {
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
