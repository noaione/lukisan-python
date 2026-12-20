//! Encoding helpers for `gambaran_dasar` images (`Raster`, `Picture`, and `ImageInfo`).
//!
//! Nothing is converted silently: layouts an encoder cannot represent return
//! [`Error::InvalidInput`]. Signed and 32-bit integer samples are preserved by
//! [`encode_tiff`] and refused by the other encoders. Planar YUV/YUVA pictures
//! are encoded as-is by [`encode_maroontree`], [`encode_libaom`], and
//! [`encode_webp`], and indexed palette pictures stay indexed in [`encode_png`].

use std::borrow::Cow;

use gambaran_dasar::color::Cicp;
use gambaran_dasar::decoder::ImageInfo;
use gambaran_dasar::pixel::SampleType as GambaranSample;
use gambaran_dasar::raster::{Picture, Raster};

use crate::jhm17::{self, Jhm17Format, Jhm17Options};
use crate::jpegli::{self, JpegFormat, JpegOptions};
use crate::jxl::{self, ColorEncoding, JxlFormat, JxlOptions};
use crate::libaom::{self, Color as LibaomColor, LibaomOptions, SourceFormat as LibaomFormat};
use crate::maroontree::{self, MaroontreeColor, MaroontreeFormat, MaroontreeOptions};
use crate::pixels::Pixels;
use crate::png::{self, PngColor, PngFormat, PngOptions};
use crate::tiff::{self, TiffFormat, TiffOptions};
use crate::webp::{self, WebpFormat, WebpOptions};
use crate::yuv::{YuvDescriptor, YuvSamples, YuvSubsampling};
use crate::{Error, Result};

const SDR_PRIMARIES: [u8; 2] = [1, 2];
const SDR_TRANSFERS: [u8; 4] = [1, 2, 6, 13];

/// Borrowed view over a `gambaran_dasar` [`Raster`] or [`Picture`] plus
/// optional container metadata.
#[derive(Debug, Clone, Copy)]
pub struct GambaranImage<'a> {
    source: ImageSource<'a>,
    icc_profile: Option<&'a [u8]>,
    exif: Option<&'a [u8]>,
    cicp: Option<Cicp>,
    cmyk: bool,
}

#[derive(Debug, Clone, Copy)]
enum ImageSource<'a> {
    Raster(&'a Raster),
    Picture(&'a Picture),
}

impl<'a> From<&'a Raster> for GambaranImage<'a> {
    fn from(raster: &'a Raster) -> Self {
        Self::from_raster(raster)
    }
}

impl<'a> From<&'a Picture> for GambaranImage<'a> {
    fn from(picture: &'a Picture) -> Self {
        Self::from_picture(picture)
    }
}

impl<'a> From<&'a GambaranImage<'a>> for GambaranImage<'a> {
    fn from(image: &'a GambaranImage<'a>) -> Self {
        *image
    }
}

impl<'a> GambaranImage<'a> {
    /// Wraps an interleaved [`Raster`].
    #[must_use]
    pub const fn from_raster(raster: &'a Raster) -> Self {
        Self {
            source: ImageSource::Raster(raster),
            icc_profile: None,
            exif: None,
            cicp: None,
            cmyk: false,
        }
    }

    /// Wraps a native [`Picture`] (interleaved, CMYK, indexed, or planar YUV/YUVA).
    #[must_use]
    pub const fn from_picture(picture: &'a Picture) -> Self {
        Self {
            source: ImageSource::Picture(picture),
            icc_profile: None,
            exif: None,
            cicp: picture.cicp,
            cmyk: false,
        }
    }

    /// Attaches metadata (ICC, Exif, CICP, and CMYK flag) from [`ImageInfo`].
    #[must_use]
    pub fn with_info(mut self, info: &'a ImageInfo) -> Self {
        if self.icc_profile.is_none() {
            self.icc_profile = info.icc_profile.as_deref();
        }
        if self.exif.is_none() {
            self.exif = info.exif.as_deref();
        }
        if self.cicp.is_none() {
            self.cicp = info.cicp;
        }
        self.cmyk = self.cmyk || info.color_type.is_cmyk();
        self
    }

