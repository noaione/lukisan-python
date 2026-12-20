//! Options and validated encoder for libaom AVIF encoding.

use libaom_bridge::{
    AomError, AvifParams, Color, Matrix, SourceFormat, Subsampling, Tune, Tuning,
    quality_to_quantizer,
};

use crate::pixels::{Pixels, SampleType, check_sample_count};
use crate::yuv::{YuvChroma, YuvColor, YuvDescriptor, YuvSamples, check_plane_lengths};
use crate::{Error, Result};

/// libaom's own limit on frame sides.
pub const MAX_DIMENSION: usize = 65_536;
/// The quality that libavif uses when none is given.
pub const DEFAULT_QUALITY: u8 = 60;
/// libavif's default cpu-used for stills.
pub const DEFAULT_SPEED: u8 = 6;

/// How the frame is split into tiles when no explicit `tile_*_log2` is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibaomTiling {
    /// One tile: the best compression, and libaom's own default.
    #[default]
    None,
    /// libavif's rule, what avifenc does by default.
    Libavif,
    /// libaom's `AV1E_SET_AUTO_TILES`, which follows the thread count.
    Libaom,
}

/// Options for one libaom AVIF encode.
#[derive(Debug, Clone)]
pub struct LibaomOptions {
    pub format: SourceFormat,
    pub bit_depth: u8,
    pub quality: Option<u8>,
    pub alpha_quality: Option<u8>,
    pub chroma: Subsampling,
    pub speed: u8,
    pub threads: usize,
    pub tune: Tune,
    pub row_mt: Option<bool>,
    pub tile_columns_log2: Option<u8>,
    pub tile_rows_log2: Option<u8>,
    pub tiling: LibaomTiling,
    pub sharpness: Option<u8>,
    pub deltaq_mode: Option<u8>,
    pub enable_qm: Option<bool>,
    pub qm_min: Option<u8>,
    pub qm_max: Option<u8>,
    pub color: Color,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    /// EXIF orientation, 1..=8.
    pub orientation: u8,
    pub content_light_level: Option<(u16, u16)>,
}

impl Default for LibaomOptions {
    fn default() -> Self {
        Self {
            format: SourceFormat::Rgb,
            bit_depth: 8,
            quality: None,
            alpha_quality: None,
            chroma: Subsampling::S420,
            speed: DEFAULT_SPEED,
            threads: 0,
            // libavif defaults to iq as well, and libaom documents it for stills.
            tune: Tune::Iq,
            row_mt: None,
            tile_columns_log2: None,
            tile_rows_log2: None,
            tiling: LibaomTiling::None,
            sharpness: None,
            deltaq_mode: None,
            enable_qm: None,
            qm_min: None,
            qm_max: None,
            color: Color::srgb_ycbcr(),
            icc_profile: None,
            exif: None,
            orientation: 1,
            content_light_level: None,
        }
    }
}

