//! Reads the quantizer an AV1 encoder chose back out of an AVIF file.
//!
//! Only headers are parsed: the ISO BMFF boxes down to the primary item, then the sequence header and the first frame
//! header up to `base_q_idx` (AV1 spec 5.5, 5.9.2, 5.9.15 and 5.9.12). Nothing is decoded.
//! File inputs seek to the item extents and read OBUs until the frame header, so tile data stays on disk.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use crate::isobmff::Bits;
use crate::{AomError, Tune, quality_to_quantizer};

/// libaom's `quantizer_to_qindex` (av1_quantize.c): the quantizer 0..=63 and the AV1 `base_q_idx` it becomes.
const QUANTIZER_TO_QINDEX: [u8; 64] = [
    0, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84, 88, 92,
    96, 100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 140, 144, 148, 152, 156, 160, 164, 168,
    172, 176, 180, 184, 188, 192, 196, 200, 204, 208, 212, 216, 220, 224, 228, 232, 236, 240, 244,
    249, 255,
];

/// What the first frame of an AVIF says about its quantizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvifEstimate {
    /// The AV1 `base_q_idx`, 0..=255. Every AV1 encoder writes it, so it is exact whatever wrote the file.
    pub base_q_idx: u8,
    /// The libaom quantizer closest to `base_q_idx`; exact for libaom, a nearest guess for other encoders.
    pub quantizer: u8,
    /// Every libavif quality that maps to that quantizer, as (lowest, highest).
    pub quality: (u8, u8),
}

type Boxes<'a> = Vec<([u8; 4], &'a [u8])>;

fn stream_error(message: &str) -> AomError {
    AomError::Stream(message.into())
}

/// Splits ISO BMFF boxes into (type, payload), honouring the 64-bit and to-the-end sizes.
fn boxes(data: &[u8]) -> Result<Boxes<'_>, AomError> {
    let mut found = Vec::new();
    let mut at = 0usize;
    while at + 8 <= data.len() {
        let size = u32::from_be_bytes(data[at..at + 4].try_into().unwrap()) as usize;
        let kind: [u8; 4] = data[at + 4..at + 8].try_into().unwrap();
        let (header, size) = match size {
            0 => (8, data.len() - at),
            1 => {
                let large = data
                    .get(at + 8..at + 16)
                    .ok_or_else(|| stream_error("truncated box"))?;
                (
                    16,
                    usize::try_from(u64::from_be_bytes(large.try_into().unwrap()))
                        .map_err(|_| stream_error("box too large"))?,
                )
            }
            size => (8, size),
        };
        let end = at
            .checked_add(size)
            .filter(|&end| end <= data.len() && size >= header)
            .ok_or_else(|| stream_error("truncated box"))?;
        found.push((kind, &data[at + header..end]));
        at = end;
    }
    Ok(found)
}

fn find<'a>(list: &Boxes<'a>, kind: &[u8; 4]) -> Option<&'a [u8]> {
    list.iter()
        .find(|entry| &entry.0 == kind)
        .map(|entry| entry.1)
}

/// Big-endian integer of `size` bytes (0 gives 0) at the front of `data`, advancing it.
fn take(data: &mut &[u8], size: usize) -> Result<u64, AomError> {
    if size > 8 || data.len() < size {
        return Err(stream_error("truncated box"));
    }
    let (head, rest) = data.split_at(size);
    *data = rest;
    Ok(head
        .iter()
        .fold(0, |value, &byte| value << 8 | u64::from(byte)))
}

/// The bytes of the primary item, read through `pitm` and `iloc`.
fn primary_item(file: &[u8]) -> Result<Vec<u8>, AomError> {
    let top = boxes(file)?;
    let meta = find(&top, b"meta").ok_or_else(|| stream_error("not an AVIF: no meta box"))?;
    let mut item = Vec::new();
    for (start, length) in primary_item_extents(meta)? {
        let start = usize::try_from(start).map_err(|_| stream_error("bad extent"))?;
        let length = usize::try_from(length).map_err(|_| stream_error("bad extent"))?;
        let end = start
            .checked_add(length)
            .ok_or_else(|| stream_error("bad extent"))?;
        item.extend_from_slice(
            file.get(start..end)
                .ok_or_else(|| stream_error("extent outside the file"))?,
        );
    }
    Ok(item)
}