    /// Overrides the embedded ICC profile.
    #[must_use]
    pub const fn with_icc_profile(mut self, icc_profile: &'a [u8]) -> Self {
        self.icc_profile = Some(icc_profile);
        self
    }

    /// Overrides the embedded Exif payload.
    #[must_use]
    pub const fn with_exif(mut self, exif: &'a [u8]) -> Self {
        self.exif = Some(exif);
        self
    }

    /// Overrides the CICP colour tag.
    #[must_use]
    pub const fn with_cicp(mut self, cicp: Cicp) -> Self {
        self.cicp = Some(cicp);
        self
    }

    /// Marks a 4-channel interleaved raster as CMYK instead of RGBA.
    #[must_use]
    pub const fn with_cmyk(mut self, cmyk: bool) -> Self {
        self.cmyk = cmyk;
        self
    }

    fn stripped_exif(&self) -> Option<Vec<u8>> {
        self.exif
            .map(|bytes| bytes.strip_prefix(b"Exif\0\0").unwrap_or(bytes).to_vec())
    }

    fn interleaved(&self) -> Result<(&'a Raster, Layout)> {
        let raster = match self.source {
            ImageSource::Raster(raster) => raster,
            ImageSource::Picture(picture) => {
                if picture.palette.is_some() {
                    return Err(Error::invalid(
                        "indexed palette image is not an interleaved buffer; call convert() first",
                    ));
                }
                if picture.planes.len() != 1 {
                    return Err(Error::invalid(
                        "planar YUV image is not an interleaved buffer; call convert() first",
                    ));
                }
                &picture.planes[0]
            }
        };
        let layout = Layout::of(raster, self.cmyk)?;
        Ok((raster, layout))
    }

    fn yuv_picture(&self) -> Option<(&'a Picture, YuvDescriptor)> {
        let ImageSource::Picture(picture) = self.source else {
            return None;
        };
        if picture.palette.is_some() || !matches!(picture.planes.len(), 3 | 4) {
            return None;
        }
        let luma = &picture.planes[0];
        let chroma = &picture.planes[1];
        let subsampling = match (
            chroma.width == luma.width,
            chroma.height == luma.height,
            chroma.width == luma.width.div_ceil(2),
            chroma.height == luma.height.div_ceil(2),
        ) {
            (true, true, _, _) => YuvSubsampling::S444,
            (false, true, true, _) => YuvSubsampling::S422,
            (true, false, _, true) => YuvSubsampling::S440,
            (false, false, true, true) => YuvSubsampling::S420,
            _ => return None,
        };
        let descriptor = YuvDescriptor {
            width: luma.width as usize,
            height: luma.height as usize,
            bit_depth: luma.bit_depth,
            alpha: picture.planes.len() == 4,
            subsampling,
            chroma_site: (subsampling != YuvSubsampling::S444).then_some(picture.site),
            cicp: self
                .cicp
                .map(|c| (c.primaries, c.transfer, c.matrix, c.full_range)),
        };
        Some((picture, descriptor))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChannelLayout {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
    Cmyk,
}

#[derive(Debug, Clone, Copy)]
struct Layout {
    width: usize,
    height: usize,
    channels: ChannelLayout,
    bit_depth: u8,
    sample: GambaranSample,
}

impl Layout {
    fn of(raster: &Raster, cmyk: bool) -> Result<Self> {
        let channels = match (raster.channels, cmyk) {
            (1, false) => ChannelLayout::Gray,
            (2, false) => ChannelLayout::GrayAlpha,
            (3, false) => ChannelLayout::Rgb,
            (4, false) => ChannelLayout::Rgba,
            (4, true) => ChannelLayout::Cmyk,
            (other, _) => {
                return Err(Error::invalid(format!(
                    "no encoder takes a {other}-channel interleaved image; call convert() first"
                )));
            }
        };
        Ok(Self {
            width: raster.width as usize,
            height: raster.height as usize,
            channels,
            bit_depth: raster.bit_depth,
            sample: raster.sample(),
        })
    }

    fn mode_name(self) -> &'static str {
        match (self.channels, self.bit_depth, self.sample) {
            (ChannelLayout::Gray, _, GambaranSample::Float) => "F",
            (ChannelLayout::Gray, 16, GambaranSample::Signed) => "I;16S",
            (ChannelLayout::Gray, 16, GambaranSample::Integer) => "I;16",
            (ChannelLayout::Gray, 32, GambaranSample::Signed) => "I;32S",
            (ChannelLayout::Gray, 32, GambaranSample::Integer) => "I;32",
            (ChannelLayout::Gray, _, _) => "L",
            (ChannelLayout::GrayAlpha, _, _) => "LA",
            (ChannelLayout::Rgb, _, _) => "RGB",
            (ChannelLayout::Rgba, _, _) => "RGBA",
            (ChannelLayout::Cmyk, _, _) => "CMYK",
        }
    }

    fn refuse(self, encoder: &str) -> Error {
        let kind = match (self.sample, self.bit_depth) {
            (GambaranSample::Float, _) => Cow::Borrowed("float"),
            (GambaranSample::Signed, depth) => Cow::Owned(format!("signed {depth}-bit")),
            (GambaranSample::Integer, 32) => Cow::Borrowed("32-bit unsigned"),
            (GambaranSample::Integer, depth) => Cow::Owned(format!("{depth}-bit")),
        };
        Error::invalid(format!(
            "{encoder} cannot take {kind} {} images; call convert() first",
            self.mode_name()
        ))
    }
}

enum DecodedSamples<'a> {
    U8(&'a [u8]),
    I8(Vec<i8>),
    U16(Vec<u16>),
    I16(Vec<i16>),
    U32(Vec<u32>),
    I32(Vec<i32>),
    F32(Vec<f32>),
}

impl<'a> DecodedSamples<'a> {
    fn as_pixels(&self) -> Pixels<'_> {
        match self {
            Self::U8(s) => Pixels::U8(s),
            Self::I8(v) => Pixels::I8(v),
            Self::U16(v) => Pixels::U16(v),
            Self::I16(v) => Pixels::I16(v),
            Self::U32(v) => Pixels::U32(v),
            Self::I32(v) => Pixels::I32(v),
            Self::F32(v) => Pixels::F32(v),
        }
    }
}

