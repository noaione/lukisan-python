//! Reads the quantizers libwebp chose back out of a lossy WebP file.
//!
//! Only the RIFF chunks and the VP8 frame header are parsed (RFC 6386 sections 9 and 19.2); nothing is decoded.
//! File inputs read just the first partition, so the frame data never enters memory.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::WebpError;

/// What a WebP file says about how it was quantized.
#[derive(Debug, Clone, PartialEq)]
pub struct WebpEstimate {
    /// VP8L files have no quantizer: their "quality" is only encoder effort.
    pub lossless: bool,
    /// The frame's base `y_ac_qi`, 0 (best) to 127; 0 for lossless files.
    pub base_q: u8,
    /// The quantizer index of each segment (libwebp writes up to four), absolute. One entry without segmentation.
    pub segment_q: Vec<u8>,
    /// The libwebp `quality` (0 to 100) these quantizers come from; `None` for lossless files.
    pub quality: Option<f32>,
}

fn invalid(message: &'static str) -> WebpError {
    WebpError::Invalid(message)
}

/// The boolean entropy decoder of RFC 6386 section 7.
struct Bool<'a> {
    data: &'a [u8],
    position: usize,
    value: u32,
    range: u32,
    bit_count: u32,
}

impl<'a> Bool<'a> {
    fn new(data: &'a [u8]) -> Result<Self, WebpError> {
        let [first, second, ..] = *data else {
            return Err(invalid("truncated VP8 header"));
        };
        Ok(Self {
            data,
            position: 2,
            value: u32::from(first) << 8 | u32::from(second),
            range: 255,
            bit_count: 0,
        })
    }

    fn bool(&mut self, probability: u32) -> Result<bool, WebpError> {
        let split = 1 + (((self.range - 1) * probability) >> 8);
        let big = split << 8;
        let bit = self.value >= big;
        if bit {
            self.range -= split;
            self.value -= big;
        } else {
            self.range = split;
        }
        while self.range < 128 {
            self.value <<= 1;
            self.range <<= 1;
            self.bit_count += 1;
            if self.bit_count == 8 {
                self.bit_count = 0;
                let byte = *self
                    .data
                    .get(self.position)
                    .ok_or_else(|| invalid("truncated VP8 header"))?;
                self.value |= u32::from(byte);
                self.position += 1;
            }
        }
        Ok(bit)
    }

    fn flag(&mut self) -> Result<bool, WebpError> {
        self.bool(128)
    }

    /// An unsigned literal of `bits` bits, most significant first.
    fn literal(&mut self, bits: u32) -> Result<u32, WebpError> {
        let mut value = 0;
        for _ in 0..bits {
            value = value << 1 | u32::from(self.flag()?);
        }
        Ok(value)
    }

    /// A flagged magnitude with a sign, as the segment and loop filter updates use it.
    fn optional_signed(&mut self, bits: u32) -> Result<Option<i32>, WebpError> {
        if !self.flag()? {
            return Ok(None);
        }
        let magnitude = self.literal(bits)? as i32;
        Ok(Some(if self.flag()? { -magnitude } else { magnitude }))
    }
}

/// Finds the VP8 or VP8L chunk of a RIFF WebP file.
fn image_chunk(data: &[u8]) -> Result<([u8; 4], &[u8]), WebpError> {
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return Err(invalid("not a WebP file"));
    }
    let mut at = 12;
    while at + 8 <= data.len() {
        let kind: [u8; 4] = data[at..at + 4].try_into().unwrap();
        let size = u32::from_le_bytes(data[at + 4..at + 8].try_into().unwrap()) as usize;
        let end = (at + 8)
            .checked_add(size)
            .filter(|&end| end <= data.len())
            .ok_or_else(|| invalid("truncated WebP chunk"))?;
        if &kind == b"VP8 " || &kind == b"VP8L" {
            return Ok((kind, &data[at + 8..end]));
        }
        at = end + (size & 1);
    }
    Err(invalid("no image data in the WebP file"))
}

/// Reads the quantizers from a WebP file's VP8 frame header.
pub fn estimate_webp(data: &[u8]) -> Result<WebpEstimate, WebpError> {
    let (kind, chunk) = image_chunk(data)?;
    if &kind == b"VP8L" {
        Ok(lossless_estimate())
    } else {
        estimate_vp8(chunk)
    }
}

