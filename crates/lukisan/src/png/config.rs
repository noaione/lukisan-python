//! Options and validated encoder for PNG encoding.

use std::borrow::Cow;

use png::text_metadata::{ITXtChunk, TEXtChunk, ZTXtChunk};
use png::{
    BitDepth, ColorType, DeflateCompression, Encoder, EncodingError, Filter, Info, PixelDimensions,
    ScaledFloat, SourceChromaticities, SrgbRenderingIntent, Unit, Writer,
};

use crate::pixels::{Pixels, SampleType, check_sample_count};
use crate::{Error, Result};

/// Largest dimension the PNG header can state.
pub const MAX_DIMENSION: usize = 0x7FFF_FFFF;

/// PNG pixel format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PngFormat {
    Gray,
    GrayAlpha,
    #[default]
    Rgb,
    Rgba,
    Indexed,
}

impl PngFormat {
    fn color_type(self) -> ColorType {
        match self {
            Self::Gray => ColorType::Grayscale,
            Self::GrayAlpha => ColorType::GrayscaleAlpha,
            Self::Rgb => ColorType::Rgb,
            Self::Rgba => ColorType::Rgba,
            Self::Indexed => ColorType::Indexed,
        }
    }

    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray | Self::Indexed => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

/// PNG row filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngFilter {
    None,
    Sub,
    Up,
    Avg,
    Paeth,
    Adaptive,
    MinEntropy,
}

impl PngFilter {
    fn to_png(self) -> Filter {
        match self {
            Self::None => Filter::NoFilter,
            Self::Sub => Filter::Sub,
            Self::Up => Filter::Up,
            Self::Avg => Filter::Avg,
            Self::Paeth => Filter::Paeth,
            Self::Adaptive => Filter::Adaptive,
            Self::MinEntropy => Filter::MinEntropy,
        }
    }
}

/// sRGB rendering intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngIntent {
    Perceptual,
    Relative,
    Saturation,
    Absolute,
}

impl PngIntent {
    fn to_png(self) -> SrgbRenderingIntent {
        match self {
            Self::Perceptual => SrgbRenderingIntent::Perceptual,
            Self::Relative => SrgbRenderingIntent::RelativeColorimetric,
            Self::Saturation => SrgbRenderingIntent::Saturation,
            Self::Absolute => SrgbRenderingIntent::AbsoluteColorimetric,
        }
    }
}

/// Named cICP chunks for PNG (RGB, identity matrix, full range).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngColor {
    Srgb,
    Bt709,
    DisplayP3,
    Bt2020Pq,
    Bt2020Hlg,
}

impl PngColor {
    const fn cicp(self) -> [u8; 4] {
        match self {
            Self::Srgb => [1, 13, 0, 1],
            Self::Bt709 => [1, 1, 0, 1],
            Self::DisplayP3 => [12, 13, 0, 1],
            Self::Bt2020Pq => [9, 16, 0, 1],
            Self::Bt2020Hlg => [9, 18, 0, 1],
        }
    }
}

/// Transparent colour key stored in `tRNS` for gray or RGB PNGs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransparentColor {
    Gray(u16),
    Rgb([u16; 3]),
}

/// Options for one PNG encode.
#[derive(Debug, Clone)]
pub struct PngOptions {
    pub format: PngFormat,
    pub bit_depth: u8,
    pub compression: Option<u8>,
    pub ultra_fast: bool,
    pub pack_gray: bool,
    pub filter: Option<PngFilter>,
    pub palette: Option<Vec<u8>>,
    pub transparency: Option<Vec<u8>>,
    pub transparent_color: Option<TransparentColor>,
    pub dpi: Option<f32>,
    pub gamma: Option<f32>,
    pub chromaticities: Option<[f32; 8]>,
    pub srgb_intent: Option<PngIntent>,
    pub text: Vec<(String, String)>,
    pub compress_text: bool,
    pub color: Option<PngColor>,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
}

impl Default for PngOptions {
    fn default() -> Self {
        Self {
            format: PngFormat::Rgb,
            bit_depth: 8,
            compression: None,
            ultra_fast: false,
            pack_gray: false,
            filter: None,
            palette: None,
            transparency: None,
            transparent_color: None,
            dpi: None,
            gamma: None,
            chromaticities: None,
            srgb_intent: None,
            text: Vec::new(),
            compress_text: false,
            color: None,
            icc_profile: None,
            exif: None,
        }
    }
}