fn decode_u16(bytes: &[u8]) -> Result<Vec<u16>> {
    let (chunks, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(Error::invalid("16-bit raster byte length is not even"));
    }
    Ok(chunks.iter().copied().map(u16::from_ne_bytes).collect())
}

fn decode_i16(bytes: &[u8]) -> Result<Vec<i16>> {
    let (chunks, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(Error::invalid("16-bit raster byte length is not even"));
    }
    Ok(chunks.iter().copied().map(i16::from_ne_bytes).collect())
}

fn decode_u32(bytes: &[u8]) -> Result<Vec<u32>> {
    let (chunks, remainder) = bytes.as_chunks::<4>();
    if !remainder.is_empty() {
        return Err(Error::invalid(
            "32-bit raster byte length is not a multiple of 4",
        ));
    }
    Ok(chunks.iter().copied().map(u32::from_ne_bytes).collect())
}

fn decode_i32(bytes: &[u8]) -> Result<Vec<i32>> {
    let (chunks, remainder) = bytes.as_chunks::<4>();
    if !remainder.is_empty() {
        return Err(Error::invalid(
            "32-bit raster byte length is not a multiple of 4",
        ));
    }
    Ok(chunks.iter().copied().map(i32::from_ne_bytes).collect())
}

fn decode_f32(bytes: &[u8]) -> Result<Vec<f32>> {
    let (chunks, remainder) = bytes.as_chunks::<4>();
    if !remainder.is_empty() {
        return Err(Error::invalid(
            "float32 raster byte length is not a multiple of 4",
        ));
    }
    Ok(chunks.iter().copied().map(f32::from_ne_bytes).collect())
}

