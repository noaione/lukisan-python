//! Quality estimation from the quantization tables of a JPEG.
//!
//! Tables written by jpegli are inverted into the distance that produced them
//! and the result is checked by re-deriving every entry, so a hit is exact.
//! Tables that are an IJG-scaled mozjpeg preset report the IJG quality.
//! Anything else (cameras, Photoshop, wasserstein_quant) is reported as
//! unknown with an ImageMagick-style guess of the quality.

use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

use crate::error::JpegError;
use crate::ffi;
use crate::jpegli_tables::{
    BASE_XYB, BASE_YCBCR, DIST0, EXPONENT, GLOBAL_SCALE_420, GLOBAL_SCALE_XYB, GLOBAL_SCALE_YCBCR,
    RESCALE_420,
};
use crate::quant_tables::quant_presets;

/// What the quantization tables of a JPEG say about how it was encoded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualityEstimate {
    /// libjpeg-style quality. Exact for `"jpegli"` and preset tables; for
    /// `"unknown"` it is a guess from the table sum, None when there is no table.
    pub quality: Option<u8>,
    /// `"jpegli"` (YCbCr or XYB), a preset name such as `"annex_k"`, or `"unknown"`.
    pub table: &'static str,
    /// The jpegli butteraugli distance the tables were derived from.
    pub distance: Option<f32>,
    /// Whether the file is jpegli XYB: the tables match jpegli's XYB tables, or the XYB
    /// ICC profile is embedded. Such files need colour management to show right.
    pub xyb: bool,
}

// ITU-T T.81 zig-zag index -> natural (row-major) index.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

#[derive(Clone, Copy)]
struct Table {
    values: [u16; 64],
    max: u16,
}

#[derive(Clone, Copy)]
struct Component {
    h: u8,
    v: u8,
    table: usize,
}

struct Header {
    tables: [Option<Table>; 4],
    components: Vec<Component>,
    /// An embedded profile is jpegli's XYB one.
    xyb_icc: bool,
}

fn invalid(message: &str) -> JpegError {
    JpegError::InvalidInput(message.to_string())
}

fn is_sof(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF)
}

/// Reads the DQT and SOF segments in front of the first scan.
fn parse(data: &[u8]) -> Result<Header, JpegError> {
    if !data.starts_with(&[0xFF, 0xD8]) {
        return Err(invalid("not a JPEG: missing SOI marker"));
    }
    let mut header = Header {
        tables: [None; 4],
        components: Vec::new(),
        xyb_icc: false,
    };
    let mut pos = 2;
    while pos + 4 <= data.len() {
        if data[pos] != 0xFF {
            return Err(invalid("malformed JPEG: expected a marker"));
        }
        let marker = data[pos + 1];
        if marker == 0xFF {
            pos += 1; // fill byte
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            pos += 2;
            continue;
        }
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        let length = usize::from(u16::from_be_bytes([data[pos + 2], data[pos + 3]]));
        let segment = data
            .get(pos + 4..pos + 2 + length)
            .ok_or_else(|| invalid("malformed JPEG: truncated segment"))?;
        if marker == 0xDB {
            read_tables(segment, &mut header.tables)?;
        } else if is_sof(marker) {
            header.components = read_components(segment)?;
        } else if marker == 0xE2 && segment.starts_with(b"ICC_PROFILE\0") {
            header.xyb_icc |= names_xyb_profile(segment);
        }
        pos += 2 + length;
    }
    Ok(header)
}

/// jpegli's XYB profile describes itself as `XYB_Per`, in UTF-16BE like every `mluc` string.
/// The profile fits one APP2 chunk, so there is no need to reassemble chunks.
fn names_xyb_profile(segment: &[u8]) -> bool {
    const NAME: &[u8] = b"\0X\0Y\0B\0_\0P\0e\0r";
    segment.windows(NAME.len()).any(|window| window == NAME)
}

