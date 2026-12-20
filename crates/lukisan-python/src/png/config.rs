//! Parsed options for one PNG encode.

use std::borrow::Cow;

use png::text_metadata::{ITXtChunk, TEXtChunk, ZTXtChunk};
use png::{
    BitDepth, ColorType, DeflateCompression, Encoder, EncodingError, Filter, Info, PixelDimensions,
    ScaledFloat, SourceChromaticities, SrgbRenderingIntent, Unit, Writer,
};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;

/// Largest dimension the PNG header can state.
const MAX_DIMENSION: usize = 0x7FFF_FFFF;

pub(crate) const PNG_KEYS: &[&str] = &[
    "format",
    "bit_depth",
    "compression",
    "ultra_fast",
    "filter",
    "palette",
    "transparency",
    "transparent_color",
    "dpi",
    "gamma",
    "chromaticities",
    "srgb_intent",
    "text",
    "compress_text",
    "color",
    "icc_profile",
    "exif",
];

const FORMAT_CHOICES: &[(&str, ColorType)] = &[
    ("gray", ColorType::Grayscale),
    ("graya", ColorType::GrayscaleAlpha),
    ("rgb", ColorType::Rgb),
    ("rgba", ColorType::Rgba),
    ("indexed", ColorType::Indexed),
];

const FILTER_CHOICES: &[(&str, Filter)] = &[
    ("none", Filter::NoFilter),
    ("sub", Filter::Sub),
    ("up", Filter::Up),
    ("avg", Filter::Avg),
    ("paeth", Filter::Paeth),
    ("adaptive", Filter::Adaptive),
    ("min_entropy", Filter::MinEntropy),
];

const INTENT_CHOICES: &[(&str, SrgbRenderingIntent)] = &[
    ("perceptual", SrgbRenderingIntent::Perceptual),
    ("relative", SrgbRenderingIntent::RelativeColorimetric),
    ("saturation", SrgbRenderingIntent::Saturation),
    ("absolute", SrgbRenderingIntent::AbsoluteColorimetric),
];

/// cICP chunks; a PNG holds RGB, so the matrix is always 0 and the range full.
const COLOR_CHOICES: &[(&str, [u8; 4])] = &[
    ("srgb", [1, 13, 0, 1]),
    ("bt709", [1, 1, 0, 1]),
    ("display_p3", [12, 13, 0, 1]),
    ("bt2020_pq", [9, 16, 0, 1]),
    ("bt2020_hlg", [9, 18, 0, 1]),
];