fn decode_samples(raster: &Raster) -> Result<DecodedSamples<'_>> {
    match (raster.sample(), raster.bit_depth) {
        (GambaranSample::Float, 32) => Ok(DecodedSamples::F32(decode_f32(&raster.data)?)),
        (GambaranSample::Signed, 8) => Ok(DecodedSamples::I8(
            raster.data.iter().map(|&b| b as i8).collect(),
        )),
        (GambaranSample::Signed, 9..=16) => Ok(DecodedSamples::I16(decode_i16(&raster.data)?)),
        (GambaranSample::Signed, 32) => Ok(DecodedSamples::I32(decode_i32(&raster.data)?)),
        (GambaranSample::Integer, 1..=8) => Ok(DecodedSamples::U8(&raster.data)),
        (GambaranSample::Integer, 9..=16) => Ok(DecodedSamples::U16(decode_u16(&raster.data)?)),
        (GambaranSample::Integer, 32) => Ok(DecodedSamples::U32(decode_u32(&raster.data)?)),
        (sample, depth) => Err(Error::invalid(format!(
            "unsupported raster sample type {sample:?} at {depth} bits"
        ))),
    }
}

fn check_wide_color_tag(image: &GambaranImage<'_>, has_icc: bool) -> Option<(u8, u8)> {
    let cicp = image.cicp?;
    if has_icc {
        return None;
    }
    if SDR_PRIMARIES.contains(&cicp.primaries) && SDR_TRANSFERS.contains(&cicp.transfer) {
        return None;
    }
    Some((cicp.primaries, cicp.transfer))
}

fn refuse_color_tag(encoder: &str, primaries: u8, transfer: u8) -> Error {
    Error::invalid(format!(
        "{encoder} cannot tag colour primaries {primaries} with transfer {transfer}; \
         pass icc_profile to say what the samples are"
    ))
}

fn copy_yuv_samples(picture: &Picture, descriptor: &YuvDescriptor) -> Result<YuvSamples> {
    if descriptor.bit_depth <= 8 {
        let mut out: [Vec<u8>; 4] = Default::default();
        for (slot, plane) in out.iter_mut().zip(&picture.planes) {
            *slot = plane.data.clone();
        }
        Ok(YuvSamples::U8(out))
    } else {
        let mut out: [Vec<u16>; 4] = Default::default();
        for (slot, plane) in out.iter_mut().zip(&picture.planes) {
            *slot = decode_u16(&plane.data)?;
        }
        Ok(YuvSamples::U16(out))
    }
}

