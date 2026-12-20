//! Options and validated encoder for JPEG XL (jixel).

use jixel::{
    Arbiter, CodingTransform, ColorEncoding, DecodingSpeed, EncodeConfig, GainMap, Grain,
    GroupOrder, InkConvention, LossyModular, Orientation, Primaries, RenderingIntent, Speed,
    TransferFunction, WhitePoint,
};

use crate::jxl::brotli::BrotliCodec;
use crate::jxl::formats::JxlFormat;
use crate::pixels::{Pixels, SampleType, check_sample_count};
use crate::{Error, Result};

/// Maximum dimension accepted by jixel.
pub const MAX_DIMENSION: usize = (1 << 30) - 1;

/// Options for one JPEG XL encode.
///
/// Leaving an optional field as `None` keeps the encoder default (or, for
/// speed-controlled fields, whatever the selected `speed` tier sets).
#[derive(Debug, Clone, Default)]
pub struct JxlOptions {
    pub format: JxlFormat,
    pub distance: Option<f32>,
    pub quality: Option<f32>,
    pub lossless: Option<bool>,
    pub near_lossless: Option<u16>,
    pub speed: Option<Speed>,
    pub progressive: bool,
    pub qprogressive_ac: Option<bool>,
    pub progressive_passes: Option<u32>,
    pub progressive_shifts: Option<Vec<u32>>,
    pub progressive_dc: Option<bool>,
    pub progressive_dc_levels: Option<u32>,
    pub patches: Option<bool>,
    pub patch_epf: Option<bool>,
    pub glyph_templates: Option<bool>,
    pub splines: Option<bool>,
    pub edge_splines: Option<bool>,
    pub dots: Option<bool>,
    pub ink_layer: Option<bool>,
    pub vector_layers: Option<bool>,
    pub crop_frames: Option<bool>,
    pub upsampling: Option<bool>,
    pub function_fields: Option<bool>,
    pub function_fields_portable: Option<bool>,
    pub learned_rate: Option<bool>,
    pub lossy_modular: Option<LossyModular>,
    pub modular_vertical_first: Option<bool>,
    pub group_order: Option<GroupOrder>,
    pub alpha_distance: Option<f32>,
    pub fill_invisible: Option<bool>,
    pub num_threads: Option<usize>,
    pub arbiter: Option<Arbiter>,
    pub decoding_speed: Option<DecodingSpeed>,
    pub orientation: Option<Orientation>,
    pub color_space: Option<ColorEncoding>,
    pub white_point: Option<WhitePoint>,
    pub primaries: Option<Primaries>,
    pub transfer_function: Option<TransferFunction>,
    pub rendering_intent: Option<RenderingIntent>,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
    pub brotli_metadata: bool,
    pub brotli_quality: Option<u8>,
    pub brotli_lgwin: Option<u8>,
    pub intensity_target: Option<f32>,
    pub min_nits: Option<f32>,
    pub relative_to_max_display: Option<bool>,
    pub linear_below: Option<f32>,
    pub coding_transform: Option<CodingTransform>,
    pub grain: Option<Grain>,
    pub ink_convention: Option<InkConvention>,
    pub gain_map: Option<GainMap>,
}