/// The absolute `(offset, length)` extents of the primary item, read through `pitm` and `iloc`.
fn primary_item_extents(meta: &[u8]) -> Result<Vec<(u64, u64)>, AomError> {
    let inner = boxes(
        meta.get(4..)
            .ok_or_else(|| stream_error("truncated meta box"))?,
    )?;

    let mut pitm = find(&inner, b"pitm").ok_or_else(|| stream_error("no primary item"))?;
    let version = take(&mut pitm, 4)? >> 24;
    let wanted = take(&mut pitm, if version == 0 { 2 } else { 4 })?;

    let mut iloc = find(&inner, b"iloc").ok_or_else(|| stream_error("no item locations"))?;
    let version = take(&mut iloc, 4)? >> 24;
    let sizes = take(&mut iloc, 2)?;
    let (offset_size, length_size) = ((sizes >> 12) as usize, (sizes >> 8 & 0xF) as usize);
    let (base_size, index_size) = ((sizes >> 4 & 0xF) as usize, (sizes & 0xF) as usize);
    let count = take(&mut iloc, if version < 2 { 2 } else { 4 })?;
    for _ in 0..count {
        let id = take(&mut iloc, if version < 2 { 2 } else { 4 })?;
        let method = if version == 0 {
            0
        } else {
            take(&mut iloc, 2)? & 0xF
        };
        take(&mut iloc, 2)?; // data reference index
        let base = take(&mut iloc, base_size)?;
        let extents = take(&mut iloc, 2)?;
        let mut spans = Vec::new();
        for _ in 0..extents {
            if version != 0 {
                take(&mut iloc, index_size)?;
            }
            let offset = take(&mut iloc, offset_size)?;
            let length = take(&mut iloc, length_size)?;
            if id != wanted {
                continue;
            }
            if method != 0 {
                return Err(stream_error("the primary item is not stored in mdat"));
            }
            let start = base
                .checked_add(offset)
                .ok_or_else(|| stream_error("bad extent"))?;
            spans.push((start, length));
        }
        if id == wanted {
            return Ok(spans);
        }
    }
    Err(stream_error("primary item has no location"))
}

/// The sequence header fields that decide how many bits precede `base_q_idx`.
#[derive(Default)]
struct Sequence {
    reduced: bool,
    decoder_model: bool,
    equal_picture_interval: bool,
    delay_length: usize,
    removal_length: usize,
    presentation_length: usize,
    operating_points: Vec<(u32, bool)>,
    width_bits: usize,
    height_bits: usize,
    max_width: u32,
    max_height: u32,
    frame_id_length: Option<usize>,
    use_128: bool,
    screen_content_select: bool,
    screen_content: u32,
    integer_mv_select: bool,
    order_hint_bits: usize,
    superres: bool,
}

fn flag(bits: &mut Bits) -> Result<bool, AomError> {
    Ok(bits.read(1)? == 1)
}