/// Encodes a `gambaran` image into JPEG XL.
pub fn encode_jxl<'a>(
    image: impl Into<GambaranImage<'a>>,
    options: &JxlOptions,
) -> Result<Vec<u8>> {
    let image = image.into();
    let image = &image;
    let (raster, layout) = image.interleaved()?;
    if layout.sample == GambaranSample::Signed
        || (layout.bit_depth == 32 && layout.sample == GambaranSample::Integer)
    {
        return Err(layout.refuse("jxl"));
    }
    let format = match (layout.sample, layout.channels, layout.bit_depth) {
        (GambaranSample::Float, ChannelLayout::Gray, 32) => JxlFormat::GrayF32,
        (GambaranSample::Float, ChannelLayout::Rgb, 32) => JxlFormat::RgbF32,
        (GambaranSample::Float, ChannelLayout::Rgba, 32) => JxlFormat::RgbaF32,
        (GambaranSample::Integer, ChannelLayout::Cmyk, 8) => JxlFormat::Cmyk8,
        (GambaranSample::Integer, ChannelLayout::Cmyk, 16) => JxlFormat::Cmyk16,
        (GambaranSample::Integer, ChannelLayout::Gray, 8) => JxlFormat::Gray8,
        (GambaranSample::Integer, ChannelLayout::Gray, 10) => JxlFormat::Gray10,
        (GambaranSample::Integer, ChannelLayout::Gray, 12) => JxlFormat::Gray12,
        (GambaranSample::Integer, ChannelLayout::Gray, 16) => JxlFormat::Gray16,
        (GambaranSample::Integer, ChannelLayout::GrayAlpha, 8) => JxlFormat::GrayAlpha8,
        (GambaranSample::Integer, ChannelLayout::GrayAlpha, 10) => JxlFormat::GrayAlpha10,
        (GambaranSample::Integer, ChannelLayout::GrayAlpha, 12) => JxlFormat::GrayAlpha12,
        (GambaranSample::Integer, ChannelLayout::GrayAlpha, 16) => JxlFormat::GrayAlpha16,
        (GambaranSample::Integer, ChannelLayout::Rgb, 8) => JxlFormat::Rgb8,
        (GambaranSample::Integer, ChannelLayout::Rgb, 10) => JxlFormat::Rgb10,
        (GambaranSample::Integer, ChannelLayout::Rgb, 12) => JxlFormat::Rgb12,
        (GambaranSample::Integer, ChannelLayout::Rgb, 16) => JxlFormat::Rgb16,
        (GambaranSample::Integer, ChannelLayout::Rgba, 8) => JxlFormat::Rgba8,
        (GambaranSample::Integer, ChannelLayout::Rgba, 10) => JxlFormat::Rgba10,
        (GambaranSample::Integer, ChannelLayout::Rgba, 12) => JxlFormat::Rgba12,
        (GambaranSample::Integer, ChannelLayout::Rgba, 16) => JxlFormat::Rgba16,
        _ => return Err(layout.refuse("jxl")),
    };

    let mut opts = options.clone();
    opts.format = format;
    if opts.icc_profile.is_none() {
        opts.icc_profile = image.icc_profile.map(<[u8]>::to_vec);
    }
    if opts.exif.is_none() {
        opts.exif = image.stripped_exif();
    }
    if opts.color_space.is_none()
        && let Some((primaries, transfer)) = check_wide_color_tag(image, opts.icc_profile.is_some())
    {
        opts.color_space = Some(match (primaries, transfer) {
            (12, 13) => ColorEncoding::display_p3(),
            (9, 16) => ColorEncoding::bt2020_pq(),
            (9, 18) => ColorEncoding::bt2020_hlg(),
            _ => return Err(refuse_color_tag("jxl", primaries, transfer)),
        });
    }

    let samples = decode_samples(raster)?;
    jxl::encode(samples.as_pixels(), layout.width, layout.height, &opts)
}

/// Encodes a `gambaran` image into JPEG with jpegli. Alpha is dropped and Exif is not carried.
pub fn encode_jpeg<'a>(
    image: impl Into<GambaranImage<'a>>,
    options: &JpegOptions,
) -> Result<Vec<u8>> {
    let image = image.into();
    let image = &image;
    let (raster, layout) = image.interleaved()?;
    if layout.sample == GambaranSample::Signed
        || (layout.bit_depth == 32 && layout.sample == GambaranSample::Integer)
    {
        return Err(layout.refuse("jpeg"));
    }
    let format = match (layout.channels, layout.bit_depth) {
        (ChannelLayout::Gray, 8) => JpegFormat::Gray,
        (ChannelLayout::Gray, 16) => JpegFormat::Gray16,
        (ChannelLayout::Gray, 32) => JpegFormat::GrayF32,
        (ChannelLayout::Rgb, 8) => JpegFormat::Rgb,
        (ChannelLayout::Rgb, 16) => JpegFormat::Rgb16,
        (ChannelLayout::Rgb, 32) => JpegFormat::RgbF32,
        (ChannelLayout::Rgba, 8) => JpegFormat::ExtRgba,
        (ChannelLayout::Rgba, 16) => JpegFormat::Rgba16,
        (ChannelLayout::Cmyk, 8) => JpegFormat::Cmyk,
        _ => return Err(layout.refuse("jpeg")),
    };

    let mut opts = options.clone();
    opts.format = format;
    if opts.xyb != Some(true) && opts.icc_profile.is_none() {
        opts.icc_profile = image.icc_profile.map(<[u8]>::to_vec);
    }
    if let Some((primaries, transfer)) = check_wide_color_tag(image, opts.icc_profile.is_some()) {
        return Err(refuse_color_tag("jpeg", primaries, transfer));
    }

    if format == JpegFormat::Cmyk {
        // JPEG readers expect Adobe's inverted inks, and jpegli stores what it gets.
        let inverted: Vec<u8> = raster.data.iter().map(|&b| 255 - b).collect();
        return jpegli::encode(inverted.as_slice(), layout.width, layout.height, &opts);
    }

    let samples = decode_samples(raster)?;
    jpegli::encode(samples.as_pixels(), layout.width, layout.height, &opts)
}

