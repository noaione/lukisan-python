//! Minimal in-tree TIFF/BigTIFF container writer and strip compression.

use std::io::Write as _;
use std::mem::size_of_val;

use flate2::Compression as DeflateCompression;
use flate2::write::ZlibEncoder;
use weezl::BitOrder;
use weezl::encode::Encoder as LzwEncoder;

use super::config::{TiffCompression, TiffFormat, TiffLevel};
use super::sample::Sample;
use crate::{Error, Result};

/// Above this many input bytes the file could outgrow the 32-bit offsets of
/// classic TIFF: LZW expands noise by up to half, so 2.5 GiB can reach 3.75 GiB.
const BIG_TIFF_BYTES: u64 = 0xA000_0000;

const TAG_IMAGE_WIDTH: u16 = 256;
const TAG_IMAGE_LENGTH: u16 = 257;
const TAG_BITS_PER_SAMPLE: u16 = 258;
const TAG_COMPRESSION: u16 = 259;
const TAG_PHOTOMETRIC: u16 = 262;
const TAG_STRIP_OFFSETS: u16 = 273;
const TAG_SAMPLES_PER_PIXEL: u16 = 277;
const TAG_ROWS_PER_STRIP: u16 = 278;
const TAG_STRIP_BYTE_COUNTS: u16 = 279;
const TAG_X_RESOLUTION: u16 = 282;
const TAG_Y_RESOLUTION: u16 = 283;
const TAG_RESOLUTION_UNIT: u16 = 296;
const TAG_PREDICTOR: u16 = 317;
const TAG_EXTRA_SAMPLES: u16 = 338;
const TAG_SAMPLE_FORMAT: u16 = 339;
const TAG_XMP: u16 = 700;
const TAG_ICC_PROFILE: u16 = 34675;

const TYPE_BYTE: u16 = 1;
const TYPE_SHORT: u16 = 3;
const TYPE_LONG: u16 = 4;
const TYPE_RATIONAL: u16 = 5;
const TYPE_LONG8: u16 = 16;

/// ExtraSamples value for alpha that is not premultiplied.
const UNASSOCIATED_ALPHA: u16 = 2;

pub(super) struct ImageSpec<'a> {
    pub format: TiffFormat,
    pub compression: TiffCompression,
    pub level: Option<TiffLevel>,
    pub predictor: bool,
    pub rows_per_strip: Option<u32>,
    pub dpi: Option<f32>,
    pub icc_profile: Option<&'a [u8]>,
    pub xmp: Option<&'a [u8]>,
}

/// Encodes one image into a classic TIFF, or a BigTIFF when it is too large.
pub(super) fn encode<T: Sample>(
    spec: &ImageSpec<'_>,
    pixels: &[T],
    width: u32,
    height: u32,
) -> Result<Vec<u8>> {
    let input_bytes = size_of_val(pixels)
        + spec.icc_profile.map_or(0, |bytes| bytes.len())
        + spec.xmp.map_or(0, |bytes| bytes.len());
    encode_with(
        spec,
        pixels,
        width,
        height,
        input_bytes as u64 > BIG_TIFF_BYTES,
    )
}