/// Estimates a WebP file, reading the RIFF headers and the VP8 first partition only.
pub fn estimate_webp_file(path: &Path) -> Result<WebpEstimate, WebpError> {
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut reader = BufReader::new(file);
    let mut riff = [0u8; 12];
    read_fully(&mut reader, &mut riff, "not a WebP file")?;
    if &riff[..4] != b"RIFF" || &riff[8..] != b"WEBP" {
        return Err(invalid("not a WebP file"));
    }
    let mut at = 12u64;
    loop {
        if at + 8 > length {
            return Err(invalid("no image data in the WebP file"));
        }
        let mut chunk = [0u8; 8];
        read_fully(&mut reader, &mut chunk, "no image data in the WebP file")?;
        at += 8;
        let kind = &chunk[..4];
        let size = u64::from(u32::from_le_bytes(chunk[4..].try_into().unwrap()));
        at.checked_add(size)
            .filter(|&end| end <= length)
            .ok_or_else(|| invalid("truncated WebP chunk"))?;
        if kind == b"VP8L".as_slice() {
            return Ok(lossless_estimate());
        }
        if kind == b"VP8 ".as_slice() {
            let mut prefix = [0u8; 10];
            let head = size.min(10);
            read_fully(
                &mut reader,
                &mut prefix[..head as usize],
                "truncated WebP chunk",
            )?;
            if head < 10 {
                return estimate_vp8(&prefix[..head as usize]);
            }
            let partition_size =
                (u32::from(prefix[0]) | u32::from(prefix[1]) << 8 | u32::from(prefix[2]) << 16)
                    >> 5;
            // The estimator stops after the first partition; the rest of the frame is skipped by dropping the reader.
            let wanted = (10 + u64::from(partition_size)).min(size) as usize;
            let mut chunk = vec![0u8; wanted];
            chunk[..10].copy_from_slice(&prefix);
            read_fully(&mut reader, &mut chunk[10..], "truncated WebP chunk")?;
            return estimate_vp8(&chunk);
        }
        let padded = size + (size & 1);
        let next = at
            .checked_add(padded)
            .filter(|&next| next <= length)
            .ok_or_else(|| invalid("truncated WebP chunk"))?;
        reader.seek(SeekFrom::Current(padded as i64))?;
        at = next;
    }
}

fn lossless_estimate() -> WebpEstimate {
    WebpEstimate {
        lossless: true,
        base_q: 0,
        segment_q: vec![0],
        quality: None,
    }
}

/// Reads a whole `buffer`, mapping EOF to the format error the slice parser would report.
fn read_fully(
    reader: &mut impl Read,
    buffer: &mut [u8],
    message: &'static str,
) -> Result<(), WebpError> {
    reader.read_exact(buffer).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            invalid(message)
        } else {
            WebpError::Io {
                kind: error.kind(),
                message: error.to_string(),
            }
        }
    })
}

