//! Safe AVIF still-image encoding on top of libaom.
//!
//! libaom is built from third_party/libaom and reached through a small C
//! bridge (ffi/bridge.c). Colour conversion and the AVIF container are done in
//! Rust: libaom only ever sees ready YCbCr planes and returns one AV1 frame.

mod csc;
mod error;
mod estimate;
mod ffi;
mod isobmff;

pub use csc::{Matrix, Sample, SourceFormat};
pub use error::AomError;
pub use estimate::{AvifEstimate, estimate_avif, estimate_avif_file};

use csc::Layout;
use isobmff::{CodedImage, Colour, Container};

/// libaom's `MAX_NUM_THREADS`; it rejects a configuration that asks for more.
const MAX_THREADS: usize = 64;

/// Chroma sampling of the coded image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subsampling {
    S420,
    S422,
    S444,
}

/// libaom tuning mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tune {
    Psnr,
    Ssim,
    Butteraugli,
    Iq,
    Ssimulacra2,
}

impl Tune {
    fn raw(self) -> i32 {
        match self {
            Self::Psnr => 0,
            Self::Ssim => 1,
            Self::Butteraugli => 8,
            Self::Iq => 10,
            Self::Ssimulacra2 => 11,
        }
    }
}

/// CICP colour signalling and the matrix used for the conversion.
#[derive(Debug, Clone, Copy)]
pub struct Color {
    pub primaries: u8,
    pub transfer: u8,
    pub matrix_coefficients: u8,
    pub full_range: bool,
    pub matrix: Matrix,
}

impl Color {
    /// sRGB primaries and transfer with the BT.601 matrix, full range.
    pub const fn srgb_ycbcr() -> Self {
        Self {
            primaries: 1,
            transfer: 13,
            matrix_coefficients: 6,
            full_range: true,
            matrix: Matrix::Bt601,
        }
    }
    /// sRGB stored as G, B, R planes; needs 4:4:4.
    pub const fn srgb_identity() -> Self {
        Self {
            primaries: 1,
            transfer: 13,
            matrix_coefficients: 0,
            full_range: true,
            matrix: Matrix::Identity,
        }
    }
    pub const fn bt709() -> Self {
        Self {
            primaries: 1,
            transfer: 1,
            matrix_coefficients: 1,
            full_range: true,
            matrix: Matrix::Bt709,
        }
    }
    pub const fn bt2020_pq() -> Self {
        Self {
            primaries: 9,
            transfer: 16,
            matrix_coefficients: 9,
            full_range: true,
            matrix: Matrix::Bt2020,
        }
    }
}

/// Encoder knobs shared by the colour and alpha images. `None` keeps libaom's
/// own default.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tuning {
    pub tune: Option<Tune>,
    pub row_mt: Option<bool>,
    pub tile_columns_log2: Option<u8>,
    pub tile_rows_log2: Option<u8>,
    /// Let libaom choose the tiles from the thread count (it overrides the two fields above).
    pub auto_tiles: Option<bool>,
    pub sharpness: Option<u8>,
    pub deltaq_mode: Option<u8>,
    pub enable_qm: Option<bool>,
    pub qm_min: Option<u8>,
    pub qm_max: Option<u8>,
}

/// Everything one AVIF encode needs.
#[derive(Debug, Clone)]
pub struct AvifParams {
    pub width: usize,
    pub height: usize,
    pub bit_depth: u8,
    pub format: SourceFormat,
    pub subsampling: Subsampling,
    pub color: Color,
    /// AV1 chroma_sample_position of 4:2:0 planes: 0 unknown, 1 left, 2 top left.
    pub chroma_position: u8,
    /// libaom quantizer, 0 (best) to 63.
    pub quantizer: u8,
    pub alpha_quantizer: u8,
    /// libaom cpu-used, 0 (slowest) to 9.
    pub speed: u8,
    /// 0 uses every core. libaom takes at most 64, so more are capped.
    pub threads: usize,
    pub tuning: Tuning,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    /// EXIF orientation, 1 to 8.
    pub orientation: u8,
    pub content_light_level: Option<(u16, u16)>,
}