impl JxlOptions {
    /// Creates default options for the given pixel format.
    #[must_use]
    pub fn new(format: JxlFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_format(mut self, format: JxlFormat) -> Self {
        self.format = format;
        self
    }

    #[must_use]
    pub fn with_quality(mut self, quality: f32) -> Self {
        self.quality = Some(quality);
        self.distance = None;
        self
    }

    #[must_use]
    pub fn with_distance(mut self, distance: f32) -> Self {
        self.distance = Some(distance);
        self.quality = None;
        self
    }

    #[must_use]
    pub fn with_lossless(mut self, lossless: bool) -> Self {
        self.lossless = Some(lossless);
        self
    }

    #[must_use]
    pub fn with_speed(mut self, speed: Speed) -> Self {
        self.speed = Some(speed);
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

    #[must_use]
    pub fn with_xmp(mut self, xmp: Vec<u8>) -> Self {
        self.xmp = Some(xmp);
        self
    }

    #[must_use]
    pub fn with_color_space(mut self, color_space: ColorEncoding) -> Self {
        self.color_space = Some(color_space);
        self
    }

    #[must_use]
    pub fn with_num_threads(mut self, num_threads: usize) -> Self {
        self.num_threads = Some(num_threads);
        self
    }

    #[must_use]
    pub fn with_gain_map(mut self, gain_map: GainMap) -> Self {
        self.gain_map = Some(gain_map);
        self
    }
}

/// Validated JPEG XL encoder ready to encode one or more images with the same settings.
pub struct JxlEncoder {
    format: JxlFormat,
    config: EncodeConfig,
    ink_convention: InkConvention,
}

impl JxlEncoder {
    /// Validates `options` and constructs a reusable encoder.
    pub fn new(options: JxlOptions) -> Result<Self> {
        let mut config = EncodeConfig::default();

        if options.quality.is_some() && options.distance.is_some() {
            return Err(Error::invalid(
                "only one of quality and distance may be set",
            ));
        }
        if let Some(quality) = options.quality {
            if !quality.is_finite() || quality <= 0.0 || quality > 100.0 {
                return Err(Error::invalid("quality must be in (0, 100]"));
            }
            config = config.with_quality(quality);
        } else {
            let distance = options.distance.unwrap_or(1.0);
            if !distance.is_finite() || distance <= 0.0 {
                return Err(Error::invalid("distance must be a finite positive number"));
            }
            config = config.with_distance(distance);
        }

        if let Some(value) = options.lossless {
            config.lossless = value;
        }
        if let Some(value) = options.near_lossless {
            config.near_lossless = value;
        }
        // Apply speed tier before explicit overrides so explicit fields always win.
        if let Some(speed) = options.speed {
            config = config.with_speed(speed);
        }

        // `progressive` is the cjxl `-p` shortcut: shift-split AC passes, a progressive DC frame,
        // center-first groups and no patches. Each piece yields to an explicit option of its own.
        let progressive_shortcut = options.progressive;
        config.progressive = options.qprogressive_ac.unwrap_or(progressive_shortcut);
        if let Some(passes) = options.progressive_passes {
            if !(1..=4).contains(&passes) {
                return Err(Error::invalid("progressive_passes must be in 1..=4"));
            }
            config.progressive_passes = Some(passes);
        }
        if let Some(shifts) = options.progressive_shifts {
            let valid = !shifts.is_empty()
                && shifts.len() <= 4
                && shifts.iter().all(|shift| *shift <= 3)
                && shifts.last() == Some(&0);
            if !valid {
                return Err(Error::invalid(
                    "progressive_shifts must be 1 to 4 values in 0..=3 ending with 0",
                ));
            }
            config.progressive_shifts = Some(shifts);
        }
        if let Some(value) = options.progressive_dc {
            config.progressive_dc = value;
        } else if progressive_shortcut {
            config.progressive_dc = true;
        }
        if let Some(levels) = options.progressive_dc_levels {
            config.progressive_dc_levels = Some(levels);
        }

        if let Some(value) = options.patches {
            config.patches = value;
        } else if progressive_shortcut {
            config.patches = false;
        }
        if let Some(value) = options.patch_epf {
            config.patch_epf = value;
        }
        if let Some(value) = options.glyph_templates {
            config.glyph_templates = value;
        }
        if let Some(value) = options.splines {
            config.splines = value;
        }
        if let Some(value) = options.edge_splines {
            config.edge_splines = value;
        }
        if let Some(value) = options.dots {
            config.dots = value;
        }
        if let Some(value) = options.ink_layer {
            config.ink_layer = value;
        }
        if let Some(value) = options.vector_layers {
            config.vector_layers = value;
        }
        if let Some(value) = options.crop_frames {
            config.crop_frames = value;
        }
        if let Some(value) = options.upsampling {
            config.upsampling = value;
        }
        if let Some(value) = options.function_fields {
            config.function_fields = value;
        }
        if let Some(value) = options.function_fields_portable {
            config.function_fields_portable = value;
        }
        if let Some(value) = options.learned_rate {
            config.learned_rate = value;
        }
        if let Some(value) = options.lossy_modular {
            config.lossy_modular = value;
        }
        if let Some(value) = options.modular_vertical_first {
            config.modular_vertical_first = value;
        }
        if let Some(value) = options.group_order {
            config.group_order = value;
        } else if progressive_shortcut {
            config.group_order = GroupOrder::CenterFirst;
        }

        if let Some(value) = options.alpha_distance {
            if !value.is_finite() || !(0.0..=25.0).contains(&value) {
                return Err(Error::invalid(
                    "alpha_distance must be finite and in 0.0..=25.0",
                ));
            }
            config.alpha_distance = Some(value);
        }
        if let Some(value) = options.fill_invisible {
            config.fill_invisible = value;
        }
        if let Some(threads) = options.num_threads {
            if threads == 0 {
                return Err(Error::invalid("num_threads must be at least 1"));
            }
            config.num_threads = threads;
        }
        if let Some(value) = options.arbiter {
            config.arbiter = value;
        }
        if let Some(value) = options.decoding_speed {
            config.decoding_speed = value;
        }
        if let Some(value) = options.orientation {
            config.orientation = value;
        }

        let mut encoding = options.color_space.unwrap_or_default();
        if let Some(value) = options.white_point {
            encoding.white_point = value;
        }
        if let Some(value) = options.primaries {
            encoding.primaries = value;
        }
        if let Some(value) = options.transfer_function {
            encoding.transfer = value;
        }
        if let Some(value) = options.rendering_intent {
            encoding.rendering_intent = value;
        }
        config.color_encoding = encoding;

        if let Some(value) = options.icc_profile {
            config.icc_profile = Some(value);
        }
        if let Some(value) = options.exif {
            config.exif = Some(value);
        }
        if let Some(value) = options.xmp {
            config.xmp = Some(value);
        }

        if let Some(nits) = options.intensity_target {
            if !nits.is_finite() || nits <= 0.0 {
                return Err(Error::invalid(
                    "intensity_target must be a finite positive number",
                ));
            }
            config.intensity_target = Some(nits);
        }
        if let Some(value) = options.min_nits {
            config.min_nits = value;
        }
        if let Some(value) = options.relative_to_max_display {
            config.relative_to_max_display = value;
        }
        if let Some(value) = options.linear_below {
            config.linear_below = value;
        }

        if let Some(value) = options.coding_transform {
            config.coding_transform = value;
        }

        if let Some(grain) = options.grain {
            match grain {
                Grain::Lut(lut) => {
                    if lut
                        .iter()
                        .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
                    {
                        return Err(Error::invalid(
                            "grain_lut values must be finite and in 0.0..=1.0",
                        ));
                    }
                }
                Grain::PhotonIso(iso) => {
                    if !iso.is_finite() || iso <= 0.0 {
                        return Err(Error::invalid(
                            "photon_noise_iso must be a finite positive number",
                        ));
                    }
                }
                Grain::Measured(multiplier) => {
                    if !multiplier.is_finite() || multiplier < 0.0 {
                        return Err(Error::invalid(
                            "grain_multiplier must be a finite non-negative number",
                        ));
                    }
                }
                Grain::Off | Grain::Auto => {}
            }
            config.grain = grain;
        }

        let ink_convention = options.ink_convention.unwrap_or(InkConvention::Amount);

        if options.format.is_cmyk()
            && config
                .icc_profile
                .as_ref()
                .is_none_or(|profile| profile.is_empty())
        {
            return Err(Error::invalid(
                "cmyk formats require a non-empty icc_profile",
            ));
        }

        if options.brotli_metadata {
            let quality = options.brotli_quality.unwrap_or(9);
            let lgwin = options.brotli_lgwin.unwrap_or(22);
            if quality > 11 {
                return Err(Error::invalid("brotli_quality must be in 0..=11"));
            }
            if !(10..=24).contains(&lgwin) {
                return Err(Error::invalid("brotli_lgwin must be in 10..=24"));
            }
            config = config.with_brotli_compression(Box::new(BrotliCodec {
                quality: i32::from(quality),
                lgwin: i32::from(lgwin),
            }));
        }

        if let Some(gain_map) = options.gain_map {
            config.gain_map = Some(gain_map);
        }

        Ok(Self {
            format: options.format,
            config,
            ink_convention,
        })
    }

    /// Configured pixel format.
    #[must_use]
    pub const fn format(&self) -> JxlFormat {
        self.format
    }

    /// Validates dimensions and returns the expected number of samples.
    pub fn expected_samples(&self, width: usize, height: usize) -> Result<usize> {
        if width == 0 || height == 0 {
            return Err(Error::invalid("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(Error::invalid(
                "image dimensions must not exceed 1073741823",
            ));
        }
        width
            .checked_mul(height)
            .and_then(|samples| samples.checked_mul(self.format.channels()))
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    /// Encodes a borrowed [`Pixels`] buffer into a JPEG XL codestream or container.
    pub fn encode<'a>(
        &self,
        pixels: impl Into<Pixels<'a>>,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        let pixels = pixels.into();
        let expected_sample = self.format.sample_type();
        if pixels.sample_type() != expected_sample {
            return Err(Error::invalid(format!(
                "expected {} samples for this format, got {}",
                expected_sample.label(),
                pixels.sample_type().label()
            )));
        }
        check_sample_count(pixels.len(), expected, expected_sample.label())?;
        match pixels {
            Pixels::U8(slice) => self.encode_u8(slice, width, height),
            Pixels::U16(slice) => self.encode_u16(slice, width, height),
            Pixels::F32(slice) => self.encode_f32(slice, width, height),
            _ => unreachable!("checked sample_type above"),
        }
    }

    /// Encodes an already-validated 8-bit buffer.
    pub fn encode_u8(&self, pixels: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U8.label())?;
        let encoded = match self.format {
            JxlFormat::Rgb8 => jixel::encode_image(pixels, width, height, &self.config),
            JxlFormat::Rgba8 => jixel::encode_image_with_alpha(pixels, width, height, &self.config),
            JxlFormat::Gray8 => jixel::encode_image_gray(pixels, width, height, &self.config),
            JxlFormat::GrayAlpha8 => {
                jixel::encode_image_gray_alpha(pixels, width, height, &self.config)
            }
            JxlFormat::Cmyk8 => jixel::encode_image_cmyk(
                pixels,
                width,
                height,
                self.icc()?,
                self.ink_convention,
                &self.config,
            ),
            _ => Err(jixel::EncodeError::Unsupported(
                "pixel format does not match the 8-bit sample type",
            )),
        };
        encoded.map_err(|error| Error::Jxl(error.to_string()))
    }

    /// Encodes an already-validated 16-bit buffer.
    pub fn encode_u16(&self, pixels: &[u16], width: usize, height: usize) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U16.label())?;
        let encoded = match self.format {
            JxlFormat::Rgb10 | JxlFormat::Rgb12 | JxlFormat::Rgb16 => match self.format.bits() {
                10 => jixel::encode_image_10bit(pixels, width, height, &self.config),
                12 => jixel::encode_image_12bit(pixels, width, height, &self.config),
                _ => jixel::encode_image_16bit(pixels, width, height, &self.config),
            },
            JxlFormat::Rgba10 | JxlFormat::Rgba12 | JxlFormat::Rgba16 => match self.format.bits() {
                10 => jixel::encode_image_with_alpha_10bit(pixels, width, height, &self.config),
                12 => jixel::encode_image_with_alpha_12bit(pixels, width, height, &self.config),
                _ => jixel::encode_image_with_alpha_16bit(pixels, width, height, &self.config),
            },
            JxlFormat::Gray10 | JxlFormat::Gray12 | JxlFormat::Gray16 => match self.format.bits() {
                10 => jixel::encode_image_gray_10bit(pixels, width, height, &self.config),
                12 => jixel::encode_image_gray_12bit(pixels, width, height, &self.config),
                _ => jixel::encode_image_gray_16bit(pixels, width, height, &self.config),
            },
            JxlFormat::GrayAlpha10 | JxlFormat::GrayAlpha12 | JxlFormat::GrayAlpha16 => {
                match self.format.bits() {
                    10 => jixel::encode_image_gray_alpha_10bit(pixels, width, height, &self.config),
                    12 => jixel::encode_image_gray_alpha_12bit(pixels, width, height, &self.config),
                    _ => jixel::encode_image_gray_alpha_16bit(pixels, width, height, &self.config),
                }
            }
            JxlFormat::Cmyk16 => jixel::encode_image_cmyk_16bit(
                pixels,
                width,
                height,
                16,
                self.icc()?,
                self.ink_convention,
                &self.config,
            ),
            _ => Err(jixel::EncodeError::Unsupported(
                "pixel format does not match the 16-bit sample type",
            )),
        };
        encoded.map_err(|error| Error::Jxl(error.to_string()))
    }

    /// Encodes an already-validated 32-bit float buffer.
    pub fn encode_f32(&self, pixels: &[f32], width: usize, height: usize) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::F32.label())?;
        let encoded = match self.format {
            JxlFormat::RgbF32 => jixel::encode_image_f32(pixels, width, height, &self.config),
            JxlFormat::RgbaF32 => {
                jixel::encode_image_with_alpha_f32(pixels, width, height, &self.config)
            }
            JxlFormat::GrayF32 => jixel::encode_image_gray_f32(pixels, width, height, &self.config),
            JxlFormat::RgbF16 => jixel::encode_image_f16(pixels, width, height, &self.config),
            JxlFormat::RgbaF16 => {
                jixel::encode_image_with_alpha_f16(pixels, width, height, &self.config)
            }
            JxlFormat::GrayF16 => jixel::encode_image_gray_f16(pixels, width, height, &self.config),
            _ => Err(jixel::EncodeError::Unsupported(
                "pixel format does not match the float sample type",
            )),
        };
        encoded.map_err(|error| Error::Jxl(error.to_string()))
    }

    fn icc(&self) -> Result<&[u8]> {
        match self.config.icc_profile.as_deref() {
            Some(profile) if !profile.is_empty() => Ok(profile),
            _ => Err(Error::Jxl(
                "cmyk formats require an ICC profile".to_string(),
            )),
        }
    }
}