/// Sample storage for the input buffer.
pub(crate) enum Samples<'a> {
    Eight(&'a [u8]),
    Wide(&'a [u16]),
}

pub(crate) struct PngSettings {
    color_type: ColorType,
    pub(crate) bit_depth: u8,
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

/// Fills a 16-bit word with a 10 or 12-bit sample by repeating its high bits,
/// so white stays white and `>> shift` is lossless.
fn widen(sample: u16, bits: u8) -> u16 {
    let (sample, bits) = (u32::from(sample), u32::from(bits));
    ((sample << (16 - bits)) | (sample >> (2 * bits - 16))) as u16
}

/// Reads `transparent_color` (an int for gray, three for rgb) as the tRNS bytes.
fn color_key(
    options_dict: &Bound<'_, PyDict>,
    color_type: ColorType,
    bit_depth: u8,
) -> PyResult<Option<Vec<u8>>> {
    let Some(value) = options::get(options_dict, "transparent_color")? else {
        return Ok(None);
    };
    let samples = value
        .extract::<u16>()
        .map(|gray| vec![gray])
        .or_else(|_| value.extract::<Vec<u16>>())
        .map_err(|_| PyTypeError::new_err("option 'transparent_color' must be an int or 3 ints"))?;
    let channels = match color_type {
        ColorType::Grayscale => 1,
        ColorType::Rgb => 3,
        _ => return value_error("'transparent_color' needs format \"gray\" or \"rgb\""),
    };
    let limit = (1u32 << bit_depth) - 1;
    if samples.len() != channels || samples.iter().any(|&sample| u32::from(sample) > limit) {
        return value_error(format!(
            "option 'transparent_color' needs {channels} value(s) in 0..={limit}"
        ));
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

fn value_error<T>(message: impl Into<String>) -> PyResult<T> {
    Err(PyValueError::new_err(message.into()))
}

/// Reads the `text` option, a dict of keyword to value, in insertion order.
fn text_option(options_dict: &Bound<'_, PyDict>) -> PyResult<Vec<(String, String)>> {
    let Some(value) = options::get(options_dict, "text")? else {
        return Ok(Vec::new());
    };
    let error = || PyTypeError::new_err("option 'text' must be a dict of str to str");
    value
        .cast::<PyDict>()
        .map_err(|_| error())?
        .iter()
        .map(|(key, text)| {
            Ok((
                key.extract().map_err(|_| error())?,
                text.extract().map_err(|_| error())?,
            ))
        })
        .collect()
}

impl PngSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, PNG_KEYS, "png")?;
        let color_type = options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
            .unwrap_or(ColorType::Rgb);
        let bit_depth = options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8);
        let depths: &[u8] = match color_type {
            ColorType::Indexed => &[1, 2, 4, 8],
            ColorType::Grayscale => &[1, 2, 4, 8, 10, 12, 16],
            _ => &[8, 10, 12, 16],
        };
        if !depths.contains(&bit_depth) {
            return value_error(format!(
                "option 'bit_depth' must be one of {depths:?} for this format, got {bit_depth}"
            ));
        }

        let level = options::u8_opt(options_dict, "compression")?;
        if level.is_some_and(|level| level > 9) {
            return value_error("option 'compression' must be in 0..=9");
        }
        let ultra_fast = options::bool_opt(options_dict, "ultra_fast")?.unwrap_or(false);
        if ultra_fast && level.is_some() {
            return value_error("pass either 'ultra_fast' or 'compression', not both");
        }
        let filter = options::str_choice_opt(options_dict, "filter", FILTER_CHOICES)?;
        // ultra_fast pairs with the Up filter, and storing pairs with none.
        let (compression, filter) = match (ultra_fast, level.unwrap_or(6)) {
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

        let palette = options::bytes_opt(options_dict, "palette")?;
        let transparency = options::bytes_opt(options_dict, "transparency")?;
        if color_type == ColorType::Indexed {
            let Some(palette) = &palette else {
                return value_error("format \"indexed\" needs the 'palette' option");
            };
            let entries = palette.len() / 3;
            if !palette.len().is_multiple_of(3) || !(1..=1 << bit_depth).contains(&entries) {
                return value_error(format!(
                    "option 'palette' must hold 1..={} RGB triples at bit_depth {bit_depth}",
                    1u32 << bit_depth
                ));
            }
            if transparency
                .as_ref()
                .is_some_and(|alpha| alpha.is_empty() || alpha.len() > entries)
            {
                return value_error("option 'transparency' needs 1 byte per palette entry at most");
            }
        } else if palette.is_some() || transparency.is_some() {
            return value_error("'palette' and 'transparency' need format \"indexed\"");
        }
        // Both forms end up in the one tRNS chunk; only one format takes each.
        let transparency = transparency.or(color_key(options_dict, color_type, bit_depth)?);

        let dpi = options::f32_opt(options_dict, "dpi")?;
        if dpi.is_some_and(|dpi| !(0.0254..=1_000_000.0).contains(&dpi)) {
            return value_error("option 'dpi' must be in 0.0254..=1000000");
        }
        let gamma = options::f32_opt(options_dict, "gamma")?;
        if gamma.is_some_and(|gamma| !(0.00001..=1000.0).contains(&gamma)) {
            return value_error("option 'gamma' must be in 0.00001..=1000");
        }
        let chromaticities = match options::f32_list_opt(options_dict, "chromaticities")? {
            None => None,
            Some(values) => {
                let values: [f32; 8] = values
                    .try_into()
                    .map_err(|_| PyValueError::new_err("option 'chromaticities' needs 8 values"))?;
                if values.iter().any(|value| !(0.0..=1.0).contains(value)) {
                    return value_error("option 'chromaticities' values must be in 0..=1");
                }
                Some(values)
            }
        };
        let srgb_intent = options::str_choice_opt(options_dict, "srgb_intent", INTENT_CHOICES)?;
        let icc_profile = options::bytes_opt(options_dict, "icc_profile")?;
        if srgb_intent.is_some()
            && (gamma.is_some() || chromaticities.is_some() || icc_profile.is_some())
        {
            return value_error(
                "'srgb_intent' cannot be combined with 'gamma', 'chromaticities' or 'icc_profile'",
            );
        }

        Ok(Self {
            color_type,
            bit_depth,
            compression,
            filter,
            palette,
            transparency,
            dpi,
            gamma,
            chromaticities,
            srgb_intent,
            text: text_option(options_dict)?,
            compress_text: options::bool_opt(options_dict, "compress_text")?.unwrap_or(false),
            cicp: options::str_choice_opt(options_dict, "color", COLOR_CHOICES)?,
            icc_profile,
            exif: options::bytes_opt(options_dict, "exif")?,
        })
    }

    /// Validates the geometry and returns the sample count of the buffer.
    pub(crate) fn check_size(&self, width: usize, height: usize) -> PyResult<usize> {
        if width == 0 || height == 0 {
            return Err(PyValueError::new_err("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(PyValueError::new_err(format!(
                "image dimensions must not exceed {MAX_DIMENSION}"
            )));
        }
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(self.color_type.samples()))
            // Two bytes a sample at most, so the byte size cannot overflow later.
            .filter(|&samples| samples <= isize::MAX as usize / 2)
            .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))
    }

    /// Largest sample value the buffer may hold: the depth, or the palette.
    pub(crate) fn limit(&self) -> u32 {
        match &self.palette {
            Some(palette) => (palette.len() / 3 - 1) as u32,
            None => (1u32 << self.bit_depth) - 1,
        }
    }

    /// Packs 1, 2 and 4-bit samples, most significant first, one row at a time.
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

    fn write_text<W: std::io::Write>(&self, writer: &mut Writer<W>) -> Result<(), EncodingError> {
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

    pub(crate) fn encode(
        &self,
        samples: Samples<'_>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, EncodingError> {
        let bytes: Cow<'_, [u8]> = match samples {
            Samples::Eight(pixels) if self.bit_depth < 8 => {
                Cow::Owned(self.pack(pixels, width as usize))
            }
            Samples::Eight(pixels) => Cow::Borrowed(pixels),
            Samples::Wide(pixels) => Cow::Owned(
                pixels
                    .iter()
                    .flat_map(|&sample| {
                        if self.bit_depth == 16 {
                            sample.to_be_bytes()
                        } else {
                            widen(sample, self.bit_depth).to_be_bytes()
                        }
                    })
                    .collect(),
            ),
        };

        let mut info = Info::with_size(width, height);
        info.color_type = self.color_type;
        info.bit_depth = match self.bit_depth {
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
        if let Some(palette) = &self.palette {
            encoder.set_palette(palette.as_slice());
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
        if matches!(self.bit_depth, 10 | 12) {
            let sbit = vec![self.bit_depth; self.color_type.samples()];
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
        if self.cicp.is_some() && self.palette.is_some() {
            move_cicp_first(&mut output);
        }
        Ok(output)
    }
}

/// cICP must precede PLTE, which `png` writes inside the header, so the chunk
/// is moved to sit right after IHDR.
fn move_cicp_first(output: &mut [u8]) {
    // Signature (8 bytes) and IHDR (25 bytes).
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