fn encode_with<T: Sample>(
    spec: &ImageSpec<'_>,
    pixels: &[T],
    width: u32,
    height: u32,
    big: bool,
) -> Result<Vec<u8>> {
    let channels = spec.format.channels();
    let row_samples = width as usize * channels;
    let row_bytes = row_samples * T::BYTE_LEN;

    let rows_per_strip = match spec.rows_per_strip {
        Some(rows) => u64::from(rows),
        None => match spec.compression {
            // PackBits must not run across rows, so each row is its own strip.
            TiffCompression::Packbits => 1,
            _ => 1_000_000u64.div_ceil(row_bytes as u64),
        },
    };
    let strip_count = u64::from(height).div_ceil(rows_per_strip);

    let mut out = Vec::new();
    if big {
        out.extend_from_slice(b"II");
        out.extend_from_slice(&43u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
    } else {
        out.extend_from_slice(b"II");
        out.extend_from_slice(&42u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
    }

    let mut strip_offsets = Vec::with_capacity(strip_count as usize);
    let mut strip_counts = Vec::with_capacity(strip_count as usize);
    let total_rows = u64::from(height);
    for strip in 0..strip_count {
        let start_row = strip * rows_per_strip;
        let end_row = (start_row + rows_per_strip).min(total_rows);
        let sample_start = (start_row * row_samples as u64) as usize;
        let sample_end = (end_row * row_samples as u64) as usize;
        let strip_pixels = &pixels[sample_start..sample_end];

        let mut raw = Vec::with_capacity((sample_end - sample_start) * T::BYTE_LEN);
        for row in strip_pixels.chunks_exact(row_samples) {
            if spec.predictor {
                for &value in &row[..channels] {
                    value.write_le(&mut raw);
                }
                for index in channels..row.len() {
                    row[index]
                        .wrapping_sub(row[index - channels])
                        .write_le(&mut raw);
                }
            } else {
                for &value in row {
                    value.write_le(&mut raw);
                }
            }
        }

        let encoded = match spec.compression {
            TiffCompression::None => raw,
            TiffCompression::Packbits => packbits(&raw),
            TiffCompression::Lzw => lzw(&raw)?,
            TiffCompression::Deflate => deflate(&raw, spec.level.unwrap_or(TiffLevel::Balanced))?,
        };
        strip_offsets.push(out.len() as u64);
        strip_counts.push(encoded.len() as u64);
        out.extend_from_slice(&encoded);
    }

    let (resolution_n, resolution_d, resolution_unit) = match spec.dpi {
        Some(dpi) => ((f64::from(dpi) * 10_000.0).round() as u32, 10_000u32, 2u16),
        None => (1, 1, 1),
    };

    let mut entries = vec![
        long(TAG_IMAGE_WIDTH, &[width]),
        long(TAG_IMAGE_LENGTH, &[height]),
        short(TAG_BITS_PER_SAMPLE, &vec![T::BITS; channels]),
        short(TAG_COMPRESSION, &[compression_code(spec.compression)]),
        short(TAG_PHOTOMETRIC, &[photometric(spec.format)]),
        offsets_entry(TAG_STRIP_OFFSETS, &strip_offsets, big)?,
        short(TAG_SAMPLES_PER_PIXEL, &[channels as u16]),
        long(
            TAG_ROWS_PER_STRIP,
            &[u32::try_from(rows_per_strip)
                .map_err(|_| Error::Tiff("option 'rows_per_strip' exceeds 32 bits".into()))?],
        ),
        offsets_entry(TAG_STRIP_BYTE_COUNTS, &strip_counts, big)?,
        rational(TAG_X_RESOLUTION, resolution_n, resolution_d),
        rational(TAG_Y_RESOLUTION, resolution_n, resolution_d),
        short(TAG_RESOLUTION_UNIT, &[resolution_unit]),
        short(TAG_PREDICTOR, &[if spec.predictor { 2 } else { 1 }]),
    ];
    if matches!(spec.format, TiffFormat::GrayAlpha | TiffFormat::Rgba) {
        entries.push(short(TAG_EXTRA_SAMPLES, &[UNASSOCIATED_ALPHA]));
    }
    entries.push(short(TAG_SAMPLE_FORMAT, &vec![T::SAMPLE_FORMAT; channels]));
    if let Some(xmp) = spec.xmp {
        entries.push(byte_array(TAG_XMP, xmp));
    }
    if let Some(icc) = spec.icc_profile {
        entries.push(byte_array(TAG_ICC_PROFILE, icc));
    }
    entries.sort_by_key(|entry| entry.tag);

    write_directory(out, &entries, big)
}

fn compression_code(compression: TiffCompression) -> u16 {
    match compression {
        TiffCompression::None => 1,
        TiffCompression::Lzw => 5,
        TiffCompression::Deflate => 8,
        TiffCompression::Packbits => 32773,
    }
}

fn photometric(format: TiffFormat) -> u16 {
    match format {
        TiffFormat::Gray | TiffFormat::GrayAlpha => 1,
        TiffFormat::Rgb | TiffFormat::Rgba => 2,
        TiffFormat::Cmyk => 5,
    }
}

fn lzw(data: &[u8]) -> Result<Vec<u8>> {
    LzwEncoder::with_tiff_size_switch(BitOrder::Msb, 8)
        .encode(data)
        .map_err(|error| Error::Tiff(format!("lzw compression failed: {error}")))
}

fn deflate(data: &[u8], level: TiffLevel) -> Result<Vec<u8>> {
    let level = match level {
        TiffLevel::Fast => 1,
        TiffLevel::Balanced => 6,
        TiffLevel::Best => 9,
    };
    let mut encoder = ZlibEncoder::new(Vec::new(), DeflateCompression::new(level));
    encoder
        .write_all(data)
        .map_err(|error| Error::Tiff(format!("deflate compression failed: {error}")))?;
    encoder
        .finish()
        .map_err(|error| Error::Tiff(format!("deflate compression failed: {error}")))
}

fn packbits(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut index = 0;
    while index < data.len() {
        let mut run = 1;
        while index + run < data.len() && data[index + run] == data[index] && run < 128 {
            run += 1;
        }
        if run >= 3 {
            out.push((257 - run) as u8);
            out.push(data[index]);
            index += run;
        } else {
            let start = index;
            let mut count = 0;
            while index < data.len() && count < 128 {
                if index + 2 < data.len()
                    && data[index] == data[index + 1]
                    && data[index] == data[index + 2]
                {
                    break;
                }
                index += 1;
                count += 1;
            }
            out.push((count - 1) as u8);
            out.extend_from_slice(&data[start..start + count]);
        }
    }
    out
}

struct Entry {
    tag: u16,
    kind: u16,
    count: u64,
    data: Vec<u8>,
}

fn short(tag: u16, values: &[u16]) -> Entry {
    let mut data = Vec::with_capacity(values.len() * 2);
    for value in values {
        data.extend_from_slice(&value.to_le_bytes());
    }
    Entry {
        tag,
        kind: TYPE_SHORT,
        count: values.len() as u64,
        data,
    }
}

fn long(tag: u16, values: &[u32]) -> Entry {
    let mut data = Vec::with_capacity(values.len() * 4);
    for value in values {
        data.extend_from_slice(&value.to_le_bytes());
    }
    Entry {
        tag,
        kind: TYPE_LONG,
        count: values.len() as u64,
        data,
    }
}

fn long8(tag: u16, values: &[u64]) -> Entry {
    let mut data = Vec::with_capacity(values.len() * 8);
    for value in values {
        data.extend_from_slice(&value.to_le_bytes());
    }
    Entry {
        tag,
        kind: TYPE_LONG8,
        count: values.len() as u64,
        data,
    }
}

fn rational(tag: u16, numerator: u32, denominator: u32) -> Entry {
    let mut data = Vec::with_capacity(8);
    data.extend_from_slice(&numerator.to_le_bytes());
    data.extend_from_slice(&denominator.to_le_bytes());
    Entry {
        tag,
        kind: TYPE_RATIONAL,
        count: 1,
        data,
    }
}

fn byte_array(tag: u16, value: &[u8]) -> Entry {
    Entry {
        tag,
        kind: TYPE_BYTE,
        count: value.len() as u64,
        data: value.to_vec(),
    }
}

fn offsets_entry(tag: u16, values: &[u64], big: bool) -> Result<Entry> {
    if big {
        return Ok(long8(tag, values));
    }
    let mut converted = Vec::with_capacity(values.len());
    for &value in values {
        converted.push(u32::try_from(value).map_err(|_| {
            Error::Tiff("a strip offset or byte count exceeds the classic TIFF range".into())
        })?);
    }
    Ok(long(tag, &converted))
}

fn write_directory(mut out: Vec<u8>, entries: &[Entry], big: bool) -> Result<Vec<u8>> {
    if !out.len().is_multiple_of(2) {
        out.push(0);
    }
    let ifd_offset = out.len() as u64;
    let (count_size, entry_size, value_size, next_size, inline) = if big {
        (8usize, 20usize, 8usize, 8usize, 8usize)
    } else {
        (2usize, 12usize, 4usize, 4usize, 4usize)
    };
    let ifd_size = count_size + entries.len() * entry_size + next_size;
    let data_start = ifd_offset + ifd_size as u64;

    let mut ifd = Vec::with_capacity(ifd_size);
    if big {
        ifd.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    } else {
        let count = u16::try_from(entries.len())
            .map_err(|_| Error::Tiff("too many TIFF directory entries".into()))?;
        ifd.extend_from_slice(&count.to_le_bytes());
    }

    let mut extra = Vec::new();
    for entry in entries {
        ifd.extend_from_slice(&entry.tag.to_le_bytes());
        ifd.extend_from_slice(&entry.kind.to_le_bytes());
        if big {
            ifd.extend_from_slice(&entry.count.to_le_bytes());
        } else {
            let count = u32::try_from(entry.count)
                .map_err(|_| Error::Tiff("a TIFF directory value count exceeds 32 bits".into()))?;
            ifd.extend_from_slice(&count.to_le_bytes());
        }

        let mut value = [0u8; 8];
        if entry.data.len() <= inline {
            value[..entry.data.len()].copy_from_slice(&entry.data);
        } else {
            let offset = data_start + extra.len() as u64;
            if big {
                value.copy_from_slice(&offset.to_le_bytes());
            } else {
                let offset = u32::try_from(offset).map_err(|_| {
                    Error::Tiff("a TIFF directory data offset exceeds 32 bits".into())
                })?;
                value[..4].copy_from_slice(&offset.to_le_bytes());
            }
            extra.extend_from_slice(&entry.data);
        }
        ifd.extend_from_slice(&value[..value_size]);
    }
    ifd.extend_from_slice(&vec![0u8; next_size]);

    out.extend_from_slice(&ifd);
    out.extend_from_slice(&extra);

    if big {
        out[8..16].copy_from_slice(&ifd_offset.to_le_bytes());
    } else {
        let offset = u32::try_from(ifd_offset)
            .map_err(|_| Error::Tiff("the TIFF directory offset exceeds 32 bits".into()))?;
        out[4..8].copy_from_slice(&offset.to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::Read;

    use flate2::read::ZlibDecoder;

    use super::*;
    use crate::tiff::config::{TiffCompression, TiffFormat, TiffLevel};

    fn u16_at(data: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(data[at..at + 2].try_into().unwrap())
    }

    fn u64_at(data: &[u8], at: usize) -> u64 {
        u64::from_le_bytes(data[at..at + 8].try_into().unwrap())
    }

    #[test]
    fn bigtiff_strips_and_offsets() {
        let icc = [7u8; 12];
        let xmp = b"<x:xmpmeta/>";
        let spec = ImageSpec {
            format: TiffFormat::Rgb,
            compression: TiffCompression::Deflate,
            level: Some(TiffLevel::Fast),
            predictor: false,
            rows_per_strip: Some(1),
            dpi: Some(300.0),
            icc_profile: Some(&icc),
            xmp: Some(xmp),
        };
        let pixels: Vec<u8> = (0..12).map(|value| value * 17).collect();
        let data = encode_with(&spec, &pixels, 2, 2, true).unwrap();

        assert_eq!(&data[..4], b"II+\0");
        assert_eq!(u16_at(&data, 4), 8);
        assert_eq!(u16_at(&data, 6), 0);
        let ifd = u64_at(&data, 8) as usize;
        assert_eq!(ifd % 2, 0);
        let count = u64_at(&data, ifd) as usize;
        let mut tags = Vec::new();
        let mut fields: HashMap<u16, (u16, u64, u64)> = HashMap::new();
        for index in 0..count {
            let at = ifd + 8 + index * 20;
            let tag = u16_at(&data, at);
            tags.push(tag);
            fields.insert(
                tag,
                (
                    u16_at(&data, at + 2),
                    u64_at(&data, at + 4),
                    u64_at(&data, at + 12),
                ),
            );
        }
        assert!(tags.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(u64_at(&data, ifd + 8 + count * 20), 0);

        let (kind, number, value) = fields[&TAG_STRIP_OFFSETS];
        assert_eq!((kind, number), (TYPE_LONG8, 2));
        let offsets = [
            u64_at(&data, value as usize),
            u64_at(&data, value as usize + 8),
        ];
        let (kind, number, value) = fields[&TAG_STRIP_BYTE_COUNTS];
        assert_eq!((kind, number), (TYPE_LONG8, 2));
        let counts = [
            u64_at(&data, value as usize),
            u64_at(&data, value as usize + 8),
        ];

        for tag in [TAG_ICC_PROFILE, TAG_XMP] {
            let (kind, _, value) = fields[&tag];
            assert_eq!(kind, TYPE_BYTE);
            assert!(value as usize > ifd);
        }

        let mut decoded = Vec::new();
        for (offset, length) in offsets.into_iter().zip(counts) {
            let mut strip = Vec::new();
            ZlibDecoder::new(&data[offset as usize..(offset + length) as usize])
                .read_to_end(&mut strip)
                .unwrap();
            decoded.extend_from_slice(&strip);
        }
        assert_eq!(decoded, pixels);
    }
}