fn parse_sequence(payload: &[u8]) -> Result<Sequence, AomError> {
    let mut bits = Bits {
        data: payload,
        position: 0,
    };
    let mut seq = Sequence::default();
    bits.read(3)?; // profile
    bits.read(1)?; // still picture
    seq.reduced = flag(&mut bits)?;
    if seq.reduced {
        bits.read(5)?;
        seq.operating_points.push((0, false));
    } else {
        let timing = flag(&mut bits)?;
        if timing {
            bits.read(32)?;
            bits.read(32)?;
            seq.equal_picture_interval = flag(&mut bits)?;
            if seq.equal_picture_interval {
                // uvlc: leading zeros, then that many bits
                let mut zeros = 0;
                while bits.read(1)? == 0 {
                    zeros += 1;
                }
                if zeros < 32 {
                    bits.read(zeros)?;
                }
            }
            seq.decoder_model = flag(&mut bits)?;
            if seq.decoder_model {
                seq.delay_length = bits.read(5)? as usize + 1;
                bits.read(32)?;
                seq.removal_length = bits.read(5)? as usize + 1;
                seq.presentation_length = bits.read(5)? as usize + 1;
            }
        }
        let initial_delay = flag(&mut bits)?;
        for _ in 0..=bits.read(5)? {
            let idc = bits.read(12)?;
            if bits.read(5)? > 7 {
                bits.read(1)?;
            }
            let mut model = false;
            if seq.decoder_model {
                model = flag(&mut bits)?;
                if model {
                    bits.read(seq.delay_length)?;
                    bits.read(seq.delay_length)?;
                    bits.read(1)?;
                }
            }
            if initial_delay && flag(&mut bits)? {
                bits.read(4)?;
            }
            seq.operating_points.push((idc, model));
        }
    }
    seq.width_bits = bits.read(4)? as usize + 1;
    seq.height_bits = bits.read(4)? as usize + 1;
    seq.max_width = bits.read(seq.width_bits)? + 1;
    seq.max_height = bits.read(seq.height_bits)? + 1;
    if !seq.reduced && flag(&mut bits)? {
        let delta = bits.read(4)? as usize + 2;
        seq.frame_id_length = Some(delta + bits.read(3)? as usize + 1);
    }
    seq.use_128 = flag(&mut bits)?;
    bits.read(2)?; // filter intra, intra edge filter
    seq.screen_content_select = true;
    seq.integer_mv_select = true;
    if !seq.reduced {
        bits.read(4)?; // interintra, masked, warped, dual filter
        let order_hint = flag(&mut bits)?;
        if order_hint {
            bits.read(2)?; // jnt comp, ref frame mvs
        }
        seq.screen_content_select = flag(&mut bits)?;
        if !seq.screen_content_select {
            seq.screen_content = bits.read(1)?;
        }
        if (seq.screen_content_select || seq.screen_content > 0) && !flag(&mut bits)? {
            bits.read(1)?;
            seq.integer_mv_select = false;
        }
        if order_hint {
            seq.order_hint_bits = bits.read(3)? as usize + 1;
        }
    }
    seq.superres = flag(&mut bits)?;
    Ok(seq)
}

/// ceil(log2(target)) the way the spec's `tile_log2(blkSize, target)` computes it.
fn tile_log2(block: u32, target: u32) -> u32 {
    let mut k = 0;
    while block << k < target {
        k += 1;
    }
    k
}

/// Reads `base_q_idx` from the first intra frame header.
fn parse_base_q_idx(seq: &Sequence, payload: &[u8], extension: u8) -> Result<u8, AomError> {
    let mut bits = Bits {
        data: payload,
        position: 0,
    };
    let (mut key, mut show_frame, mut error_resilient) = (true, true, true);
    if !seq.reduced {
        if flag(&mut bits)? {
            return Err(stream_error(
                "a show_existing_frame header in a still image",
            ));
        }
        let frame_type = bits.read(2)?;
        // key (0) or intra-only (2); inter and switch frames are not still images
        if frame_type == 1 || frame_type == 3 {
            return Err(stream_error("an inter frame in a still image"));
        }
        key = frame_type == 0;
        show_frame = flag(&mut bits)?;
        if show_frame && seq.decoder_model && !seq.equal_picture_interval {
            bits.read(seq.presentation_length)?;
        }
        if !show_frame {
            bits.read(1)?; // showable_frame; derived for a shown frame
        }
        error_resilient = (key && show_frame) || flag(&mut bits)?;
    }
    let disable_cdf_update = flag(&mut bits)?;
    let allow_screen_content = if seq.screen_content_select {
        flag(&mut bits)?
    } else {
        seq.screen_content > 0
    };
    if allow_screen_content && seq.integer_mv_select {
        bits.read(1)?; // force_integer_mv
    }
    if let Some(length) = seq.frame_id_length {
        bits.read(length)?;
    }
    let size_override = !seq.reduced && flag(&mut bits)?;
    bits.read(seq.order_hint_bits)?;
    if seq.decoder_model && flag(&mut bits)? {
        let temporal = u32::from(extension >> 5 & 7);
        let spatial = u32::from(extension >> 3 & 3);
        for &(idc, model) in &seq.operating_points {
            let in_layers = idc >> temporal & 1 == 1 && idc >> (spatial + 8) & 1 == 1;
            if model && (idc == 0 || in_layers) {
                bits.read(seq.removal_length)?;
            }
        }
    }
    if !(key && show_frame) {
        let refresh = bits.read(8)?;
        if refresh != 0xFF && error_resilient && seq.order_hint_bits > 0 {
            for _ in 0..8 {
                bits.read(seq.order_hint_bits)?;
            }
        }
    }
    let (mut width, mut height) = (seq.max_width, seq.max_height);
    if size_override {
        width = bits.read(seq.width_bits)? + 1;
        height = bits.read(seq.height_bits)? + 1;
    }
    let mut denominator = 8;
    if seq.superres && flag(&mut bits)? {
        denominator = bits.read(3)? + 9;
    }
    let upscaled = width;
    width = (upscaled * 8 + denominator / 2) / denominator;
    if flag(&mut bits)? {
        bits.read(32)?; // render size
    }
    if allow_screen_content && upscaled == width {
        bits.read(1)?; // allow_intrabc
    }
    if !seq.reduced && !disable_cdf_update {
        bits.read(1)?; // disable_frame_end_update_cdf
    }

    // tile_info
    let (cols, rows) = (2 * ((width + 7) >> 3), 2 * ((height + 7) >> 3));
    let shift = if seq.use_128 { 5 } else { 4 };
    let superblock = |mi: u32| (mi + (1 << shift) - 1) >> shift;
    let (sb_cols, sb_rows) = (superblock(cols), superblock(rows));
    let size = shift + 2;
    let min_cols = tile_log2((4096 >> size).max(1), sb_cols);
    let max_cols = tile_log2(1, sb_cols.min(64));
    let max_rows = tile_log2(1, sb_rows.min(64));
    let min_tiles = min_cols.max(tile_log2((4096 * 2304) >> (2 * size), sb_rows * sb_cols));
    if !flag(&mut bits)? {
        return Err(stream_error("non-uniform tile spacing is not supported"));
    }
    let mut cols_log2 = min_cols;
    while cols_log2 < max_cols && flag(&mut bits)? {
        cols_log2 += 1;
    }
    let mut rows_log2 = min_tiles.saturating_sub(cols_log2);
    while rows_log2 < max_rows && flag(&mut bits)? {
        rows_log2 += 1;
    }
    if cols_log2 > 0 || rows_log2 > 0 {
        bits.read((cols_log2 + rows_log2) as usize)?;
        bits.read(2)?;
    }
    Ok(bits.read(8)? as u8)
}