fn read_tables(mut segment: &[u8], tables: &mut [Option<Table>; 4]) -> Result<(), JpegError> {
    while let Some(&info) = segment.first() {
        let wide = info >> 4 != 0;
        let id = usize::from(info & 0x0F);
        let size = if wide { 128 } else { 64 };
        let entries = segment
            .get(1..=size)
            .ok_or_else(|| invalid("malformed JPEG: truncated quantization table"))?;
        if id >= 4 {
            return Err(invalid(
                "malformed JPEG: quantization table id out of range",
            ));
        }
        let mut values = [0u16; 64];
        for (index, &natural) in ZIGZAG.iter().enumerate() {
            values[natural] = if wide {
                u16::from_be_bytes([entries[2 * index], entries[2 * index + 1]])
            } else {
                u16::from(entries[index])
            };
        }
        tables[id] = Some(Table {
            values,
            max: if wide { 32767 } else { 255 },
        });
        segment = &segment[size + 1..];
    }
    Ok(())
}

fn read_components(segment: &[u8]) -> Result<Vec<Component>, JpegError> {
    let count = usize::from(
        *segment
            .get(5)
            .ok_or_else(|| invalid("malformed JPEG: short SOF"))?,
    );
    let entries = segment
        .get(6..6 + 3 * count)
        .ok_or_else(|| invalid("malformed JPEG: short SOF"))?;
    Ok(entries
        .as_chunks::<3>()
        .0
        .iter()
        .map(|entry| Component {
            h: entry[1] >> 4,
            v: entry[1] & 0x0F,
            table: usize::from(entry[2] & 0x03),
        })
        .collect())
}

/// Estimates the quality a JPEG was encoded at from its quantization tables.
///
/// Only headers are read, so progressive and arithmetic-coded files work too.
pub fn estimate_quality(data: &[u8]) -> Result<QualityEstimate, JpegError> {
    let header = parse(data)?;
    let mut estimate = estimate_from_tables(&header)?;
    estimate.xyb |= header.xyb_icc;
    Ok(estimate)
}

/// Estimates the quality of a JPEG file, reading only the marker segments in front of the first scan.
pub fn estimate_quality_file(path: &Path) -> Result<QualityEstimate, JpegError> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let header = read_header(&mut reader)?;
    estimate_quality(&header)
}

/// Reads bytes until EOF or until `buffer` is full, retrying interrupted reads.
fn read_up_to(reader: &mut impl BufRead, buffer: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(filled)
}

/// Reads one byte, or `None` at EOF.
fn read_byte(reader: &mut impl BufRead) -> io::Result<Option<u8>> {
    let mut byte = [0u8; 1];
    Ok((read_up_to(reader, &mut byte)? == 1).then_some(byte[0]))
}

/// Copies every marker segment in front of the first scan, stopping at SOS or EOI.
///
/// A truncated segment is copied up to the length field so `parse` reports it the
/// same way it would for an in-memory file, without reading the image data.
fn read_header(reader: &mut impl BufRead) -> io::Result<Vec<u8>> {
    let mut header = Vec::new();
    let mut soi = [0u8; 2];
    let read = read_up_to(reader, &mut soi)?;
    header.extend_from_slice(&soi[..read]);
    if read < 2 || soi != [0xFF, 0xD8] {
        return Ok(header);
    }
    while let Some(byte) = read_byte(reader)? {
        header.push(byte);
        if byte != 0xFF {
            break;
        }
        let marker = loop {
            let Some(next) = read_byte(reader)? else {
                return Ok(header);
            };
            header.push(next);
            if next != 0xFF {
                break next;
            }
        };
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        let mut length = [0u8; 2];
        let read = read_up_to(reader, &mut length)?;
        header.extend_from_slice(&length[..read]);
        if read < 2 {
            break;
        }
        let length = usize::from(u16::from_be_bytes(length));
        if length < 2 {
            break;
        }
        let start = header.len();
        header.resize(start + length - 2, 0);
        let read = read_up_to(reader, &mut header[start..])?;
        if read < length - 2 {
            header.truncate(start);
            break;
        }
    }
    Ok(header)
}