/// libavif's quality to quantizer table for `tune=iq` (codec_aom.c, 1.4.2): each segment was fitted to keep the bitrate
/// curve of iq in step with the other tunes, so quality 60 is quantizer 30 rather than 25.
#[rustfmt::skip]
const IQ_QUALITY_TO_QUANTIZER: [u8; 101] = [
    63, 63, 63, 62, 62, 62, 61, 61, 60, 60,
    59, 59, 58, 58, 57, 57, 56, 56, 55, 55,
    54, 54, 53, 53, 52, 52, 51, 51, 50, 50,
    49, 49, 48, 48, 47, 46, 46, 45, 45, 44,
    43, 43, 42, 42, 41, 40, 40, 39, 39, 38,
    37, 37, 36, 36, 35, 34, 33, 33, 32, 31,
    30, 30, 29, 28, 27, 27, 26, 25, 24, 24,
    23, 22, 21, 21, 20, 19, 18, 18, 17, 16,
    15, 15, 14, 13, 12, 12, 11, 10,  9,  9,
     8,  7,  6,  6,  5,  4,  3,  3,  2,  1,
     0,
];

/// Maps a 0..=100 quality to libaom's 63..=0 quantizer the way libavif does: its own table for `tune=iq`, the linear
/// `(100 - quality) * 63 / 100` for every other tune.
pub fn quality_to_quantizer(quality: u8, tune: Option<Tune>) -> u8 {
    let quality = quality.min(100);
    if tune == Some(Tune::Iq) {
        IQ_QUALITY_TO_QUANTIZER[usize::from(quality)]
    } else {
        ((u32::from(100 - quality) * 63 + 50) / 100) as u8
    }
}

/// The tile layout `avifenc` picks on its own, as (columns log2, rows log2).
///
/// libavif aims for tiles of at least 512x512, no more than 8 tiles whatever the thread count, and puts more tiles
/// along the longer side. Tiles speed up threading but cost compression, because prediction cannot cross their edges.
pub fn libavif_tiles(width: usize, height: usize) -> (u8, u8) {
    const MIN_TILE_AREA: u64 = 512 * 512;
    const MAX_TILES: u64 = 8;
    let area = width as u64 * height as u64;
    let tiles = area.div_ceil(MIN_TILE_AREA).clamp(1, MAX_TILES);
    let tiles_log2 = tiles.ilog2();
    let (long, short) = if width >= height {
        (width, height)
    } else {
        (height, width)
    };
    // The short side gets half of whatever the aspect ratio does not already cover.
    let ratio_log2 = (long / short.max(1)).max(1).ilog2();
    let short_log2 = tiles_log2.saturating_sub(ratio_log2) / 2;
    let long_log2 = tiles_log2 - short_log2;
    if width >= height {
        (long_log2 as u8, short_log2 as u8)
    } else {
        (short_log2 as u8, long_log2 as u8)
    }
}

/// libaom's version string.
pub fn version() -> String {
    ffi::version()
}