/// Estimates how an AVIF file was quantized. `tune` picks libavif's quality curve (`Iq` has its own).
pub fn estimate_avif(data: &[u8], tune: Option<Tune>) -> Result<AvifEstimate, AomError> {
    let item = primary_item(data)?;
    estimate_item(&mut std::io::Cursor::new(item), tune)
}

/// Estimates how an AVIF file on disk was quantized, seeking to the primary item's extents.
pub fn estimate_avif_file(path: &Path, tune: Option<Tune>) -> Result<AvifEstimate, AomError> {
    let mut file = File::open(path)?;
    let meta = read_meta(&mut file)?;
    let spans = primary_item_extents(&meta)?;
    let mut reader = ExtentReader {
        file: &mut file,
        spans: spans.into_iter(),
        remaining: 0,
    };
    estimate_item(&mut reader, tune)
}

/// Reads the `meta` box payload without loading the rest of the file.
fn read_meta(file: &mut File) -> Result<Vec<u8>, AomError> {
    let length = file.metadata()?.len();
    let mut at = 0u64;
    while at < length {
        file.seek(SeekFrom::Start(at))?;
        let mut header = [0u8; 8];
        read_fully(file, &mut header, "truncated box")?;
        let size = u64::from(u32::from_be_bytes(header[..4].try_into().unwrap()));
        let kind = &header[4..];
        let (header_size, size) = match size {
            0 => (8u64, length - at),
            1 => {
                let mut large = [0u8; 8];
                read_fully(file, &mut large, "truncated box")?;
                (16u64, u64::from_be_bytes(large))
            }
            size => (8u64, size),
        };
        let end = at
            .checked_add(size)
            .filter(|&end| end <= length && size >= header_size)
            .ok_or_else(|| stream_error("truncated box"))?;
        if kind == b"meta".as_slice() {
            let payload =
                usize::try_from(size - header_size).map_err(|_| stream_error("box too large"))?;
            let mut meta = vec![0u8; payload];
            file.seek(SeekFrom::Start(at + header_size))?;
            read_fully(file, &mut meta, "truncated meta box")?;
            return Ok(meta);
        }
        at = end;
    }
    Err(stream_error("not an AVIF: no meta box"))
}

/// Walks the primary item's extents as one byte stream, seeking between them.
struct ExtentReader<'a> {
    file: &'a mut File,
    spans: std::vec::IntoIter<(u64, u64)>,
    remaining: u64,
}