fn estimate_from_tables(header: &Header) -> Result<QualityEstimate, JpegError> {
    let first = header
        .components
        .first()
        .ok_or_else(|| invalid("JPEG has no frame header"))?;
    let luma =
        header.tables[first.table].ok_or_else(|| invalid("JPEG has no luma quantization table"))?;

    // Every encoder writes all-ones luma at quality 100; check before the
    // flat preset and the jpegli inversion both claim it.
    if luma.values.iter().all(|&value| value == 1) {
        return Ok(QualityEstimate {
            quality: Some(100),
            table: "unknown",
            distance: None,
            xyb: false,
        });
    }
    for preset in quant_presets() {
        if let Some(quality) = match_scaled(&luma, preset.luma) {
            return Ok(QualityEstimate {
                quality: Some(quality),
                table: preset.name,
                distance: None,
                xyb: false,
            });
        }
    }

    // jpegli reuses the Cr base matrix for the chroma table (Cb may be blended
    // towards it), so Cr is the component that identifies the tables.
    let chroma = header
        .components
        .get(2)
        .and_then(|component| header.tables[component.table]);
    let is_420 = matches!(header.components.as_slice(), [y, cb, cr, ..]
        if (y.h, y.v) == (2, 2) && (cb.h, cb.v) == (1, 1) && (cr.h, cr.v) == (1, 1));
    // Stock libjpegli never rescales 4:2:0, jpegli-redux does; try both.
    let attempts: &[(f32, bool)] = if is_420 {
        &[
            (GLOBAL_SCALE_YCBCR * GLOBAL_SCALE_420, true),
            (GLOBAL_SCALE_YCBCR, false),
        ]
    } else {
        &[(GLOBAL_SCALE_YCBCR, false)]
    };
    for &(global_scale, rescale) in attempts {
        let luma_spec = Spec::new(&luma, &BASE_YCBCR[..64], false);
        let mut candidates = Vec::new();
        // A matching Cr table makes a hit stronger; luma alone still decides.
        if let Some(table) = chroma {
            let cr = Spec::new(&table, &BASE_YCBCR[128..], rescale);
            candidates.push(vec![luma_spec.clone(), cr]);
        }
        candidates.push(vec![luma_spec]);
        for specs in candidates {
            if let Some(estimate) = jpegli_hit(&specs, global_scale, false) {
                return Ok(estimate);
            }
        }
    }

    // XYB output is three RGB-tagged components with their own X, Y and B tables;
    // X and Y together are specific enough.
    if let [_, second, _] = header.components.as_slice()
        && let Some(second) = header.tables[second.table]
    {
        let specs = [
            Spec::new(&luma, &BASE_XYB[..64], false),
            Spec::new(&second, &BASE_XYB[64..128], false),
        ];
        if let Some(estimate) = jpegli_hit(&specs, GLOBAL_SCALE_XYB, true) {
            return Ok(estimate);
        }
    }

    Ok(QualityEstimate {
        quality: Some(guess_quality(header, &luma)),
        table: "unknown",
        distance: None,
        xyb: false,
    })
}

fn jpegli_hit(specs: &[Spec], global_scale: f32, xyb: bool) -> Option<QualityEstimate> {
    invert(specs, global_scale).map(|distance| QualityEstimate {
        quality: Some(distance_to_quality(distance)),
        table: "jpegli",
        distance: Some(distance as f32),
        xyb,
    })
}

/// ImageMagick's quality guess: the highest IJG quality whose Annex K tables
/// sum to no more than the file's. It reads table slots 0 and 1 like
/// ImageMagick does, and is only a hint for files from other tools.
fn guess_quality(header: &Header, luma: &Table) -> u8 {
    let annex = quant_presets().next().expect("annex_k is the first preset");
    let first = header.tables[0].as_ref().unwrap_or(luma);
    let second = if header.tables[0].is_some() {
        header.tables[1].as_ref()
    } else {
        let luma_slot = header.components[0].table;
        header
            .components
            .get(1)
            .filter(|component| component.table != luma_slot)
            .and_then(|component| header.tables[component.table].as_ref())
    };
    let sum = |table: &Table| table.values.iter().map(|&v| u32::from(v)).sum::<u32>();
    let file_sum = sum(first) + second.map_or(0, sum);
    let scaled_sum = |base: &[u16; 64], scale: u32| {
        base.iter()
            .map(|&v| ((u32::from(v) * scale + 50) / 100).clamp(1, 255))
            .sum::<u32>()
    };
    (1u32..=100)
        .find(|&quality| {
            let scale = ijg_scale(quality);
            let reference = scaled_sum(annex.luma, scale)
                + if second.is_some() {
                    scaled_sum(annex.chroma, scale)
                } else {
                    0
                };
            file_sum >= reference
        })
        .unwrap_or(100) as u8
}