impl LibaomOptions {
    /// Creates default options for the given source format.
    #[must_use]
    pub fn new(format: SourceFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_format(mut self, format: SourceFormat) -> Self {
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
    pub fn with_speed(mut self, speed: u8) -> Self {
        self.speed = speed;
        self
    }

    #[must_use]
    pub fn with_chroma(mut self, chroma: Subsampling) -> Self {
        self.chroma = chroma;
        self
    }

    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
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

fn check_range(key: &str, value: Option<u8>, max: u8) -> Result<()> {
    if let Some(v) = value
        && v > max
    {
        return Err(Error::invalid(format!(
            "option '{key}' must be in 0..={max}, got {v}"
        )));
    }
    Ok(())
}

fn check_quality(key: &str, value: Option<u8>) -> Result<()> {
    if let Some(v) = value
        && !(1..=100).contains(&v)
    {
        return Err(Error::invalid(format!(
            "option '{key}' must be in 1..=100, got {v}"
        )));
    }
    Ok(())
}

pub(crate) fn map_aom_error(error: AomError) -> Error {
    match error {
        AomError::Invalid(message) => Error::InvalidInput(message),
        AomError::Io { kind, message } => Error::Io { kind, message },
        other => Error::Libaom(other.to_string()),
    }
}

/// Validated libaom AVIF encoder.
pub struct LibaomEncoder {
    params: AvifParams,
    tiling: LibaomTiling,
}

impl LibaomEncoder {
    /// Validates `options` and constructs a reusable encoder.
    pub fn new(options: LibaomOptions) -> Result<Self> {
        if !matches!(options.bit_depth, 8 | 10 | 12) {
            return Err(Error::invalid(format!(
                "option 'bit_depth' must be 8, 10 or 12, got {}",
                options.bit_depth
            )));
        }
        check_quality("quality", options.quality)?;
        check_quality("alpha_quality", options.alpha_quality)?;
        check_range("speed", Some(options.speed), 9)?;
        check_range("tile_columns_log2", options.tile_columns_log2, 6)?;
        check_range("tile_rows_log2", options.tile_rows_log2, 6)?;
        check_range("sharpness", options.sharpness, 7)?;
        check_range("deltaq_mode", options.deltaq_mode, 5)?;
        check_range("qm_min", options.qm_min, 15)?;
        check_range("qm_max", options.qm_max, 15)?;

        if options.color.matrix == Matrix::Identity
            && (options.chroma != Subsampling::S444
                || matches!(options.format, SourceFormat::Gray | SourceFormat::GrayAlpha))
        {
            return Err(Error::invalid(
                "color \"srgb\" stores G, B, R planes and needs chroma \"444\" with an rgb or rgba format",
            ));
        }

        if options.tiling != LibaomTiling::None
            && (options.tile_columns_log2.is_some() || options.tile_rows_log2.is_some())
        {
            return Err(Error::invalid(
                "option 'tiling' cannot be combined with 'tile_columns_log2' or 'tile_rows_log2'",
            ));
        }

        let quality_value = options.quality.unwrap_or(DEFAULT_QUALITY);
        let alpha_quality = options.alpha_quality.unwrap_or(quality_value);
        let tuning = Tuning {
            tune: Some(options.tune),
            row_mt: options.row_mt,
            tile_columns_log2: options.tile_columns_log2,
            tile_rows_log2: options.tile_rows_log2,
            auto_tiles: (options.tiling == LibaomTiling::Libaom).then_some(true),
            sharpness: options.sharpness,
            deltaq_mode: options.deltaq_mode,
            enable_qm: options.enable_qm,
            qm_min: options.qm_min,
            qm_max: options.qm_max,
        };

        Ok(Self {
            params: AvifParams {
                width: 0,
                height: 0,
                bit_depth: options.bit_depth,
                format: options.format,
                subsampling: options.chroma,
                color: options.color,
                chroma_position: 0,
                quantizer: quality_to_quantizer(quality_value, tuning.tune),
                // Alpha is always tuned for psnr, so it uses the linear map.
                alpha_quantizer: quality_to_quantizer(alpha_quality, None),
                speed: options.speed,
                threads: options.threads,
                tuning,
                icc_profile: options.icc_profile,
                exif: options.exif,
                orientation: options.orientation,
                content_light_level: options.content_light_level,
            },
            tiling: options.tiling,
        })
    }

    /// Configured source format.
    #[must_use]
    pub const fn format(&self) -> SourceFormat {
        self.params.format
    }

    /// Whether the input buffer must hold 16-bit samples.
    #[must_use]
    pub const fn is_wide(&self) -> bool {
        self.params.bit_depth > 8
    }

    /// Takes the depth, sampling, and colour of YUV planes over the options.
    pub fn use_yuv_planes(&mut self, descriptor: &YuvDescriptor) -> Result<YuvColor> {
        let yuv = YuvColor::from_descriptor(descriptor)?;
        self.params.format = if descriptor.alpha {
            SourceFormat::Rgba
        } else {
            SourceFormat::Rgb
        };
        self.params.bit_depth = descriptor.bit_depth;
        self.params.subsampling = match yuv.chroma {
            YuvChroma::S420 => Subsampling::S420,
            YuvChroma::S422 => Subsampling::S422,
            YuvChroma::S444 => Subsampling::S444,
        };
        self.params.color = Color {
            primaries: yuv.primaries,
            transfer: yuv.transfer,
            matrix_coefficients: yuv.matrix,
            full_range: yuv.full_range,
            // Only whether it is the identity matters when nothing is converted.
            matrix: if yuv.matrix == 0 {
                Matrix::Identity
            } else {
                Matrix::Bt601
            },
        };
        self.params.chroma_position = yuv.position;
        Ok(yuv)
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
            .and_then(|pixels| pixels.checked_mul(self.params.format.channels()))
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    fn params_for(&self, width: usize, height: usize) -> AvifParams {
        let mut params = self.params.clone();
        params.width = width;
        params.height = height;
        if self.tiling == LibaomTiling::Libavif {
            let (columns, rows) = libaom_bridge::libavif_tiles(width, height);
            params.tuning.tile_columns_log2 = Some(columns);
            params.tuning.tile_rows_log2 = Some(rows);
        }
        params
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
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U8.label())?;
        let params = self.params_for(width, height);
        libaom_bridge::encode_avif(pixels, &params).map_err(map_aom_error)
    }

    /// Encodes a 10 or 12-bit interleaved buffer.
    pub fn encode_u16(&self, pixels: &[u16], width: usize, height: usize) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U16.label())?;
        let params = self.params_for(width, height);
        libaom_bridge::encode_avif(pixels, &params).map_err(map_aom_error)
    }

    /// Encodes ready Y, U, V (and optional alpha) planes without converting them.
    pub fn encode_planes(
        &self,
        descriptor: &YuvDescriptor,
        chroma: YuvChroma,
        samples: YuvSamples,
    ) -> Result<Vec<u8>> {
        self.expected_samples(descriptor.width, descriptor.height)?;
        let params = self.params_for(descriptor.width, descriptor.height);
        let result = match samples {
            YuvSamples::U8(planes) => {
                if self.is_wide() {
                    return Err(Error::invalid(
                        "bit_depth > 8 requires 16-bit unsigned YUV planes",
                    ));
                }
                check_plane_lengths(&planes, descriptor, chroma)?;
                let [y, u, v, alpha] = planes;
                let alpha = descriptor.alpha.then_some(alpha);
                libaom_bridge::encode_avif_planes(y, u, v, alpha, &params)
            }
            YuvSamples::U16(planes) => {
                if !self.is_wide() {
                    return Err(Error::invalid(
                        "bit_depth 8 requires 8-bit unsigned YUV planes",
                    ));
                }
                check_plane_lengths(&planes, descriptor, chroma)?;
                let [y, u, v, alpha] = planes;
                let alpha = descriptor.alpha.then_some(alpha);
                libaom_bridge::encode_avif_planes(y, u, v, alpha, &params)
            }
        };
        result.map_err(map_aom_error)
    }
}