impl PngOptions {
    /// Creates default options for the given pixel format.
    #[must_use]
    pub fn new(format: PngFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_format(mut self, format: PngFormat) -> Self {
        self.format = format;
        self
    }

    #[must_use]
    pub fn with_bit_depth(mut self, bit_depth: u8) -> Self {
        self.bit_depth = bit_depth;
        self
    }

    #[must_use]
    pub fn with_compression(mut self, compression: u8) -> Self {
        self.compression = Some(compression);
        self
    }

    #[must_use]
    pub fn with_ultra_fast(mut self, ultra_fast: bool) -> Self {
        self.ultra_fast = ultra_fast;
        self
    }

    /// Pack 8-bit grayscale buffers with at most 16 distinct shades into native 1/2/4-bit
    /// grayscale (when all shades are exact uniform levels) or luminance-sorted indexed PNG.
    #[must_use]
    pub fn with_pack_gray(mut self, pack_gray: bool) -> Self {
        self.pack_gray = pack_gray;
        self
    }

    #[must_use]
    pub fn with_color(mut self, color: PngColor) -> Self {
        self.color = Some(color);
        self
    }

    #[must_use]
    pub fn with_icc_profile(mut self, icc_profile: Vec<u8>) -> Self {
        self.icc_profile = Some(icc_profile);
        self
    }

    #[must_use]
    pub fn with_exif(mut self, exif: Vec<u8>) -> Self {
        self.exif = Some(exif);
        self
    }
}

/// Fills a 16-bit word with a 10 or 12-bit sample by repeating its high bits,
/// so white stays white and `>> shift` is lossless.
fn widen(sample: u16, bits: u8) -> u16 {
    let (sample, bits) = (u32::from(sample), u32::from(bits));
    ((sample << (16 - bits)) | (sample >> (2 * bits - 16))) as u16
}

fn color_key(
    key: Option<TransparentColor>,
    color_type: ColorType,
    bit_depth: u8,
) -> Result<Option<Vec<u8>>> {
    let Some(key) = key else {
        return Ok(None);
    };
    let (samples, channels) = match (color_type, key) {
        (ColorType::Grayscale, TransparentColor::Gray(gray)) => (vec![gray], 1),
        (ColorType::Rgb, TransparentColor::Rgb(rgb)) => (rgb.to_vec(), 3),
        (ColorType::Grayscale | ColorType::Rgb, _) => {
            let expected = if color_type == ColorType::Grayscale {
                1
            } else {
                3
            };
            let limit = (1u32 << bit_depth) - 1;
            return Err(Error::invalid(format!(
                "option 'transparent_color' needs {expected} value(s) in 0..={limit}"
            )));
        }
        _ => {
            return Err(Error::invalid(
                "'transparent_color' needs format \"gray\" or \"rgb\"",
            ));
        }
    };
    let limit = (1u32 << bit_depth) - 1;
    if samples.len() != channels || samples.iter().any(|&sample| u32::from(sample) > limit) {
        return Err(Error::invalid(format!(
            "option 'transparent_color' needs {channels} value(s) in 0..={limit}"
        )));
    }
    Ok(Some(
        samples
            .into_iter()
            .flat_map(|sample| {
                // The key must match the stored samples, which 10 and 12-bit widen.
                if matches!(bit_depth, 10 | 12) {
                    widen(sample, bit_depth).to_be_bytes()
                } else {
                    sample.to_be_bytes()
                }
            })
            .collect(),
    ))
}

fn check_range<T: Copy + Into<u32>>(pixels: &[T], limit: u32) -> Result<()> {
    if pixels.iter().any(|&sample| sample.into() > limit) {
        return Err(Error::invalid(format!(
            "pixel values must be in 0..={limit}"
        )));
    }
    Ok(())
}

/// Validated PNG encoder.
pub struct PngEncoder {
    color_type: ColorType,
    bit_depth: u8,
    pack_gray: bool,
    compression: DeflateCompression,
    filter: Option<Filter>,
    palette: Option<Vec<u8>>,
    transparency: Option<Vec<u8>>,
    dpi: Option<f32>,
    gamma: Option<f32>,
    chromaticities: Option<[f32; 8]>,
    srgb_intent: Option<SrgbRenderingIntent>,
    text: Vec<(String, String)>,
    compress_text: bool,
    cicp: Option<[u8; 4]>,
    icc_profile: Option<Vec<u8>>,
    exif: Option<Vec<u8>>,
}

impl PngEncoder {
    /// Validates `options` and constructs a reusable PNG encoder.
    pub fn new(options: PngOptions) -> Result<Self> {
        let color_type = options.format.color_type();
        let bit_depth = options.bit_depth;
        let depths: &[u8] = match color_type {
            ColorType::Indexed => &[1, 2, 4, 8],
            ColorType::Grayscale => &[1, 2, 4, 8, 10, 12, 16],
            _ => &[8, 10, 12, 16],
        };
        if !depths.contains(&bit_depth) {
            return Err(Error::invalid(format!(
                "option 'bit_depth' must be one of {depths:?} for this format, got {bit_depth}"
            )));
        }

        if options.compression.is_some_and(|level| level > 9) {
            return Err(Error::invalid("option 'compression' must be in 0..=9"));
        }
        if options.ultra_fast && options.compression.is_some() {
            return Err(Error::invalid(
                "pass either 'ultra_fast' or 'compression', not both",
            ));
        }
        let filter = options.filter.map(PngFilter::to_png);
        // ultra_fast pairs with the Up filter, and storing pairs with none.
        let (compression, filter) = match (options.ultra_fast, options.compression.unwrap_or(6)) {
            (true, _) => (
                DeflateCompression::FdeflateUltraFast,
                filter.or(Some(Filter::Up)),
            ),
            (false, 0) => (
                DeflateCompression::NoCompression,
                filter.or(Some(Filter::NoFilter)),
            ),
            (false, level) => (DeflateCompression::Level(level), filter),
        };

        if color_type == ColorType::Indexed {
            let Some(palette) = &options.palette else {
                return Err(Error::invalid(
                    "format \"indexed\" needs the 'palette' option",
                ));
            };
            let entries = palette.len() / 3;
            if !palette.len().is_multiple_of(3) || !(1..=1 << bit_depth).contains(&entries) {
                return Err(Error::invalid(format!(
                    "option 'palette' must hold 1..={} RGB triples at bit_depth {bit_depth}",
                    1u32 << bit_depth
                )));
            }
            if options
                .transparency
                .as_ref()
                .is_some_and(|alpha| alpha.is_empty() || alpha.len() > entries)
            {
                return Err(Error::invalid(
                    "option 'transparency' needs 1 byte per palette entry at most",
                ));
            }
        } else if options.palette.is_some() || options.transparency.is_some() {
            return Err(Error::invalid(
                "'palette' and 'transparency' need format \"indexed\"",
            ));
        }
        let transparency =
            options
                .transparency
                .or(color_key(options.transparent_color, color_type, bit_depth)?);

        if options
            .dpi
            .is_some_and(|dpi| !(0.0254..=1_000_000.0).contains(&dpi))
        {
            return Err(Error::invalid("option 'dpi' must be in 0.0254..=1000000"));
        }
        if options
            .gamma
            .is_some_and(|gamma| !(0.00001..=1000.0).contains(&gamma))
        {
            return Err(Error::invalid("option 'gamma' must be in 0.00001..=1000"));
        }
        if let Some(values) = options.chromaticities
            && values.iter().any(|value| !(0.0..=1.0).contains(value))
        {
            return Err(Error::invalid(
                "option 'chromaticities' values must be in 0..=1",
            ));
        }
        let srgb_intent = options.srgb_intent.map(PngIntent::to_png);
        if srgb_intent.is_some()
            && (options.gamma.is_some()
                || options.chromaticities.is_some()
                || options.icc_profile.is_some())
        {
            return Err(Error::invalid(
                "'srgb_intent' cannot be combined with 'gamma', 'chromaticities' or 'icc_profile'",
            ));
        }

        Ok(Self {
            color_type,
            bit_depth,
            pack_gray: options.pack_gray,
            compression,
            filter,
            palette: options.palette,
            transparency,
            dpi: options.dpi,
            gamma: options.gamma,
            chromaticities: options.chromaticities,
            srgb_intent,
            text: options.text,
            compress_text: options.compress_text,
            cicp: options.color.map(PngColor::cicp),
            icc_profile: options.icc_profile,
            exif: options.exif,
        })
    }