fn ijg_scale(quality: u32) -> u32 {
    if quality < 50 {
        5000 / quality
    } else {
        200 - 2 * quality
    }
}

/// jpegli's `DistanceToLinearQuality`: the percentage its standard tables are
/// scaled by for a distance. Not an integer, unlike libjpeg's quality scaling.
fn distance_to_linear_scale(distance: f32) -> f32 {
    if distance <= 0.1 {
        1.0
    } else if distance <= 4.6 {
        (200.0 / 9.0) * (distance - 0.1)
    } else if distance <= 6.4 {
        5000.0 / (100.0 - (distance - 0.1) / 0.09)
    } else if distance < 25.0 {
        530_000.0 / (3450.0 - 300.0 * ((848.0 * distance - 5330.0) / 120.0).sqrt())
    } else {
        5000.0
    }
}

/// Whether `exact` rounds to `value` once clamped to `1..=max`. The encoder is C++
/// and may fuse multiply-adds that Rust does not, so a value sitting on a rounding
/// edge gets a small tolerance instead of a flaky miss.
fn rounds_to(exact: f32, value: u32, max: u32) -> bool {
    const TOLERANCE: f32 = 1e-3;
    let value_f = value as f32;
    (value == 1 || exact >= value_f - 0.5 - TOLERANCE)
        && (value == max || exact <= value_f + 0.5 + TOLERANCE)
}

/// The highest quality at which `base` scaled either the libjpeg way or the
/// way jpegli scales standard tables (`std_quant`, `quant_table`) equals
/// `table`. Searching downwards matters for flat tables, where neighbours coincide.
fn match_scaled(table: &Table, base: &[u16; 64]) -> Option<u8> {
    let max = u32::from(table.max);
    let ijg = (1u32..=99).rev().find(|&quality| {
        let scale = ijg_scale(quality);
        table.values.iter().zip(base).all(|(&value, &base)| {
            u32::from(value) == ((u32::from(base) * scale + 50) / 100).clamp(1, max)
        })
    });
    ijg.or_else(|| {
        (1u32..=100).rev().find(|&quality| {
            let scale = 0.01 * distance_to_linear_scale(ffi::quality_to_distance(quality as u8));
            table
                .values
                .iter()
                .zip(base)
                .all(|(&value, &base)| rounds_to(f32::from(base) * scale, u32::from(value), max))
        })
    })
    .map(|quality| quality as u8)
}

/// One quantization table together with how jpegli would have built it.
#[derive(Clone)]
struct Spec {
    table: [u16; 64],
    max: u16,
    base: [f32; 64],
    rescale: [f32; 64],
}

impl Spec {
    /// `base` is the 64-entry matrix jpegli scales for this table.
    fn new(table: &Table, base: &[f32], rescale: bool) -> Self {
        let mut base_copy = [0.0; 64];
        base_copy.copy_from_slice(base);
        let base = base_copy;
        Spec {
            table: table.values,
            max: table.max,
            base,
            rescale: if rescale { RESCALE_420 } else { [1.0; 64] },
        }
    }
}

/// jpegli's `DistanceToScale`, in the same float/double mix as the encoder.
fn distance_to_scale(distance: f32, k: usize) -> f32 {
    if distance < DIST0 {
        return distance;
    }
    let exponent = EXPONENT[k];
    let multiplier = f64::from(DIST0).powf(1.0 - f64::from(exponent)) as f32;
    let scale = multiplier * distance.powf(exponent);
    if k == 0 {
        scale
    } else {
        scale.max(0.5 * distance)
    }
}

/// jpegli's `ScaleToDistance`.
fn scale_to_distance(scale: f64, k: usize) -> f64 {
    let dist0 = f64::from(DIST0);
    if scale < dist0 {
        return scale;
    }
    let exponent = 1.0 / f64::from(EXPONENT[k]);
    let distance = dist0.powf(1.0 - exponent) * scale.powf(exponent);
    if k == 0 {
        distance
    } else {
        distance.min(2.0 * scale)
    }
}