/// Encodes a `gambaran` image into JPEG with jhm17. Alpha is dropped.
pub fn encode_jhm17<'a>(
    image: impl Into<GambaranImage<'a>>,
    options: &Jhm17Options,
) -> Result<Vec<u8>> {
    let image = image.into();
    let image = &image;
    let (raster, layout) = image.interleaved()?;
    if layout.sample == GambaranSample::Signed || layout.bit_depth != 8 {
        return Err(layout.refuse("jhm17"));
    }
    let format = match layout.channels {
        ChannelLayout::Gray => Jhm17Format::Gray,
        ChannelLayout::Rgb => Jhm17Format::Rgb,
        ChannelLayout::Rgba => Jhm17Format::Rgba,
        ChannelLayout::Cmyk => Jhm17Format::Cmyk,
        ChannelLayout::GrayAlpha => return Err(layout.refuse("jhm17")),
    };

    let mut opts = options.clone();
    opts.format = format;
    if opts.icc_profile.is_none() {
        opts.icc_profile = image.icc_profile.map(<[u8]>::to_vec);
    }
    if opts.exif.is_none() {
        opts.exif = image.stripped_exif();
    }
    if let Some((primaries, transfer)) = check_wide_color_tag(image, opts.icc_profile.is_some()) {
        return Err(refuse_color_tag("jhm17", primaries, transfer));
    }

    jhm17::encode(&raster.data, layout.width, layout.height, &opts)
}

/// Encodes a `gambaran` image into AVIF with maroontree. YUV planes are coded as-is.
pub fn encode_maroontree<'a>(
    image: impl Into<GambaranImage<'a>>,
    options: &MaroontreeOptions,
) -> Result<Vec<u8>> {
    let image = image.into();
    let image = &image;
    let mut opts = options.clone();
    if opts.icc_profile.is_none() {
        opts.icc_profile = image.icc_profile.map(<[u8]>::to_vec);
    }
    if opts.exif.is_none() {
        opts.exif = image.stripped_exif();
    }
    if let Some((picture, descriptor)) = image.yuv_picture() {
        let samples = copy_yuv_samples(picture, &descriptor)?;
        return maroontree::encode_yuv(&descriptor, samples, &opts);
    }

    let (raster, layout) = image.interleaved()?;
    if layout.sample != GambaranSample::Integer
        || !matches!(layout.bit_depth, 8 | 10 | 12)
        || layout.channels == ChannelLayout::Cmyk
    {
        return Err(layout.refuse("maroontree"));
    }
    opts.format = match layout.channels {
        ChannelLayout::Gray => MaroontreeFormat::Gray,
        ChannelLayout::GrayAlpha => MaroontreeFormat::GrayAlpha,
        ChannelLayout::Rgb => MaroontreeFormat::Rgb,
        ChannelLayout::Rgba => MaroontreeFormat::Rgba,
        ChannelLayout::Cmyk => unreachable!(),
    };
    opts.bit_depth = layout.bit_depth;
    if opts.color.is_none()
        && let Some((primaries, transfer)) = check_wide_color_tag(image, opts.icc_profile.is_some())
    {
        if (primaries, transfer) == (9, 16) {
            opts.color = Some(MaroontreeColor::Bt2020Pq);
        } else {
            return Err(refuse_color_tag("maroontree", primaries, transfer));
        }
    }

    let samples = decode_samples(raster)?;
    maroontree::encode(samples.as_pixels(), layout.width, layout.height, &opts)
}

