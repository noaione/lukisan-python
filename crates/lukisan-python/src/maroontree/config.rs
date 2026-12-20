//! Parsed options for one maroontree encode.

use gambaran_dasar::python::YuvLayout;
use maroontree::{
    BitDepth, ChromaFormat, ChromaSamplePosition, Cicp, ContentLightLevel, EncodeConfig,
    EncodeError, MatrixCoefficients, Orientation, PlanarImage, Primaries, Speed, TransferFunction,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::gambaran::{Chroma, Yuv};
use crate::options;

/// Largest dimension maroontree accepts.
const MAX_DIMENSION: usize = 16_383;

pub(crate) const MAROONTREE_KEYS: &[&str] = &[
    "codec",
    "format",
    "bit_depth",
    "quality",
    "alpha_quality",
    "chroma",
    "speed",
    "threads",
    "color",
    "icc_profile",
    "exif",
    "orientation",
    "content_light_level",
    "adaptive_quant",
    "variance_boost",
    "dark_aq",
    "cdef",
    "wiener",
    "quantization_matrices",
    "qmatrix_level",
    "screen_content",
    "intrabc",
    "updating_cdf",
];

/// The AV1 tools that have no AV2 counterpart. AV2 always searches CDEF and
/// codes alpha losslessly, so these are rejected instead of silently ignored.
const AV1_ONLY_KEYS: &[&str] = &[
    "alpha_quality",
    "variance_boost",
    "dark_aq",
    "cdef",
    "wiener",
    "quantization_matrices",
    "qmatrix_level",
    "screen_content",
    "intrabc",
    "updating_cdf",
];

/// Which AV1-family bitstream is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Codec {
    Av1,
    Av2,
}

const CODEC_CHOICES: &[(&str, Codec)] = &[("av1", Codec::Av1), ("av2", Codec::Av2)];

/// Interleaved layouts the encoder takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

const FORMAT_CHOICES: &[(&str, Format)] = &[
    ("gray", Format::Gray),
    ("graya", Format::GrayAlpha),
    ("rgb", Format::Rgb),
    ("rgba", Format::Rgba),
];