fn estimate_vp8(chunk: &[u8]) -> Result<WebpEstimate, WebpError> {
    // 3-byte frame tag, key frame start code, 7 bytes of size, then the first partition.
    if chunk.len() < 10 || chunk[0] & 1 != 0 || chunk[3..6] != [0x9D, 0x01, 0x2A] {
        return Err(invalid("not a VP8 key frame"));
    }
    let partition_size =
        (u32::from(chunk[0]) | u32::from(chunk[1]) << 8 | u32::from(chunk[2]) << 16) >> 5;
    let partition = chunk
        .get(10..10 + partition_size as usize)
        .ok_or_else(|| invalid("truncated VP8 header"))?;

    let mut bits = Bool::new(partition)?;
    bits.literal(2)?; // colour space, clamping type
    let mut segments = [None; 4];
    let mut probabilities = [255u32; 3];
    let mut absolute = true;
    if bits.flag()? {
        let update_map = bits.flag()?;
        if bits.flag()? {
            absolute = bits.flag()?;
            for slot in &mut segments {
                *slot = bits.optional_signed(7)?;
            }
            for _ in 0..4 {
                bits.optional_signed(6)?; // loop filter level per segment
            }
        }
        if update_map {
            for probability in &mut probabilities {
                if bits.flag()? {
                    *probability = bits.literal(8)?;
                }
            }
        }
    }
    bits.literal(1 + 6 + 3)?; // filter type, level, sharpness
    if bits.flag()? && bits.flag()? {
        for _ in 0..8 {
            bits.optional_signed(6)?; // reference frame and mode loop filter deltas
        }
    }
    bits.literal(2)?; // log2 of the DCT partition count
    let base_q = bits.literal(7)? as u8;

    let segment_q: Vec<u8> = if segments.iter().all(Option::is_none) {
        vec![base_q]
    } else {
        segments
            .iter()
            .map(|delta| {
                let value = delta.unwrap_or(0);
                let q = if absolute {
                    value
                } else {
                    i32::from(base_q) + value
                };
                q.clamp(0, 127) as u8
            })
            .collect()
    };

    // libwebp quantizes segment i as q = 127 * (1 - c_base^e_i) with e_i = 1 - amp * alpha_i, and picks the alphas so
    // their macroblock-weighted mean is 0. The mean of e_i is then 1, so the weighted mean of ln(c_i) is ln(c_base),
    // whatever sns_strength was. The weights come from the segment tree probabilities of the header.
    let weights = if segment_q.len() == 4 {
        let share = |p: u32| f64::from(p) / 255.0;
        let (left, a, b) = (
            share(probabilities[0]),
            share(probabilities[1]),
            share(probabilities[2]),
        );
        vec![
            left * a,
            left * (1.0 - a),
            (1.0 - left) * b,
            (1.0 - left) * (1.0 - b),
        ]
    } else {
        vec![1.0]
    };
    let ln_c: f64 = segment_q
        .iter()
        .zip(&weights)
        // q is floor(127 * (1 - c)), so c sits mid-interval; q = 127 also holds every c below 1/127
        .map(|(&q, weight)| weight * (1.0 - (f64::from(q) + 0.5) / 127.0).max(0.5 / 127.0).ln())
        .sum();
    // Undo QualityToCompression: c_base = linear^(1/3), linear = 2/3 * Q below 0.75 and 2Q - 1 above.
    let linear = (ln_c * 3.0).exp();
    let quality = if linear < 0.5 {
        linear * 1.5
    } else {
        (linear + 1.0) / 2.0
    };
    Ok(WebpEstimate {
        lossless: false,
        base_q,
        segment_q,
        quality: Some((quality * 100.0).clamp(0.0, 100.0) as f32),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Layout, Metadata, encode};

    fn picture(width: usize, height: usize) -> Vec<u8> {
        (0..width * height * 3)
            .map(|at| ((at * 7 + (at / 3) % width * 5 + at / 11) % 251) as u8)
            .collect()
    }

    fn webp(config: &Config) -> Vec<u8> {
        let source = picture(192, 128);
        encode(&source, 192, 128, Layout::Rgb, config, &Metadata::default()).expect("encode")
    }

    #[test]
    fn reads_the_quality_back_for_any_segment_strength() {
        for sns_strength in [0, 25, 50, 80, 100] {
            for quality in (0..=100).step_by(5) {
                let config = Config {
                    quality: Some(quality as f32),
                    sns_strength: Some(sns_strength),
                    ..Config::default()
                };
                let estimate = estimate_webp(&webp(&config)).expect("estimate");
                let found = estimate.quality.expect("lossy");
                assert!(
                    (found - quality as f32).abs() <= 3.0,
                    "sns {sns_strength} quality {quality} read as {found}"
                );
            }
        }
    }

    #[test]
    fn one_segment_gives_the_exact_quantizer() {
        let config = Config {
            quality: Some(50.0),
            segments: Some(1),
            ..Config::default()
        };
        let estimate = estimate_webp(&webp(&config)).expect("estimate");
        assert_eq!(estimate.segment_q, vec![estimate.base_q]);
        assert!((estimate.quality.unwrap() - 50.0).abs() <= 1.0);
    }

    #[test]
    fn lossless_files_have_no_quality() {
        let config = Config {
            lossless: Some(true),
            ..Config::default()
        };
        let estimate = estimate_webp(&webp(&config)).expect("estimate");
        assert!(estimate.lossless);
        assert_eq!(estimate.quality, None);
    }

    #[test]
    fn reads_the_extended_format() {
        let metadata = Metadata {
            exif: Some(vec![1, 2, 3]),
            ..Metadata::default()
        };
        let config = Config {
            quality: Some(80.0),
            ..Config::default()
        };
        let file = encode(
            &picture(192, 128),
            192,
            128,
            Layout::Rgb,
            &config,
            &metadata,
        )
        .unwrap();
        assert_eq!(&file[12..16], b"VP8X");
        assert!((estimate_webp(&file).unwrap().quality.unwrap() - 80.0).abs() <= 2.5);
    }

    #[test]
    fn rejects_what_is_not_a_lossy_webp() {
        assert!(estimate_webp(b"not a webp").is_err());
        assert!(estimate_webp(&[]).is_err());
        let file = webp(&Config::default());
        for cut in [12, 20, 30, file.len() - 5] {
            assert!(estimate_webp(&file[..cut]).is_err(), "{cut}");
        }
    }
}