/// Encodes a `gambaran` image into AVIF with libaom. YUV planes are coded as-is.
pub fn encode_libaom<'a>(
    image: impl Into<GambaranImage<'a>>,
    options: &LibaomOptions,
) -> Result<Vec<u8>> {
    let image = image.into();
    let image = &image;
    let mut opts = options.clone();
    if opts.icc_profile.is_none() {
        opts.icc_profile = image.icc_profile.map(<[u8]>::to_vec);
    }
    if opts.exif.is_none() {
        opts.exif = image.stripped_exif();
    }
    if let Some((picture, descriptor)) = image.yuv_picture() {
        let samples = copy_yuv_samples(picture, &descriptor)?;
        return libaom::encode_yuv(&descriptor, samples, &opts);
    }

    let (raster, layout) = image.interleaved()?;
    if layout.sample != GambaranSample::Integer
        || !matches!(layout.bit_depth, 8 | 10 | 12)
        || layout.channels == ChannelLayout::Cmyk
    {
        return Err(layout.refuse("libaom"));
    }
    opts.format = match layout.channels {
        ChannelLayout::Gray => LibaomFormat::Gray,
        ChannelLayout::GrayAlpha => LibaomFormat::GrayAlpha,
        ChannelLayout::Rgb => LibaomFormat::Rgb,
        ChannelLayout::Rgba => LibaomFormat::Rgba,
        ChannelLayout::Cmyk => unreachable!(),
    };
    opts.bit_depth = layout.bit_depth;
    if let Some((primaries, transfer)) = check_wide_color_tag(image, opts.icc_profile.is_some()) {
        if (primaries, transfer) == (9, 16) {
            opts.color = LibaomColor::bt2020_pq();
        } else {
            return Err(refuse_color_tag("libaom", primaries, transfer));
        }
    }

    let samples = decode_samples(raster)?;
    libaom::encode(samples.as_pixels(), layout.width, layout.height, &opts)
}

/// Encodes a `gambaran` image into PNG. Indexed palette pictures stay indexed.
pub fn encode_png<'a>(
    image: impl Into<GambaranImage<'a>>,
    options: &PngOptions,
) -> Result<Vec<u8>> {
    let image = image.into();
    let image = &image;
    let mut opts = options.clone();
    if opts.icc_profile.is_none() {
        opts.icc_profile = image.icc_profile.map(<[u8]>::to_vec);
    }
    if opts.exif.is_none() {
        opts.exif = image.stripped_exif();
    }
    if opts.color.is_none()
        && let Some((primaries, transfer)) = check_wide_color_tag(image, opts.icc_profile.is_some())
    {
        opts.color = Some(match (primaries, transfer) {
            (12, 13) => PngColor::DisplayP3,
            (9, 16) => PngColor::Bt2020Pq,
            (9, 18) => PngColor::Bt2020Hlg,
            _ => return Err(refuse_color_tag("png", primaries, transfer)),
        });
    }

    if let ImageSource::Picture(picture) = image.source
        && let Some(palette) = &picture.palette
    {
        if palette.bit_depth != 8 || palette.sample() != GambaranSample::Integer {
            return Err(Error::invalid(
                "png palettes are 8-bit; call convert() first",
            ));
        }
        let channels = palette.width as usize;
        let entries = palette.height as usize;
        if !matches!(channels, 3 | 4) {
            return Err(Error::invalid(
                "png palette must have 3 (RGB) or 4 (RGBA) channels",
            ));
        }
        let bit_depth = [1u8, 2, 4, 8]
            .into_iter()
            .find(|&depth| entries <= (1usize << depth))
            .ok_or_else(|| {
                Error::invalid(format!(
                    "png cannot index {entries} colours; call convert() first"
                ))
            })?;
        let mut rgb = Vec::with_capacity(entries * 3);
        let mut alpha = Vec::with_capacity(entries);
        for chunk in palette.data.chunks_exact(channels) {
            rgb.extend_from_slice(&chunk[..3]);
            if channels == 4 {
                alpha.push(chunk[3]);
            }
        }
        opts.format = PngFormat::Indexed;
        opts.bit_depth = bit_depth;
        opts.palette = Some(rgb);
        opts.transparent_color = None;
        opts.transparency = if channels == 4 {
            while alpha.last() == Some(&0xFF) {
                alpha.pop();
            }
            (!alpha.is_empty()).then_some(alpha)
        } else {
            None
        };
        let indices = &picture.planes[0];
        return png::encode(
            indices.data.as_slice(),
            indices.width as usize,
            indices.height as usize,
            &opts,
        );
    }

    let (raster, layout) = image.interleaved()?;
    if layout.sample != GambaranSample::Integer
        || layout.bit_depth == 32
        || layout.channels == ChannelLayout::Cmyk
    {
        return Err(layout.refuse("png"));
    }
    opts.format = match layout.channels {
        ChannelLayout::Gray => PngFormat::Gray,
        ChannelLayout::GrayAlpha => PngFormat::GrayAlpha,
        ChannelLayout::Rgb => PngFormat::Rgb,
        ChannelLayout::Rgba => PngFormat::Rgba,
        ChannelLayout::Cmyk => unreachable!(),
    };
    opts.bit_depth = layout.bit_depth;

    let samples = decode_samples(raster)?;
    png::encode(samples.as_pixels(), layout.width, layout.height, &opts)
}