    /// Configured bit depth.
    #[must_use]
    pub const fn bit_depth(&self) -> u8 {
        self.bit_depth
    }

    /// Largest sample value accepted by the configured depth or palette.
    #[must_use]
    pub fn limit(&self) -> u32 {
        match &self.palette {
            Some(palette) => (palette.len() / 3 - 1) as u32,
            None => (1u32 << self.bit_depth) - 1,
        }
    }

    /// Validates dimensions and returns the expected sample count.
    pub fn expected_samples(&self, width: usize, height: usize) -> Result<usize> {
        if width == 0 || height == 0 {
            return Err(Error::invalid("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(Error::invalid(format!(
                "image dimensions must not exceed {MAX_DIMENSION}"
            )));
        }
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(self.color_type.samples()))
            // Two bytes a sample at most, so the byte size cannot overflow later.
            .filter(|&samples| samples <= isize::MAX as usize / 2)
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    /// Encodes a borrowed [`Pixels`] buffer into a PNG file.
    pub fn encode<'a>(
        &self,
        pixels: impl Into<Pixels<'a>>,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        let pixels = pixels.into();
        let expected_sample = if self.bit_depth <= 8 {
            SampleType::U8
        } else {
            SampleType::U16
        };
        if pixels.sample_type() != expected_sample {
            return Err(Error::invalid(format!(
                "expected {} samples for bit depth {}, got {}",
                expected_sample.label(),
                self.bit_depth,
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

    /// Encodes an 8-bit (or packed 1/2/4-bit) buffer.
    pub fn encode_u8(&self, pixels: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
        if self.bit_depth > 8 {
            return Err(Error::invalid(
                "bit_depth > 8 requires 16-bit unsigned samples",
            ));
        }
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U8.label())?;
        let limit = self.limit();
        // Every byte is valid at the full 8-bit range, so skip the scan.
        if limit < 255 {
            check_range(pixels, limit)?;
        }
        if self.pack_gray
            && self.color_type == ColorType::Grayscale
            && self.bit_depth == 8
            && self.transparency.is_none()
            && let Some(packed) = pack_gray_8bit(pixels, width, height)
        {
            return self
                .write_with(
                    Cow::Owned(packed.bytes),
                    width as u32,
                    height as u32,
                    packed.color_type,
                    packed.bit_depth,
                    packed.palette.as_deref(),
                )
                .map_err(|error| Error::Png(error.to_string()));
        }
        let bytes: Cow<'_, [u8]> = if self.bit_depth < 8 {
            Cow::Owned(self.pack(pixels, width))
        } else {
            Cow::Borrowed(pixels)
        };
        self.write(bytes, width as u32, height as u32)
            .map_err(|error| Error::Png(error.to_string()))
    }

    /// Encodes a 10, 12, or 16-bit buffer.
    pub fn encode_u16(&self, pixels: &[u16], width: usize, height: usize) -> Result<Vec<u8>> {
        if self.bit_depth <= 8 {
            return Err(Error::invalid(
                "bit_depth <= 8 requires 8-bit unsigned samples",
            ));
        }
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U16.label())?;
        check_range(pixels, self.limit())?;
        let bytes: Vec<u8> = pixels
            .iter()
            .flat_map(|&sample| {
                if self.bit_depth == 16 {
                    sample.to_be_bytes()
                } else {
                    widen(sample, self.bit_depth).to_be_bytes()
                }
            })
            .collect();
        self.write(Cow::Owned(bytes), width as u32, height as u32)
            .map_err(|error| Error::Png(error.to_string()))
    }

    fn pack(&self, pixels: &[u8], width: usize) -> Vec<u8> {
        let bits = usize::from(self.bit_depth);
        pixels
            .chunks_exact(width)
            .flat_map(|row| {
                row.chunks(8 / bits).map(move |group| {
                    group.iter().enumerate().fold(0, |byte, (index, &sample)| {
                        byte | sample << (8 - bits * (index + 1))
                    })
                })
            })
            .collect()
    }

    fn write_text<W: std::io::Write>(
        &self,
        writer: &mut Writer<W>,
    ) -> std::result::Result<(), EncodingError> {
        for (keyword, text) in &self.text {
            // tEXt and zTXt hold Latin-1 only; anything else needs iTXt.
            if text.chars().any(|c| u32::from(c) > 0xFF) {
                let mut chunk = ITXtChunk::new(keyword, text);
                if self.compress_text {
                    chunk.compress_text()?;
                }
                writer.write_text_chunk(&chunk)?;
            } else if self.compress_text {
                writer.write_text_chunk(&ZTXtChunk::new(keyword, text))?;
            } else {
                writer.write_text_chunk(&TEXtChunk::new(keyword, text))?;
            }
        }
        Ok(())
    }

    fn write(
        &self,
        bytes: Cow<'_, [u8]>,
        width: u32,
        height: u32,
    ) -> std::result::Result<Vec<u8>, EncodingError> {
        self.write_with(
            bytes,
            width,
            height,
            self.color_type,
            self.bit_depth,
            self.palette.as_deref(),
        )
    }

    fn write_with(
        &self,
        bytes: Cow<'_, [u8]>,
        width: u32,
        height: u32,
        color_type: ColorType,
        bit_depth: u8,
        palette: Option<&[u8]>,
    ) -> std::result::Result<Vec<u8>, EncodingError> {
        let mut info = Info::with_size(width, height);
        info.color_type = color_type;
        info.bit_depth = match bit_depth {
            1 => BitDepth::One,
            2 => BitDepth::Two,
            4 => BitDepth::Four,
            8 => BitDepth::Eight,
            _ => BitDepth::Sixteen,
        };
        info.icc_profile = self.icc_profile.as_deref().map(Cow::Borrowed);

        let mut output = Vec::new();
        let mut encoder = Encoder::with_info(&mut output, info)?;
        encoder.set_deflate_compression(self.compression);
        if let Some(filter) = self.filter {
            encoder.set_filter(filter);
        }
        if let Some(palette) = palette {
            encoder.set_palette(palette);
        }
        if let Some(alpha) = &self.transparency {
            encoder.set_trns(alpha.as_slice());
        }
        if let Some(dpi) = self.dpi {
            // PNG states pixels per metre.
            let per_metre = (f64::from(dpi) / 0.0254).round() as u32;
            encoder.set_pixel_dims(Some(PixelDimensions {
                xppu: per_metre,
                yppu: per_metre,
                unit: Unit::Meter,
            }));
        }
        if let Some(gamma) = self.gamma {
            encoder.set_source_gamma(ScaledFloat::new(gamma));
        }
        if let Some([wx, wy, rx, ry, gx, gy, bx, by]) = self.chromaticities {
            encoder.set_source_chromaticities(SourceChromaticities::new(
                (wx, wy),
                (rx, ry),
                (gx, gy),
                (bx, by),
            ));
        }
        if let Some(intent) = self.srgb_intent {
            encoder.set_source_srgb(intent);
        }
        let mut writer = encoder.write_header()?;
        // `png` writes none of these chunks itself, and all must precede IDAT.
        if matches!(bit_depth, 10 | 12) {
            let sbit = vec![bit_depth; color_type.samples()];
            writer.write_chunk(png::chunk::sBIT, &sbit)?;
        }
        if let Some(cicp) = self.cicp {
            writer.write_chunk(png::chunk::cICP, &cicp)?;
        }
        if let Some(exif) = &self.exif {
            writer.write_chunk(png::chunk::eXIf, exif)?;
        }
        self.write_text(&mut writer)?;
        writer.write_image_data(&bytes)?;
        writer.finish()?;
        if self.cicp.is_some() && palette.is_some() {
            move_cicp_first(&mut output);
        }
        Ok(output)
    }
}

struct PackedGray {
    color_type: ColorType,
    bit_depth: u8,
    palette: Option<Vec<u8>>,
    bytes: Vec<u8>,
}

/// Losslessly packs an 8-bit grayscale buffer with `<= 16` distinct shades into a 1/2/4-bit
/// native grayscale PNG (when all shades are exact uniform multiples) or a luminance-sorted
/// indexed `PLTE` PNG.
fn pack_gray_8bit(pixels: &[u8], width: usize, height: usize) -> Option<PackedGray> {
    let mut present = [false; 256];
    for &value in pixels {
        present[usize::from(value)] = true;
    }

    let mut shades = [0u8; 16];
    let mut unique = 0usize;
    for (value, &seen) in present.iter().enumerate() {
        if seen {
            if unique == 16 {
                return None;
            }
            shades[unique] = value as u8;
            unique += 1;
        }
    }
    let shades = &shades[..unique];
    let (bit_depth, step): (u8, u8) = match unique {
        0..=2 => (1, 255),
        3..=4 => (2, 85),
        5..=16 => (4, 17),
        _ => unreachable!(),
    };

    let mut map = [0u8; 256];
    if shades.iter().all(|&value| value.is_multiple_of(step)) {
        for &value in shades {
            map[usize::from(value)] = value / step;
        }
        let bytes = pack_mapped(pixels, width, height, bit_depth, &map);
        Some(PackedGray {
            color_type: ColorType::Grayscale,
            bit_depth,
            palette: None,
            bytes,
        })
    } else {
        let mut palette = Vec::with_capacity(unique * 3);
        for (index, &value) in shades.iter().enumerate() {
            map[usize::from(value)] = index as u8;
            palette.extend_from_slice(&[value, value, value]);
        }
        let bytes = pack_mapped(pixels, width, height, bit_depth, &map);
        Some(PackedGray {
            color_type: ColorType::Indexed,
            bit_depth,
            palette: Some(palette),
            bytes,
        })
    }
}

fn pack_mapped(
    pixels: &[u8],
    width: usize,
    height: usize,
    bit_depth: u8,
    map: &[u8; 256],
) -> Vec<u8> {
    let per_byte = 8 / usize::from(bit_depth);
    let mut out = Vec::with_capacity(width.div_ceil(per_byte) * height);
    match bit_depth {
        4 => {
            for row in pixels.chunks_exact(width) {
                let (pairs, rest) = row.as_chunks::<2>();
                for &[a, b] in pairs {
                    out.push((map[usize::from(a)] << 4) | map[usize::from(b)]);
                }
                if let &[a] = rest {
                    out.push(map[usize::from(a)] << 4);
                }
            }
        }
        2 => {
            for row in pixels.chunks_exact(width) {
                let (quads, rest) = row.as_chunks::<4>();
                for &[a, b, c, d] in quads {
                    out.push(
                        (map[usize::from(a)] << 6)
                            | (map[usize::from(b)] << 4)
                            | (map[usize::from(c)] << 2)
                            | map[usize::from(d)],
                    );
                }
                if !rest.is_empty() {
                    let mut byte = 0u8;
                    for (index, &sample) in rest.iter().enumerate() {
                        byte |= map[usize::from(sample)] << (6 - 2 * index);
                    }
                    out.push(byte);
                }
            }
        }
        1 => {
            for row in pixels.chunks_exact(width) {
                let (octs, rest) = row.as_chunks::<8>();
                for &[a, b, c, d, e, f, g, h] in octs {
                    out.push(
                        (map[usize::from(a)] << 7)
                            | (map[usize::from(b)] << 6)
                            | (map[usize::from(c)] << 5)
                            | (map[usize::from(d)] << 4)
                            | (map[usize::from(e)] << 3)
                            | (map[usize::from(f)] << 2)
                            | (map[usize::from(g)] << 1)
                            | map[usize::from(h)],
                    );
                }
                if !rest.is_empty() {
                    let mut byte = 0u8;
                    for (index, &sample) in rest.iter().enumerate() {
                        byte |= map[usize::from(sample)] << (7 - index);
                    }
                    out.push(byte);
                }
            }
        }
        _ => unreachable!("pack_mapped only handles 1, 2, or 4 bits"),
    }
    out
}

/// cICP must precede PLTE, which `png` writes inside the header, so the chunk
/// is moved to sit right after IHDR.
fn move_cicp_first(output: &mut [u8]) {
    const AFTER_IHDR: usize = 33;
    const CICP_BYTES: usize = 16;
    let mut at = AFTER_IHDR;
    while let Some(header) = output.get(at..at + 8) {
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        if &header[4..] == b"cICP" {
            output[AFTER_IHDR..at + CICP_BYTES].rotate_right(CICP_BYTES);
            return;
        }
        at += length + 12;
    }
}