fn encode_plane_set<T: Sample>(
    params: &AvifParams,
    quantizer: u8,
    monochrome: bool,
    planes: [&[T]; 3],
    chroma_width: usize,
    threads: usize,
) -> Result<CodedImage, AomError> {
    let size = std::mem::size_of::<T>();
    let tuning = &params.tuning;
    let optional = |value: Option<u8>| value.map_or(-1, i32::from);
    let subsampling = match params.subsampling {
        Subsampling::S420 => 0,
        Subsampling::S422 => 1,
        Subsampling::S444 => 2,
    };
    // Only a 4:2:0 colour stream has a field for it.
    let chroma_position = if monochrome || params.subsampling != Subsampling::S420 {
        0
    } else {
        params.chroma_position
    };
    let config = ffi::RawConfig {
        width: params.width as u32,
        height: params.height as u32,
        bit_depth: u32::from(params.bit_depth),
        subsampling,
        monochrome: u32::from(monochrome),
        full_range: u32::from(params.color.full_range),
        color_primaries: u32::from(params.color.primaries),
        transfer: u32::from(params.color.transfer),
        matrix: u32::from(params.color.matrix_coefficients),
        quantizer: u32::from(quantizer),
        cpu_used: u32::from(params.speed),
        threads: threads as u32,
        tune: tuning.tune.map_or(-1, Tune::raw),
        row_mt: tuning.row_mt.map_or(-1, i32::from),
        tile_columns_log2: optional(tuning.tile_columns_log2),
        tile_rows_log2: optional(tuning.tile_rows_log2),
        auto_tiles: tuning.auto_tiles.map_or(-1, i32::from),
        sharpness: optional(tuning.sharpness),
        deltaq_mode: optional(tuning.deltaq_mode),
        enable_qm: tuning.enable_qm.map_or(-1, i32::from),
        qm_min: optional(tuning.qm_min),
        qm_max: optional(tuning.qm_max),
        chroma_position: u32::from(chroma_position),
    };
    // Monochrome ignores the chroma planes, so they point at luma.
    let (u, v, chroma_stride) = if monochrome {
        (planes[0], planes[0], params.width)
    } else {
        (planes[1], planes[2], chroma_width)
    };
    let image = ffi::RawImage {
        planes: [
            planes[0].as_ptr().cast(),
            u.as_ptr().cast(),
            v.as_ptr().cast(),
        ],
        strides: [
            params.width * size,
            chroma_stride * size,
            chroma_stride * size,
        ],
        wide: u32::from(T::WIDE),
    };
    // SAFETY: the planes outlive the call, their strides and sizes match the
    // geometry in `config`, and `wide` follows the sample type.
    let data = unsafe { ffi::encode(&config, &image) }
        .map_err(|(code, message)| AomError::Encoder { code, message })?;

    let (sequence_header, mut info) = isobmff::find_sequence_header(&data)?;
    info.bit_depth = params.bit_depth;
    info.monochrome = monochrome;
    info.chroma_position = chroma_position;
    (info.subsampling_x, info.subsampling_y) = match (monochrome, params.subsampling) {
        (true, _) | (_, Subsampling::S420) => (true, true),
        (_, Subsampling::S422) => (true, false),
        (_, Subsampling::S444) => (false, false),
    };
    Ok(CodedImage {
        data,
        sequence_header,
        info,
    })
}

fn check<T: Sample>(params: &AvifParams, planes: &[&[T]]) -> Result<(), AomError> {
    if params.width == 0 || params.height == 0 {
        return Err(AomError::invalid("width and height must be non-zero"));
    }
    if params.width > 65_536 || params.height > 65_536 {
        return Err(AomError::invalid("image dimensions must not exceed 65536"));
    }
    if !matches!(params.bit_depth, 8 | 10 | 12) || (params.bit_depth > 8) != T::WIDE {
        return Err(AomError::invalid(
            "bit_depth must be 8 for byte samples, or 10 or 12 for 16-bit samples",
        ));
    }
    if params.chroma_position > 2 {
        return Err(AomError::invalid("chroma_position must be 0..=2"));
    }
    if params.quantizer > 63 || params.alpha_quantizer > 63 || params.speed > 9 {
        return Err(AomError::invalid(
            "quantizer must be 0..=63 and speed 0..=9",
        ));
    }
    if params.color.matrix == Matrix::Identity
        && (params.subsampling != Subsampling::S444 || params.format.is_gray())
    {
        return Err(AomError::invalid(
            "the identity matrix needs 4:4:4 colour input",
        ));
    }
    let max = (1u32 << params.bit_depth) - 1;
    let mut samples = planes.iter().copied().flatten();
    if T::WIDE && samples.any(|sample| sample.to_i32() as u32 > max) {
        return Err(AomError::invalid(format!(
            "pixel values must be in 0..={max} for a {}-bit encode",
            params.bit_depth
        )));
    }
    Ok(())
}