impl Read for ExtentReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.remaining == 0 {
                let Some((start, length)) = self.spans.next() else {
                    return Ok(0);
                };
                self.file.seek(SeekFrom::Start(start))?;
                self.remaining = length;
                if self.remaining == 0 {
                    continue;
                }
            }
            let wanted = usize::try_from(self.remaining).unwrap_or(usize::MAX);
            let take = buffer.len().min(wanted);
            let read = self.file.read(&mut buffer[..take])?;
            if read == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "the AVIF item ends before its extent",
                ));
            }
            self.remaining -= read as u64;
            return Ok(read);
        }
    }
}

/// Reads a whole `buffer`, mapping EOF to the stream error the slice parser would report.
fn read_fully(
    reader: &mut impl Read,
    buffer: &mut [u8],
    message: &'static str,
) -> Result<(), AomError> {
    reader.read_exact(buffer).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            stream_error(message)
        } else {
            AomError::Io {
                kind: error.kind(),
                message: error.to_string(),
            }
        }
    })
}

/// Skips the payload of an OBU the estimator does not use.
fn skip(reader: &mut impl Read, mut size: usize) -> Result<(), AomError> {
    let mut buffer = [0u8; 4096];
    while size > 0 {
        let chunk = size.min(buffer.len());
        read_fully(reader, &mut buffer[..chunk], "truncated OBU payload")?;
        size -= chunk;
    }
    Ok(())
}

/// The frame header sits at the front of a frame OBU; never read the tile data behind it.
const FRAME_HEADER_CHUNK: usize = 4096;
/// A header OBU this large means the bitstream is not a still AVIF frame.
const MAX_HEADER_OBU: usize = 16 * 1024 * 1024;