const DISTANCE_MAX: f64 = 10_000.0;

/// Finds the one distance that reproduces every table exactly, if any.
fn invert(specs: &[Spec], global_scale: f32) -> Option<f64> {
    let (mut low, mut high) = (0.0f64, DISTANCE_MAX);
    for spec in specs {
        for k in 0..64 {
            let multiplier =
                f64::from(global_scale) * f64::from(spec.rescale[k]) * f64::from(spec.base[k]);
            let value = f64::from(spec.table[k]);
            if spec.table[k] > 1 {
                low = low.max(scale_to_distance((value - 0.5) / multiplier, k));
            }
            if spec.table[k] < spec.max {
                high = high.min(scale_to_distance((value + 0.5) / multiplier, k));
            }
            if low > high + 1e-5 {
                return None;
            }
        }
    }
    // The middle of the interval is the value furthest from a rounding edge.
    let distance = if low == 0.0 {
        high
    } else if high >= DISTANCE_MAX - 1.0 {
        low
    } else {
        0.5 * (low + high)
    };
    let distance_f32 = distance as f32;
    let exact = specs.iter().all(|spec| {
        (0..64).all(|k| {
            let scale = global_scale * distance_to_scale(distance_f32, k) * spec.rescale[k];
            let expected = (scale * spec.base[k])
                .round()
                .clamp(1.0, f32::from(spec.max)) as u16;
            spec.table[k] == expected
        })
    });
    exact.then_some(distance)
}

/// Inverse of jpegli's quality-to-distance mapping.
fn distance_to_quality(distance: f64) -> u8 {
    if distance <= 0.055 {
        return 100;
    }
    // Midway between quality 30 (6.4) and 29 (6.5077).
    if distance <= 6.45 {
        return (100.0 - (distance - 0.1) / 0.09).round().clamp(30.0, 99.0) as u8;
    }
    // Solve 53/3000 q^2 - 23/20 q + 25 = distance for q in 1..=29.
    let (a, b, c) = (53.0 / 3000.0, -23.0 / 20.0, 25.0 - distance);
    let discriminant = (b * b - 4.0 * a * c).max(0.0);
    ((-b - discriminant.sqrt()) / (2.0 * a))
        .round()
        .clamp(1.0, 29.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi;

    /// A header-only JPEG: three RGB-tagged components, one 8-bit DQT each.
    fn xyb_header(tables: &[[u16; 64]; 3]) -> Vec<u8> {
        let mut data = vec![0xFF, 0xD8];
        for (id, table) in tables.iter().enumerate() {
            data.extend([0xFF, 0xDB, 0x00, 67, id as u8]);
            data.extend(ZIGZAG.iter().map(|&natural| table[natural] as u8));
        }
        data.extend([0xFF, 0xC0, 0x00, 17, 8, 0, 8, 0, 8, 3]);
        for (id, name) in b"RGB".iter().enumerate() {
            data.extend([*name, 0x11, id as u8]);
        }
        data.extend([0xFF, 0xD9]);
        data
    }

    fn xyb_tables(distance: f32) -> [[u16; 64]; 3] {
        let mut tables = [[0u16; 64]; 3];
        for (index, table) in tables.iter_mut().enumerate() {
            for (k, value) in table.iter_mut().enumerate() {
                let scale = GLOBAL_SCALE_XYB * distance_to_scale(distance, k);
                *value = (scale * BASE_XYB[index * 64 + k]).round().clamp(1.0, 255.0) as u16;
            }
        }
        tables
    }

    #[test]
    fn xyb_tables_are_inverted() {
        for quality in [20, 45, 75, 90, 97] {
            let distance = ffi::quality_to_distance(quality);
            let data = xyb_header(&xyb_tables(distance));
            let estimate = estimate_quality(&data).expect("estimate");
            assert_eq!(
                (estimate.quality, estimate.table),
                (Some(quality), "jpegli"),
                "quality {quality}"
            );
        }
    }
}
