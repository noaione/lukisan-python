//! Options and validated encoder for maroontree AVIF encoding.

use maroontree::{
    BitDepth, ChromaFormat, ChromaSamplePosition, Cicp, ContentLightLevel, EncodeConfig,
    EncodeError, MatrixCoefficients, Orientation, PlanarImage, Primaries, Speed, TransferFunction,
};

use crate::pixels::{Pixels, SampleType, check_sample_count};
use crate::yuv::{YuvChroma, YuvColor, YuvDescriptor, YuvSamples, check_plane_lengths};
use crate::{Error, Result};

/// Largest dimension maroontree accepts.
pub const MAX_DIMENSION: usize = 16_383;

/// Which AV1-family bitstream is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MaroontreeCodec {
    #[default]
    Av1,
    Av2,
}

/// Interleaved layouts maroontree accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MaroontreeFormat {
    Gray,
    GrayAlpha,
    #[default]
    Rgb,
    Rgba,
}

impl MaroontreeFormat {
    /// Samples per pixel of the interleaved buffer.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

/// Colour signalling preset; `None` omits the `colr` box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaroontreeColor {
    SrgbYcbcr,
    Srgb,
    Bt709,
    Bt2020Pq,
    Unspecified,
    None,
}

impl MaroontreeColor {
    fn to_cicp(self) -> Option<Cicp> {
        match self {
            Self::SrgbYcbcr => Some(Cicp::srgb_ycbcr()),
            Self::Srgb => Some(Cicp::srgb()),
            Self::Bt709 => Some(Cicp::bt709()),
            Self::Bt2020Pq => Some(Cicp::bt2020_pq()),
            Self::Unspecified => Some(Cicp::unspecified()),
            Self::None => None,
        }
    }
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

/// Options for one maroontree AVIF encode.
#[derive(Debug, Clone)]
pub struct MaroontreeOptions {
    pub codec: MaroontreeCodec,
    pub format: MaroontreeFormat,
    pub bit_depth: u8,
    pub quality: Option<u8>,
    pub alpha_quality: Option<u8>,
    pub chroma: Option<ChromaFormat>,
    pub speed: Option<Speed>,
    pub threads: Option<usize>,
    pub color: Option<MaroontreeColor>,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub orientation: Option<Orientation>,
    pub content_light_level: Option<(u16, u16)>,
    pub adaptive_quant: Option<bool>,
    pub variance_boost: Option<bool>,
    pub dark_aq: Option<bool>,
    pub cdef: Option<bool>,
    pub wiener: Option<bool>,
    pub quantization_matrices: Option<bool>,
    pub qmatrix_level: Option<u8>,
    pub screen_content: Option<bool>,
    pub intrabc: Option<bool>,
    pub updating_cdf: Option<bool>,
}

impl Default for MaroontreeOptions {
    fn default() -> Self {
        Self {
            codec: MaroontreeCodec::Av1,
            format: MaroontreeFormat::Rgb,
            bit_depth: 8,
            quality: None,
            alpha_quality: None,
            chroma: None,
            speed: None,
            threads: None,
            color: None,
            icc_profile: None,
            exif: None,
            orientation: None,
            content_light_level: None,
            adaptive_quant: None,
            variance_boost: None,
            dark_aq: None,
            cdef: None,
            wiener: None,
            quantization_matrices: None,
            qmatrix_level: None,
            screen_content: None,
            intrabc: None,
            updating_cdf: None,
        }
    }
}

impl MaroontreeOptions {
    /// Creates default options for the given pixel format.
    #[must_use]
    pub fn new(format: MaroontreeFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_codec(mut self, codec: MaroontreeCodec) -> Self {
        self.codec = codec;
        self
    }

    #[must_use]
    pub fn with_format(mut self, format: MaroontreeFormat) -> Self {
        self.format = format;
        self
    }

    #[must_use]
    pub fn with_bit_depth(mut self, bit_depth: u8) -> Self {
        self.bit_depth = bit_depth;
        self
    }

    #[must_use]
    pub fn with_quality(mut self, quality: u8) -> Self {
        self.quality = Some(quality);
        self
    }

    #[must_use]
    pub fn with_speed(mut self, speed: Speed) -> Self {
        self.speed = Some(speed);
        self
    }

    #[must_use]
    pub fn with_color(mut self, color: MaroontreeColor) -> Self {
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

/// Validated maroontree AVIF encoder.
pub struct MaroontreeEncoder {
    format: MaroontreeFormat,
    bit_depth: BitDepth,
    codec: MaroontreeCodec,
    config: EncodeConfig,
    /// AV1 `chroma_sample_position` of YUV input.
    chroma_position: u8,
}

impl MaroontreeEncoder {
    /// Validates `options` and constructs a reusable encoder.
    pub fn new(options: MaroontreeOptions) -> Result<Self> {
        if options.codec == MaroontreeCodec::Av2 {
            // The AV1 tools that have no AV2 counterpart are rejected instead of silently ignored.
            let av1_only: [(&str, bool); 10] = [
                ("alpha_quality", options.alpha_quality.is_some()),
                ("variance_boost", options.variance_boost.is_some()),
                ("dark_aq", options.dark_aq.is_some()),
                ("cdef", options.cdef.is_some()),
                ("wiener", options.wiener.is_some()),
                (
                    "quantization_matrices",
                    options.quantization_matrices.is_some(),
                ),
                ("qmatrix_level", options.qmatrix_level.is_some()),
                ("screen_content", options.screen_content.is_some()),
                ("intrabc", options.intrabc.is_some()),
                ("updating_cdf", options.updating_cdf.is_some()),
            ];
            for (name, present) in av1_only {
                if present {
                    return Err(Error::invalid(format!(
                        "option '{name}' only applies to codec \"av1\""
                    )));
                }
            }
        }

        let bit_depth = match options.bit_depth {
            8 => BitDepth::Eight,
            10 => BitDepth::Ten,
            12 => BitDepth::Twelve,
            other => {
                return Err(Error::invalid(format!(
                    "option 'bit_depth' must be 8, 10 or 12, got {other}"
                )));
            }
        };

        let mut config = EncodeConfig::new();
        if let Some(quality) = options.quality {
            if !(1..=100).contains(&quality) {
                return Err(Error::invalid(format!(
                    "option 'quality' must be in 1..=100, got {quality}"
                )));
            }
            config = config.with_quality(quality);
        }
        if let Some(quality) = options.alpha_quality {
            if !(1..=100).contains(&quality) {
                return Err(Error::invalid(format!(
                    "option 'alpha_quality' must be in 1..=100, got {quality}"
                )));
            }
            config = config.with_alpha_quality(quality);
        }
        if let Some(chroma) = options.chroma {
            config = config.with_chroma(chroma);
        }
        if let Some(speed) = options.speed {
            config = config.with_speed(speed);
        }
        if let Some(threads) = options.threads {
            config = config.with_threads(threads);
        }
        if let Some(color) = options.color {
            config = match color.to_cicp() {
                Some(cicp) => config.with_cicp(cicp),
                None => config.without_cicp(),
            };
        }
        if let Some(icc) = options.icc_profile {
            config = config.with_icc_profile(icc);
        }
        if let Some(exif) = options.exif {
            config = config.with_exif(exif);
        }
        if let Some(orientation) = options.orientation {
            config = config.with_orientation(orientation);
        }
        if let Some((max_cll, max_fall)) = options.content_light_level {
            config = config.with_content_light_level(ContentLightLevel::new(max_cll, max_fall));
        }
        if let Some(value) = options.adaptive_quant {
            config = config.with_adaptive_quant(value);
        }
        if let Some(value) = options.variance_boost {
            config = config.with_variance_boost(value);
        }
        if let Some(value) = options.dark_aq {
            config = config.with_dark_aq(value);
        }
        if let Some(value) = options.cdef {
            config = config.with_cdef(value);
        }
        if let Some(value) = options.wiener {
            config = config.with_wiener(value);
        }
        if let Some(value) = options.quantization_matrices {
            config = config.with_quantization_matrices(value);
        }
        if let Some(level) = options.qmatrix_level {
            if level > 15 {
                return Err(Error::invalid(format!(
                    "option 'qmatrix_level' must be in 0..=15, got {level}"
                )));
            }
            config = config.with_qmatrix_level(level);
        }
        if let Some(value) = options.screen_content {
            config = config.with_screen_content(value);
        }
        if let Some(value) = options.intrabc {
            config = config.with_intrabc(value);
        }
        if let Some(value) = options.updating_cdf {
            config = config.with_updating_cdf(value);
        }

        Ok(Self {
            format: options.format,
            bit_depth,
            codec: options.codec,
            config,
            chroma_position: 0,
        })
    }

    /// Configured pixel format.
    #[must_use]
    pub const fn format(&self) -> MaroontreeFormat {
        self.format
    }

    /// Configured bit depth.
    #[must_use]
    pub const fn bit_depth(&self) -> BitDepth {
        self.bit_depth
    }

    /// Whether the input buffer must hold 16-bit samples.
    #[must_use]
    pub fn is_wide(&self) -> bool {
        self.bit_depth != BitDepth::Eight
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
            .and_then(|pixels| pixels.checked_mul(self.format.channels()))
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    /// Takes the depth, sampling, and colour of YUV planes over the options.
    pub fn use_yuv_planes(&mut self, descriptor: &YuvDescriptor) -> Result<YuvColor> {
        let yuv = YuvColor::from_descriptor(descriptor)?;
        // maroontree leaves the range out of an identity stream, which means full.
        if yuv.matrix == 0 && !yuv.full_range {
            return Err(Error::invalid(
                "maroontree cannot code limited range RGB planes",
            ));
        }
        let unnamed = |what: &str, code: u8| {
            Error::invalid(format!("maroontree cannot tag colour {what} {code}"))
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
        self.format = if descriptor.alpha {
            MaroontreeFormat::Rgba
        } else {
            MaroontreeFormat::Rgb
        };
        self.bit_depth = match descriptor.bit_depth {
            8 => BitDepth::Eight,
            10 => BitDepth::Ten,
            _ => BitDepth::Twelve,
        };
        let chroma = match yuv.chroma {
            YuvChroma::S420 => ChromaFormat::Yuv420,
            YuvChroma::S422 => ChromaFormat::Yuv422,
            YuvChroma::S444 => ChromaFormat::Yuv444,
        };
        self.config = std::mem::take(&mut self.config)
            .with_chroma(chroma)
            .with_cicp(color);
        self.chroma_position = yuv.position;
        Ok(yuv)
    }

    /// Encodes a borrowed [`Pixels`] buffer.
    pub fn encode<'a>(
        &self,
        pixels: impl Into<Pixels<'a>>,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        let pixels = pixels.into();
        let expected_sample = if self.is_wide() {
            SampleType::U16
        } else {
            SampleType::U8
        };
        if pixels.sample_type() != expected_sample {
            return Err(Error::invalid(format!(
                "expected {} samples for this bit depth, got {}",
                expected_sample.label(),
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

    /// Encodes an 8-bit interleaved buffer.
    pub fn encode_u8(&self, pixels: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
        if self.is_wide() {
            return Err(Error::invalid(
                "bit_depth > 8 requires 16-bit unsigned samples",
            ));
        }
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U8.label())?;
        self.dispatch_u8(pixels, width, height)
            .map_err(|error| Error::Maroontree(error.to_string()))
    }

    /// Encodes a 10 or 12-bit interleaved buffer.
    pub fn encode_u16(&self, pixels: &[u16], width: usize, height: usize) -> Result<Vec<u8>> {
        if !self.is_wide() {
            return Err(Error::invalid(
                "bit_depth 8 requires 8-bit unsigned samples",
            ));
        }
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U16.label())?;
        let limit = (1u32 << self.bit_depth.bits()) - 1;
        // Samples above the depth would wrap inside the transform.
        if pixels.iter().any(|&sample| u32::from(sample) > limit) {
            return Err(Error::invalid(format!(
                "pixel values must be in 0..={limit} for a {}-bit encode",
                self.bit_depth.bits()
            )));
        }
        self.dispatch_u16(pixels, width, height)
            .map_err(|error| Error::Maroontree(error.to_string()))
    }

    /// Encodes ready Y, U, V (and optional alpha) planes matching `descriptor`.
    pub fn encode_planes(
        &self,
        descriptor: &YuvDescriptor,
        chroma: YuvChroma,
        samples: YuvSamples,
    ) -> Result<Vec<u8>> {
        let (width, height) = (descriptor.width, descriptor.height);
        self.expected_samples(width, height)?;
        let output = match samples {
            YuvSamples::U8(planes) => {
                if self.is_wide() {
                    return Err(Error::invalid(
                        "bit_depth > 8 requires 16-bit unsigned YUV planes",
                    ));
                }
                check_plane_lengths(&planes, descriptor, chroma)?;
                self.run_plane_encoders(
                    planes,
                    width,
                    height,
                    [
                        maroontree::encode_yuv8,
                        maroontree::encode_yuva8_with_alpha,
                        maroontree::av2_image::encode_yuv8,
                        maroontree::av2_image::encode_yuva8_with_alpha,
                    ],
                )
            }
            YuvSamples::U16(planes) => {
                if !self.is_wide() {
                    return Err(Error::invalid(
                        "bit_depth 8 requires 8-bit unsigned YUV planes",
                    ));
                }
                check_plane_lengths(&planes, descriptor, chroma)?;
                let limit = (1u32 << self.bit_depth.bits()) - 1;
                if planes.iter().flatten().any(|&v| u32::from(v) > limit) {
                    return Err(Error::invalid(format!(
                        "pixel values must be in 0..={limit} for a {}-bit encode",
                        self.bit_depth.bits()
                    )));
                }
                let encoders = if self.bit_depth == BitDepth::Ten {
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
                };
                self.run_plane_encoders(planes, width, height, encoders)
            }
        };
        output.map_err(|error| Error::Maroontree(error.to_string()))
    }

    fn dispatch_u8(
        &self,
        pixels: &[u8],
        width: usize,
        height: usize,
    ) -> std::result::Result<Vec<u8>, EncodeError> {
        let image = deinterleave(pixels, width, height, self.format, self.bit_depth);
        macro_rules! call {
            ($module:path) => {{
                use $module as m;
                match self.format {
                    MaroontreeFormat::Gray => m::encode_gray8(&image, &self.config),
                    MaroontreeFormat::GrayAlpha => m::encode_gray_alpha8(&image, &self.config),
                    MaroontreeFormat::Rgb => m::encode_rgb8(&image, &self.config),
                    MaroontreeFormat::Rgba => m::encode_rgba8_with_alpha(&image, &self.config),
                }
            }};
        }
        match self.codec {
            MaroontreeCodec::Av1 => call!(maroontree),
            MaroontreeCodec::Av2 => call!(maroontree::av2_image),
        }
    }

    fn dispatch_u16(
        &self,
        pixels: &[u16],
        width: usize,
        height: usize,
    ) -> std::result::Result<Vec<u8>, EncodeError> {
        let image = deinterleave(pixels, width, height, self.format, self.bit_depth);
        macro_rules! call {
            ($module:path) => {{
                use $module as m;
                match (self.format, self.bit_depth) {
                    (MaroontreeFormat::Gray, BitDepth::Ten) => {
                        m::encode_gray10(&image, &self.config)
                    }
                    (MaroontreeFormat::Gray, _) => m::encode_gray12(&image, &self.config),
                    (MaroontreeFormat::GrayAlpha, BitDepth::Ten) => {
                        m::encode_gray_alpha10(&image, &self.config)
                    }
                    (MaroontreeFormat::GrayAlpha, _) => {
                        m::encode_gray_alpha12(&image, &self.config)
                    }
                    (MaroontreeFormat::Rgb, BitDepth::Ten) => m::encode_rgb10(&image, &self.config),
                    (MaroontreeFormat::Rgb, _) => m::encode_rgb12(&image, &self.config),
                    (MaroontreeFormat::Rgba, BitDepth::Ten) => {
                        m::encode_rgba10_with_alpha(&image, &self.config)
                    }
                    (MaroontreeFormat::Rgba, _) => {
                        m::encode_rgba12_with_alpha(&image, &self.config)
                    }
                }
            }};
        }
        match self.codec {
            MaroontreeCodec::Av1 => call!(maroontree),
            MaroontreeCodec::Av2 => call!(maroontree::av2_image),
        }
    }

    fn run_plane_encoders<T: maroontree::Pixel>(
        &self,
        planes: [Vec<T>; 4],
        width: usize,
        height: usize,
        encoders: PlaneEncoders<T>,
    ) -> std::result::Result<Vec<u8>, EncodeError> {
        let image = PlanarImage {
            width,
            height,
            bit_depth: self.bit_depth,
            planes,
        };
        let alpha = self.format == MaroontreeFormat::Rgba;
        let [av1, av1_alpha, av2, av2_alpha] = encoders;
        let encode = match (self.codec, alpha) {
            (MaroontreeCodec::Av1, false) => av1,
            (MaroontreeCodec::Av1, true) => av1_alpha,
            (MaroontreeCodec::Av2, false) => av2,
            (MaroontreeCodec::Av2, true) => av2_alpha,
        };
        let mut file = encode(&image, &self.config)?;
        if self.codec == MaroontreeCodec::Av1 {
            state_chroma_position(&mut file, self.chroma_position);
        }
        Ok(file)
    }
}

type PlaneEncoders<T> =
    [fn(&PlanarImage<T>, &EncodeConfig) -> std::result::Result<Vec<u8>, EncodeError>; 4];

/// maroontree puts the position in the sequence header but always writes
/// "unknown" in `av1C`, which has to match it. The colour item's box comes first.
fn state_chroma_position(file: &mut [u8], position: u8) {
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
fn deinterleave<T: maroontree::Pixel>(
    pixels: &[T],
    width: usize,
    height: usize,
    format: MaroontreeFormat,
    bit_depth: BitDepth,
) -> PlanarImage<T> {
    let channels = format.channels();
    let count = width * height;
    let order: &[usize] = match format {
        MaroontreeFormat::Rgb | MaroontreeFormat::Rgba => &[1, 2, 0, 3],
        MaroontreeFormat::Gray | MaroontreeFormat::GrayAlpha => &[0, 1],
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