/// Encodes a `gambaran` image into TIFF. Exif is not carried.
pub fn encode_tiff<'a>(
    image: impl Into<GambaranImage<'a>>,
    options: &TiffOptions,
) -> Result<Vec<u8>> {
    let image = image.into();
    let image = &image;
    let (raster, layout) = image.interleaved()?;
    if !matches!(layout.bit_depth, 8 | 16 | 32) {
        return Err(layout.refuse("tiff"));
    }
    let mut opts = options.clone();
    opts.format = match layout.channels {
        ChannelLayout::Gray => TiffFormat::Gray,
        ChannelLayout::GrayAlpha => TiffFormat::GrayAlpha,
        ChannelLayout::Rgb => TiffFormat::Rgb,
        ChannelLayout::Rgba => TiffFormat::Rgba,
        ChannelLayout::Cmyk => TiffFormat::Cmyk,
    };
    opts.bit_depth = layout.bit_depth;
    if opts.icc_profile.is_none() {
        opts.icc_profile = image.icc_profile.map(<[u8]>::to_vec);
    }
    if let Some((primaries, transfer)) = check_wide_color_tag(image, opts.icc_profile.is_some()) {
        return Err(refuse_color_tag("tiff", primaries, transfer));
    }

    let samples = decode_samples(raster)?;
    tiff::encode(samples.as_pixels(), layout.width, layout.height, &opts)
}

/// Encodes a `gambaran` image into WebP.
///
/// Lossy 8-bit 4:2:0 BT.601 limited-range YUV planes with centred chroma are
/// coded as-is.
pub fn encode_webp<'a>(
    image: impl Into<GambaranImage<'a>>,
    options: &WebpOptions,
) -> Result<Vec<u8>> {
    let image = image.into();
    let image = &image;
    let mut opts = options.clone();
    if opts.icc_profile.is_none() {
        opts.icc_profile = image.icc_profile.map(<[u8]>::to_vec);
    }
    if let Some((primaries, transfer)) = check_wide_color_tag(image, opts.icc_profile.is_some()) {
        return Err(refuse_color_tag("webp", primaries, transfer));
    }

    if let Some((picture, descriptor)) = image.yuv_picture() {
        if descriptor.bit_depth != 8 {
            return Err(Error::invalid(
                "WebP only takes 8-bit 4:2:0 BT.601 limited range planes with centred chroma; call image.convert(\"RGB\") first",
            ));
        }
        let mut planes: [Vec<u8>; 4] = Default::default();
        for (slot, plane) in planes.iter_mut().zip(&picture.planes) {
            *slot = plane.data.clone();
        }
        return webp::encode_yuv(&descriptor, planes, &opts);
    }

    let (raster, layout) = image.interleaved()?;
    if layout.sample == GambaranSample::Signed
        || layout.bit_depth != 8
        || layout.channels == ChannelLayout::Cmyk
    {
        return Err(layout.refuse("webp"));
    }
    opts.format = match layout.channels {
        ChannelLayout::Gray => WebpFormat::Gray,
        ChannelLayout::GrayAlpha => WebpFormat::GrayAlpha,
        ChannelLayout::Rgb => WebpFormat::Rgb,
        ChannelLayout::Rgba => WebpFormat::Rgba,
        ChannelLayout::Cmyk => unreachable!(),
    };
    if opts.exif.is_none() {
        opts.exif = image.stripped_exif();
    }

    webp::encode(&raster.data, layout.width, layout.height, &opts)
}