/// Encodes an interleaved pixel buffer into an AVIF file.
pub fn encode_avif<T: Sample>(source: &[T], params: &AvifParams) -> Result<Vec<u8>, AomError> {
    check(params, &[source])?;
    let planes = csc::convert(
        source,
        &Layout {
            width: params.width,
            height: params.height,
            format: params.format,
            subsampling: params.subsampling,
            matrix: params.color.matrix,
            bit_depth: params.bit_depth,
        },
    )?;
    encode_planes(planes, params)
}

/// Encodes ready Y, U, V and alpha planes without converting them.
///
/// `params.subsampling` and `params.color` describe the planes as they are.
pub fn encode_avif_planes<T: Sample>(
    y: Vec<T>,
    u: Vec<T>,
    v: Vec<T>,
    alpha: Option<Vec<T>>,
    params: &AvifParams,
) -> Result<Vec<u8>, AomError> {
    let alpha_slice = alpha.as_deref().unwrap_or_default();
    check(params, &[&y, &u, &v, alpha_slice])?;
    let (chroma_width, chroma_height) =
        chroma_size(params.width, params.height, params.subsampling);
    let luma = params.width * params.height;
    let chroma = chroma_width * chroma_height;
    if y.len() != luma
        || u.len() != chroma
        || v.len() != chroma
        || alpha.as_ref().is_some_and(|plane| plane.len() != luma)
    {
        return Err(AomError::invalid("a plane has the wrong size"));
    }
    encode_planes(
        csc::Planes {
            y,
            u,
            v,
            alpha,
            chroma_width,
        },
        params,
    )
}

/// The size of each chroma plane; odd sides round up.
fn chroma_size(width: usize, height: usize, subsampling: Subsampling) -> (usize, usize) {
    match subsampling {
        Subsampling::S420 => (width.div_ceil(2), height.div_ceil(2)),
        Subsampling::S422 => (width.div_ceil(2), height),
        Subsampling::S444 => (width, height),
    }
}