/// Parses OBUs until the first frame header, which holds `base_q_idx`.
fn estimate_item(reader: &mut impl Read, tune: Option<Tune>) -> Result<AvifEstimate, AomError> {
    let mut sequence = None;
    loop {
        let mut header = [0u8; 1];
        match reader.read(&mut header) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(stream_error("truncated OBU"));
            }
            Err(error) => {
                return Err(AomError::Io {
                    kind: error.kind(),
                    message: error.to_string(),
                });
            }
        }
        let header = header[0];
        let kind = header >> 3 & 0xF;
        let extension = header >> 2 & 1 == 1;
        if header >> 1 & 1 == 0 {
            return Err(stream_error("an OBU without a size field"));
        }
        let extension_byte = if extension {
            let mut byte = [0u8; 1];
            read_fully(reader, &mut byte, "truncated OBU")?;
            byte[0]
        } else {
            0
        };
        let mut size = 0usize;
        let mut shift = 0usize;
        loop {
            let mut byte = [0u8; 1];
            read_fully(reader, &mut byte, "truncated OBU size")?;
            size |= usize::from(byte[0] & 0x7F) << shift;
            shift += 7;
            if byte[0] & 0x80 == 0 || shift > 28 {
                break;
            }
        }
        match kind {
            1 => {
                let end = size.min(MAX_HEADER_OBU);
                let mut payload = vec![0u8; end];
                read_fully(reader, &mut payload, "truncated OBU payload")?;
                sequence = Some(parse_sequence(&payload)?);
                skip(reader, size - end)?;
            }
            3 | 6 => {
                let sequence = sequence
                    .as_ref()
                    .ok_or_else(|| stream_error("a frame before its sequence header"))?;
                let mut payload = Vec::new();
                let mut chunk = FRAME_HEADER_CHUNK;
                loop {
                    let end = (payload.len() + chunk).min(size).min(MAX_HEADER_OBU);
                    let old = payload.len();
                    payload.resize(end, 0);
                    read_fully(reader, &mut payload[old..], "truncated OBU payload")?;
                    match parse_base_q_idx(sequence, &payload, extension_byte) {
                        Ok(base_q_idx) => return Ok(summarize(base_q_idx, tune)),
                        Err(AomError::Stream(message))
                            if message.contains("truncated") && end < size =>
                        {
                            if end >= MAX_HEADER_OBU {
                                return Err(stream_error("the frame header is too large"));
                            }
                            chunk = (chunk * 2).min(MAX_HEADER_OBU);
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
            _ => skip(reader, size)?,
        }
    }
    Err(stream_error("no frame header in the primary item"))
}

fn summarize(base_q_idx: u8, tune: Option<Tune>) -> AvifEstimate {
    let quantizer = (0..64u8)
        .min_by_key(|&q| QUANTIZER_TO_QINDEX[usize::from(q)].abs_diff(base_q_idx))
        .unwrap_or(63);
    let exact: Vec<u8> = (0..=100)
        .filter(|&q| quality_to_quantizer(q, tune) == quantizer)
        .collect();
    // The iq table skips quantizers; fall back to the nearest quality there.
    let quality = match (exact.first(), exact.last()) {
        (Some(&low), Some(&high)) => (low, high),
        _ => {
            let nearest = (0..=100u8)
                .min_by_key(|&q| quality_to_quantizer(q, tune).abs_diff(quantizer))
                .unwrap_or(0);
            (nearest, nearest)
        }
    };
    AvifEstimate {
        base_q_idx,
        quantizer,
        quality,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AvifParams, Color, SourceFormat, Subsampling, Tuning, encode_avif};

    fn params(width: usize, height: usize, quantizer: u8) -> AvifParams {
        AvifParams {
            width,
            height,
            bit_depth: 8,
            format: SourceFormat::Rgb,
            subsampling: Subsampling::S420,
            color: Color::srgb_ycbcr(),
            chroma_position: 0,
            quantizer,
            alpha_quantizer: quantizer,
            speed: 9,
            threads: 1,
            tuning: Tuning::default(),
            icc_profile: None,
            exif: None,
            orientation: 1,
            content_light_level: None,
        }
    }

    fn picture(width: usize, height: usize) -> Vec<u8> {
        (0..width * height * 3)
            .map(|at| ((at * 7 + at / 3 * 13) % 251) as u8)
            .collect()
    }

    #[test]
    fn every_quantizer_reads_back_exactly() {
        let source = picture(40, 24);
        for quantizer in 0..=63 {
            let file = encode_avif(&source, &params(40, 24, quantizer)).expect("encode");
            let estimate = estimate_avif(&file, None).expect("estimate");
            assert_eq!(estimate.quantizer, quantizer);
            assert_eq!(
                estimate.base_q_idx,
                QUANTIZER_TO_QINDEX[usize::from(quantizer)]
            );
        }
    }

    #[test]
    fn the_quality_range_holds_the_quality_that_was_asked_for() {
        let source = picture(40, 24);
        for tune in [None, Some(Tune::Iq)] {
            for quality in (0..=100).step_by(5) {
                let quantizer = quality_to_quantizer(quality, tune);
                let file = encode_avif(&source, &params(40, 24, quantizer)).expect("encode");
                let (low, high) = estimate_avif(&file, tune).expect("estimate").quality;
                assert!((low..=high).contains(&quality), "{tune:?} {quality}");
            }
        }
    }

    #[test]
    fn reads_alpha_wide_and_tiled_files() {
        let mut alpha = params(40, 24, 17);
        alpha.format = SourceFormat::Rgba;
        let file = encode_avif(&vec![90u8; 40 * 24 * 4], &alpha).expect("encode");
        assert_eq!(estimate_avif(&file, None).unwrap().quantizer, 17);

        let mut wide = params(40, 24, 33);
        wide.bit_depth = 10;
        let samples: Vec<u16> = (0..40 * 24 * 3).map(|at| (at * 5 % 1024) as u16).collect();
        let file = encode_avif(&samples, &wide).expect("encode");
        assert_eq!(estimate_avif(&file, None).unwrap().quantizer, 33);

        let mut tiled = params(1100, 300, 41);
        tiled.tuning.tile_columns_log2 = Some(1);
        tiled.tuning.tile_rows_log2 = Some(1);
        let file = encode_avif(&picture(1100, 300), &tiled).expect("encode");
        assert_eq!(estimate_avif(&file, None).unwrap().quantizer, 41);
    }

    #[test]
    fn rejects_what_is_not_an_avif() {
        assert!(estimate_avif(b"not an avif", None).is_err());
        assert!(estimate_avif(&[], None).is_err());
        let file = encode_avif(&picture(40, 24), &params(40, 24, 20)).expect("encode");
        for cut in [10, 40, file.len() - 30] {
            assert!(estimate_avif(&file[..cut], None).is_err(), "{cut}");
        }
    }
}