impl Format {
    /// Samples per pixel of the interleaved buffer.
    pub(crate) fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

const CHROMA_CHOICES: &[(&str, ChromaFormat)] = &[
    ("420", ChromaFormat::Yuv420),
    ("422", ChromaFormat::Yuv422),
    ("444", ChromaFormat::Yuv444),
];

const SPEED_CHOICES: &[(&str, Speed)] = &[
    ("extra_slow", Speed::ExtraSlow),
    ("slow", Speed::Slow),
    ("medium", Speed::Medium),
    ("fast", Speed::Fast),
];

/// Colour signalling; None leaves the file without a colr box.
const COLOR_CHOICES: &[(&str, Option<Cicp>)] = &[
    ("srgb_ycbcr", Some(Cicp::srgb_ycbcr())),
    ("srgb", Some(Cicp::srgb())),
    ("bt709", Some(Cicp::bt709())),
    ("bt2020_pq", Some(Cicp::bt2020_pq())),
    ("unspecified", Some(Cicp::unspecified())),
    ("none", None),
];

const ORIENTATION_CHOICES: &[(&str, Orientation)] = &[
    ("normal", Orientation::Normal),
    ("flip_h", Orientation::FlipH),
    ("rotate_180", Orientation::Rotate180),
    ("flip_v", Orientation::FlipV),
    ("transpose", Orientation::Transpose),
    ("rotate_90", Orientation::Rotate90),
    ("transverse", Orientation::Transverse),
    ("rotate_270", Orientation::Rotate270),
];

/// Sample storage for the input buffer.
pub(crate) enum Samples<'a> {
    Eight(&'a [u8]),
    Wide(&'a [u16]),
}

/// The CICP codes maroontree has a name for.
const PRIMARIES: &[Primaries] = &[
    Primaries::Bt709,
    Primaries::Unspecified,
    Primaries::Bt470M,
    Primaries::Bt470Bg,
    Primaries::Bt601,
    Primaries::Smpte240,
    Primaries::GenericFilm,
    Primaries::Bt2020,
    Primaries::Xyz,
    Primaries::Smpte431,
    Primaries::Smpte432,
    Primaries::Ebu3213,
];

const TRANSFERS: &[TransferFunction] = &[
    TransferFunction::Bt709,
    TransferFunction::Unspecified,
    TransferFunction::Bt470M,
    TransferFunction::Bt470Bg,
    TransferFunction::Bt601,
    TransferFunction::Smpte240,
    TransferFunction::Linear,
    TransferFunction::Log100,
    TransferFunction::Log100sqrt10,
    TransferFunction::Iec61966,
    TransferFunction::Bt1361,
    TransferFunction::Srgb,
    TransferFunction::Bt202010bit,
    TransferFunction::Bt202012bit,
    TransferFunction::Smpte2084,
    TransferFunction::Smpte428,
    TransferFunction::Hlg,
];

pub(crate) struct MaroontreeSettings {
    pub(crate) format: Format,
    pub(crate) bit_depth: BitDepth,
    codec: Codec,
    config: EncodeConfig,
    /// AV1 chroma_sample_position of YUV input.
    chroma_position: u8,
}

impl MaroontreeSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, MAROONTREE_KEYS, "maroontree")?;
        let codec =
            options::str_choice_opt(options_dict, "codec", CODEC_CHOICES)?.unwrap_or(Codec::Av1);
        if codec == Codec::Av2 {
            for key in AV1_ONLY_KEYS {
                if options::get(options_dict, key)?.is_some() {
                    return Err(PyValueError::new_err(format!(
                        "option '{key}' only applies to codec \"av1\""
                    )));
                }
            }
        }
        let format =
            options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?.unwrap_or(Format::Rgb);
        let bit_depth = match options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8) {
            8 => BitDepth::Eight,
            10 => BitDepth::Ten,
            12 => BitDepth::Twelve,
            other => {
                return Err(PyValueError::new_err(format!(
                    "option 'bit_depth' must be 8, 10 or 12, got {other}"
                )));
            }
        };

        let mut config = EncodeConfig::new();
        if let Some(quality) = options::u8_opt(options_dict, "quality")? {
            if !(1..=100).contains(&quality) {
                return Err(PyValueError::new_err(format!(
                    "option 'quality' must be in 1..=100, got {quality}"
                )));
            }
            config = config.with_quality(quality);
        }
        if let Some(quality) = options::u8_opt(options_dict, "alpha_quality")? {
            if !(1..=100).contains(&quality) {
                return Err(PyValueError::new_err(format!(
                    "option 'alpha_quality' must be in 1..=100, got {quality}"
                )));
            }
            config = config.with_alpha_quality(quality);
        }
        if let Some(chroma) = options::str_choice_opt(options_dict, "chroma", CHROMA_CHOICES)? {
            config = config.with_chroma(chroma);
        }
        if let Some(speed) = options::str_choice_opt(options_dict, "speed", SPEED_CHOICES)? {
            config = config.with_speed(speed);
        }
        if let Some(threads) = options::usize_opt(options_dict, "threads")? {
            config = config.with_threads(threads);
        }
        if let Some(color) = options::str_choice_opt(options_dict, "color", COLOR_CHOICES)? {
            config = match color {
                Some(cicp) => config.with_cicp(cicp),
                None => config.without_cicp(),
            };
        }
        if let Some(icc) = options::bytes_opt(options_dict, "icc_profile")? {
            config = config.with_icc_profile(icc);
        }
        if let Some(exif) = options::bytes_opt(options_dict, "exif")? {
            config = config.with_exif(exif);
        }
        if let Some(orientation) =
            options::str_choice_opt(options_dict, "orientation", ORIENTATION_CHOICES)?
        {
            config = config.with_orientation(orientation);
        }
        if let Some((max_cll, max_fall)) =
            options::u16_pair_opt(options_dict, "content_light_level")?
        {
            config = config.with_content_light_level(ContentLightLevel::new(max_cll, max_fall));
        }
        if let Some(value) = options::bool_opt(options_dict, "adaptive_quant")? {
            config = config.with_adaptive_quant(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "variance_boost")? {
            config = config.with_variance_boost(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "dark_aq")? {
            config = config.with_dark_aq(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "cdef")? {
            config = config.with_cdef(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "wiener")? {
            config = config.with_wiener(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "quantization_matrices")? {
            config = config.with_quantization_matrices(value);
        }
        if let Some(level) = options::u8_opt(options_dict, "qmatrix_level")? {
            if level > 15 {
                return Err(PyValueError::new_err(format!(
                    "option 'qmatrix_level' must be in 0..=15, got {level}"
                )));
            }
            config = config.with_qmatrix_level(level);
        }
        if let Some(value) = options::bool_opt(options_dict, "screen_content")? {
            config = config.with_screen_content(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "intrabc")? {
            config = config.with_intrabc(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "updating_cdf")? {
            config = config.with_updating_cdf(value);
        }

        Ok(Self {
            format,
            bit_depth,
            codec,
            config,
            chroma_position: 0,
        })
    }

    /// Takes the depth, sampling and colour of YUV planes over the options,
    /// because the planes are coded as they are.
    pub(crate) fn use_planes(&mut self, layout: &YuvLayout, yuv: Yuv) -> PyResult<()> {
        // maroontree leaves the range out of an identity stream, which means full.
        if yuv.matrix == 0 && !yuv.full_range {
            return Err(PyValueError::new_err(
                "maroontree cannot code limited range RGB planes",
            ));
        }
        let unnamed = |what: &str, code: u8| {
            PyValueError::new_err(format!("maroontree cannot tag colour {what} {code}"))
        };
        let primaries = PRIMARIES.iter().find(|&&v| v as u8 == yuv.primaries);
        let transfer = TRANSFERS.iter().find(|&&v| v as u8 == yuv.transfer);
        let color = Cicp {
            primaries: *primaries.ok_or_else(|| unnamed("primaries", yuv.primaries))?,
            transfer: *transfer.ok_or_else(|| unnamed("transfer", yuv.transfer))?,
            matrix: MatrixCoefficients::from_u8(yuv.matrix),
            full_range: yuv.full_range,
            chroma_sample_position: match yuv.position {
                1 => ChromaSamplePosition::Vertical,
                2 => ChromaSamplePosition::Colocated,
                _ => ChromaSamplePosition::Unknown,
            },
        };
        self.format = if layout.alpha {
            Format::Rgba
        } else {
            Format::Rgb
        };
        self.bit_depth = match layout.bit_depth {
            8 => BitDepth::Eight,
            10 => BitDepth::Ten,
            _ => BitDepth::Twelve,
        };
        let chroma = match yuv.chroma {
            Chroma::S420 => ChromaFormat::Yuv420,
            Chroma::S422 => ChromaFormat::Yuv422,
            Chroma::S444 => ChromaFormat::Yuv444,
        };
        self.config = std::mem::take(&mut self.config)
            .with_chroma(chroma)
            .with_cicp(color);
        self.chroma_position = yuv.position;
        Ok(())
    }

    /// Encodes ready Y, U, V and alpha planes.
    pub(crate) fn encode_planes<T: maroontree::Pixel>(
        &self,
        planes: [Vec<T>; 4],
        width: usize,
        height: usize,
        encoders: PlaneEncoders<T>,
    ) -> Result<Vec<u8>, EncodeError> {
        let image = PlanarImage {
            width,
            height,
            bit_depth: self.bit_depth,
            planes,
        };
        let alpha = self.format == Format::Rgba;
        let [av1, av1_alpha, av2, av2_alpha] = encoders;
        let encode = match (self.codec, alpha) {
            (Codec::Av1, false) => av1,
            (Codec::Av1, true) => av1_alpha,
            (Codec::Av2, false) => av2,
            (Codec::Av2, true) => av2_alpha,
        };
        let mut file = encode(&image, &self.config)?;
        if self.codec == Codec::Av1 {
            state_chroma_position(&mut file, self.chroma_position);
        }
        Ok(file)
    }

    /// The plane entry points for 8-bit samples.
    pub(crate) fn encoders_u8() -> PlaneEncoders<u8> {
        [
            maroontree::encode_yuv8,
            maroontree::encode_yuva8_with_alpha,
            maroontree::av2_image::encode_yuv8,
            maroontree::av2_image::encode_yuva8_with_alpha,
        ]
    }

    /// The plane entry points for 10 or 12-bit samples.
    pub(crate) fn encoders_u16(&self) -> PlaneEncoders<u16> {
        if self.bit_depth == BitDepth::Ten {
            [
                maroontree::encode_yuv10,
                maroontree::encode_yuva10_with_alpha,
                maroontree::av2_image::encode_yuv10,
                maroontree::av2_image::encode_yuva10_with_alpha,
            ]
        } else {
            [
                maroontree::encode_yuv12,
                maroontree::encode_yuva12_with_alpha,
                maroontree::av2_image::encode_yuv12,
                maroontree::av2_image::encode_yuva12_with_alpha,
            ]
        }
    }

    /// Validates the geometry the encoder would otherwise reject late.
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
            .and_then(|pixels| pixels.checked_mul(self.format.channels()))
            .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))
    }

    /// Whether the buffer holds 16-bit samples.
    pub(crate) fn wide(&self) -> bool {
        self.bit_depth != BitDepth::Eight
    }

    /// Splits the interleaved buffer into planes and encodes it.
    pub(crate) fn encode(
        &self,
        samples: Samples<'_>,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>, EncodeError> {
        // The AV1 and AV2 modules export the same function names, so one table
        // serves both.
        macro_rules! dispatch {
            ($module:path) => {{
                use $module as m;
                let config = &self.config;
                match samples {
                    Samples::Eight(pixels) => {
                        let image = planes(pixels, width, height, self.format, self.bit_depth);
                        match self.format {
                            Format::Gray => m::encode_gray8(&image, config),
                            Format::GrayAlpha => m::encode_gray_alpha8(&image, config),
                            Format::Rgb => m::encode_rgb8(&image, config),
                            Format::Rgba => m::encode_rgba8_with_alpha(&image, config),
                        }
                    }
                    Samples::Wide(pixels) => {
                        let image = planes(pixels, width, height, self.format, self.bit_depth);
                        match (self.format, self.bit_depth) {
                            (Format::Gray, BitDepth::Ten) => m::encode_gray10(&image, config),
                            (Format::Gray, _) => m::encode_gray12(&image, config),
                            (Format::GrayAlpha, BitDepth::Ten) => {
                                m::encode_gray_alpha10(&image, config)
                            }
                            (Format::GrayAlpha, _) => m::encode_gray_alpha12(&image, config),
                            (Format::Rgb, BitDepth::Ten) => m::encode_rgb10(&image, config),
                            (Format::Rgb, _) => m::encode_rgb12(&image, config),
                            (Format::Rgba, BitDepth::Ten) => {
                                m::encode_rgba10_with_alpha(&image, config)
                            }
                            (Format::Rgba, _) => m::encode_rgba12_with_alpha(&image, config),
                        }
                    }
                }
            }};
        }
        match self.codec {
            Codec::Av1 => dispatch!(maroontree),
            Codec::Av2 => dispatch!(maroontree::av2_image),
        }
    }
}

/// AV1 and AV2, each without and with alpha.
pub(crate) type PlaneEncoders<T> =
    [fn(&PlanarImage<T>, &EncodeConfig) -> Result<Vec<u8>, EncodeError>; 4];

/// maroontree puts the position in the sequence header but always writes
/// "unknown" in `av1C`, which has to match it. The colour item's box comes first.
fn state_chroma_position(file: &mut [u8], position: u8) {
    // A 12 byte av1C box, up to its marker and version byte.
    const AV1C: &[u8] = b"\0\0\0\x0cav1C\x81";
    if let Some(at) = file.windows(AV1C.len()).position(|window| window == AV1C)
        && let Some(flags) = file.get_mut(at + AV1C.len() + 1)
    {
        *flags |= position;
    }
}

/// Deinterleaves into the plane layout maroontree expects: gray uses plane 0,
/// gray with alpha uses planes 0 and 1, rgb(a) uses G, B, R (and A) in planes
/// 0 to 3, the AV1 GBR order.
fn planes<T: maroontree::Pixel>(
    pixels: &[T],
    width: usize,
    height: usize,
    format: Format,
    bit_depth: BitDepth,
) -> PlanarImage<T> {
    let channels = format.channels();
    let count = width * height;
    let order: &[usize] = match format {
        Format::Rgb | Format::Rgba => &[1, 2, 0, 3],
        Format::Gray | Format::GrayAlpha => &[0, 1],
    };
    let mut planes: [Vec<T>; 4] = Default::default();
    for (plane, &source) in planes.iter_mut().zip(order).take(channels) {
        plane.extend(pixels.iter().skip(source).step_by(channels).copied());
        debug_assert_eq!(plane.len(), count);
    }
    PlanarImage {
        width,
        height,
        bit_depth,
        planes,
    }
}