fn encode_planes<T: Sample>(
    planes: csc::Planes<T>,
    params: &AvifParams,
) -> Result<Vec<u8>, AomError> {
    let threads = if params.threads == 0 {
        std::thread::available_parallelism().map_or(1, usize::from)
    } else {
        params.threads
    }
    .min(MAX_THREADS);
    let mono = params.format.is_gray();
    let color = encode_plane_set(
        params,
        params.quantizer,
        mono,
        [&planes.y, &planes.u, &planes.v],
        planes.chroma_width,
        threads,
    )?;
    let alpha = planes
        .alpha
        .as_deref()
        .map(|plane| {
            // Alpha is always a full-range monochrome image.
            let mut alpha_params = params.clone();
            alpha_params.color.full_range = true;
            alpha_params.color.matrix_coefficients = 2;
            // libavif tunes alpha for psnr to minimise ringing, whatever the colour image uses.
            alpha_params.tuning.tune = Some(Tune::Psnr);
            encode_plane_set(
                &alpha_params,
                params.alpha_quantizer,
                true,
                [plane, plane, plane],
                0,
                threads,
            )
        })
        .transpose()?;

    let container = Container {
        width: params.width as u32,
        height: params.height as u32,
        colour: match &params.icc_profile {
            Some(profile) => Colour::Icc(profile),
            None => Colour::Nclx {
                primaries: u16::from(params.color.primaries),
                transfer: u16::from(params.color.transfer),
                matrix: u16::from(params.color.matrix_coefficients),
                full_range: params.color.full_range,
            },
        },
        exif: params.exif.as_deref(),
        orientation: params.orientation,
        content_light_level: params.content_light_level,
    };
    Ok(isobmff::write(&container, &color, alpha.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(format: SourceFormat) -> AvifParams {
        AvifParams {
            width: 17,
            height: 9,
            bit_depth: 8,
            format,
            subsampling: Subsampling::S420,
            color: Color::srgb_ycbcr(),
            chroma_position: 0,
            quantizer: 20,
            alpha_quantizer: 20,
            speed: 9,
            threads: 1,
            tuning: Tuning::default(),
            icc_profile: None,
            exif: None,
            orientation: 1,
            content_light_level: None,
        }
    }

    #[test]
    fn libavif_tiles_follow_its_rule() {
        assert_eq!(libavif_tiles(300, 300), (0, 0));
        assert_eq!(libavif_tiles(512, 512), (0, 0));
        // 1500x1500 is 9 tiles of 512x512, capped at 8: 4 columns by 2 rows.
        assert_eq!(libavif_tiles(1500, 1500), (2, 1));
        // wide images take the extra tiles along the long side
        assert_eq!(libavif_tiles(4000, 1000), (3, 0));
        assert_eq!(libavif_tiles(1000, 4000), (0, 3));
        assert_eq!(libavif_tiles(6000, 4000), (2, 1));
    }

    #[test]
    fn quality_maps_to_the_libavif_quantizer() {
        assert_eq!(quality_to_quantizer(100, None), 0);
        assert_eq!(quality_to_quantizer(0, None), 63);
        assert_eq!(quality_to_quantizer(60, None), 25);
        assert_eq!(quality_to_quantizer(60, Some(Tune::Ssim)), 25);
        // libavif's iq table: quality 60 is quantizer 30, and iq never uses a lower quantizer than the linear map
        assert_eq!(quality_to_quantizer(60, Some(Tune::Iq)), 30);
        assert_eq!(quality_to_quantizer(100, Some(Tune::Iq)), 0);
        assert_eq!(quality_to_quantizer(0, Some(Tune::Iq)), 63);
        for quality in 0..=100 {
            assert!(
                quality_to_quantizer(quality, Some(Tune::Iq))
                    >= quality_to_quantizer(quality, None),
                "{quality}"
            );
        }
    }

    #[test]
    fn encodes_every_format_into_an_avif_file() {
        for format in [
            SourceFormat::Gray,
            SourceFormat::GrayAlpha,
            SourceFormat::Rgb,
            SourceFormat::Rgba,
        ] {
            let source = vec![90u8; 17 * 9 * format.channels()];
            let file = encode_avif(&source, &params(format)).expect("encode");
            assert_eq!(&file[4..12], b"ftypavif", "{format:?}");
        }
    }

    #[test]
    fn caps_threads_at_what_libaom_accepts() {
        let source = vec![90u8; 17 * 9 * 3];
        let encode = |threads| {
            let mut params = params(SourceFormat::Rgb);
            params.threads = threads;
            encode_avif(&source, &params).expect("encode")
        };
        assert_eq!(encode(65), encode(64));
        assert_eq!(encode(usize::MAX), encode(64));
    }

    #[test]
    fn rejects_a_wrong_buffer_length() {
        let result = encode_avif(&[0u8; 10], &params(SourceFormat::Rgb));
        assert!(matches!(result, Err(AomError::Invalid(_))));
    }

    #[test]
    fn rejects_a_bit_depth_that_does_not_match_the_samples() {
        let mut wide = params(SourceFormat::Rgb);
        wide.bit_depth = 10;
        let result = encode_avif(&vec![0u8; 17 * 9 * 3], &wide);
        assert!(matches!(result, Err(AomError::Invalid(_))));
    }

    #[test]
    fn identity_matrix_needs_444() {
        let mut identity = params(SourceFormat::Rgb);
        identity.color = Color::srgb_identity();
        let result = encode_avif(&vec![0u8; 17 * 9 * 3], &identity);
        assert!(matches!(result, Err(AomError::Invalid(_))));
    }
}
