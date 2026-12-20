//! Options and validated encoder for JPEG (jpegli).

use jpegli_bridge::{JpegConfig, JpegError, Scan, Subsampling, quant_preset};

use crate::jpegli::formats::JpegFormat;
use crate::pixels::{Pixels, SampleType, check_sample_count};
use crate::{Error, Result};

/// Maximum dimension accepted by jpegli.
pub const MAX_DIMENSION: usize = 65_500;

/// JFIF pixel density unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DensityUnit {
    Aspect = 0,
    Inch = 1,
    Cm = 2,
}

impl DensityUnit {
    /// Parses a normalized density unit name (`"aspect"`, `"inch"`, `"cm"`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "aspect" => Some(Self::Aspect),
            "inch" => Some(Self::Inch),
            "cm" => Some(Self::Cm),
            _ => None,
        }
    }

    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Custom quantization table selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuantTable {
    Preset(String),
    Custom(Box<([u16; 64], [u16; 64])>),
}

/// Options for one jpegli JPEG encode.
#[derive(Debug, Clone, Default)]
pub struct JpegOptions {
    pub format: JpegFormat,
    pub quality: Option<u8>,
    pub distance: Option<f32>,
    pub target_size: Option<usize>,
    pub psnr_target: Option<f32>,
    pub psnr_tolerance: Option<f32>,
    pub psnr_min_distance: Option<f32>,
    pub psnr_max_distance: Option<f32>,
    pub chroma_subsampling: Option<Subsampling>,
    pub progressive_level: Option<u8>,
    pub optimize_coding: Option<bool>,
    pub rgb: Option<bool>,
    pub yuv: Option<bool>,
    pub sharp_yuv: Option<bool>,
    pub aq_mode: Option<u8>,
    pub aq_scale: Option<f32>,
    pub visual_energy_correction: Option<bool>,
    pub energy_based_rdoq: Option<bool>,
    pub wasserstein_quant: Option<bool>,
    pub std_quant: Option<bool>,
    pub quant_table: Option<QuantTable>,
    pub xyb: Option<bool>,
    pub color_shift_correction: Option<f32>,
    pub smoothing_factor: Option<u8>,
    pub cicp_transfer_function: Option<u8>,
    pub dpi: Option<(u16, u16)>,
    pub density_unit: Option<DensityUnit>,
    pub jfif: Option<bool>,
    pub restart_interval: Option<u16>,
    pub icc_profile: Option<Vec<u8>>,
    pub app_markers: Option<Vec<u8>>,
    pub scan_script: Option<Vec<Scan>>,
    pub progressive_search: Option<bool>,
    pub threads: Option<usize>,
}

impl JpegOptions {
    /// Creates default options for the given pixel format.
    #[must_use]
    pub fn new(format: JpegFormat) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_format(mut self, format: JpegFormat) -> Self {
        self.format = format;
        self
    }

    #[must_use]
    pub fn with_quality(mut self, quality: u8) -> Self {
        self.quality = Some(quality);
        self
    }

    #[must_use]
    pub fn with_distance(mut self, distance: f32) -> Self {
        self.distance = Some(distance);
        self
    }

    #[must_use]
    pub fn with_chroma_subsampling(mut self, subsampling: Subsampling) -> Self {
        self.chroma_subsampling = Some(subsampling);
        self
    }

    #[must_use]
    pub fn with_icc_profile(mut self, icc_profile: Vec<u8>) -> Self {
        self.icc_profile = Some(icc_profile);
        self
    }

    #[must_use]
    pub fn with_xyb(mut self, xyb: bool) -> Self {
        self.xyb = Some(xyb);
        self
    }

    #[must_use]
    pub fn with_progressive_search(mut self, enabled: bool) -> Self {
        self.progressive_search = Some(enabled);
        self
    }

    #[must_use]
    pub fn with_threads(mut self, threads: usize) -> Self {
        self.threads = Some(threads);
        self
    }
}

pub(crate) fn map_jpeg_error(error: JpegError) -> Error {
    match error {
        JpegError::Jpegli { code, message } => Error::Jpegli { code, message },
        JpegError::Io { kind, message } => Error::Io { kind, message },
        other => Error::InvalidInput(other.to_string()),
    }
}

/// Validated jpegli encoder configured for a fixed image geometry and options.
pub struct JpegEncoder {
    format: JpegFormat,
    config: JpegConfig,
}

impl JpegEncoder {
    /// Validates dimensions and `options` and constructs a reusable encoder.
    pub fn new(options: JpegOptions, width: usize, height: usize) -> Result<Self> {
        let width_u32 =
            u32::try_from(width).map_err(|_| Error::invalid("width does not fit into 32 bits"))?;
        let height_u32 = u32::try_from(height)
            .map_err(|_| Error::invalid("height does not fit into 32 bits"))?;
        let mut config = JpegConfig::new(width_u32, height_u32);
        config.color_space = options.format.color_space();

        config.quality = options.quality;
        config.distance = options.distance;
        config.target_size = options.target_size;
        config.psnr_target = options.psnr_target;
        if let Some(value) = options.psnr_tolerance {
            config.psnr_tolerance = value;
        }
        if let Some(value) = options.psnr_min_distance {
            config.psnr_min_distance = value;
        }
        if let Some(value) = options.psnr_max_distance {
            config.psnr_max_distance = value;
        }

        if let Some(value) = options.chroma_subsampling {
            config.subsampling = value;
        }
        if let Some(value) = options.progressive_level {
            config.progressive_level = value;
        }
        if let Some(value) = options.optimize_coding {
            config.optimize_coding = value;
        }
        if let Some(value) = options.rgb {
            config.rgb = value;
        }
        config.yuv = options.yuv.unwrap_or(!config.rgb);
        if config.rgb && config.yuv {
            return Err(Error::invalid("rgb and yuv cannot both be set"));
        }
        if let Some(value) = options.sharp_yuv {
            config.sharp_yuv = value;
        }
        config.aq_mode = options.aq_mode;
        config.aq_scale = options.aq_scale;
        config.visual_energy_correction = options.visual_energy_correction;
        config.energy_based_rdoq = options.energy_based_rdoq;
        if let Some(value) = options.wasserstein_quant {
            config.wasserstein_quant = value;
        }
        if let Some(value) = options.std_quant {
            config.std_quant = value;
        }
        if let Some(table) = options.quant_table {
            config.quant_tables = Some(match table {
                QuantTable::Preset(name) => {
                    let preset = quant_preset(&name).ok_or_else(|| {
                        Error::invalid(format!("invalid value '{name}' for option 'quant_table'"))
                    })?;
                    (*preset.luma, *preset.chroma)
                }
                QuantTable::Custom(tables) => *tables,
            });
        }
        if let Some(value) = options.xyb {
            config.xyb = value;
        }
        config.color_shift_correction = options.color_shift_correction;
        if let Some(value) = options.smoothing_factor {
            config.smoothing_factor = value;
        }
        config.cicp_transfer_function = options.cicp_transfer_function;
        config.dpi = options.dpi;
        config.density_unit = options.density_unit.map(DensityUnit::code);
        config.jfif = options.jfif;
        if let Some(value) = options.restart_interval {
            config.restart_interval = value;
        }
        config.icc_profile = options.icc_profile;
        config.app_markers = options.app_markers;
        config.scan_script = options.scan_script;
        if let Some(value) = options.progressive_search {
            config.progressive_search = value;
        }
        if let Some(value) = options.threads {
            config.threads = value;
        }
        if config.progressive_search {
            if config.scan_script.is_some() {
                return Err(Error::invalid(
                    "option 'progressive_search' cannot be combined with 'scan_script'",
                ));
            }
            if config.progressive_level == 0 {
                return Err(Error::invalid(
                    "option 'progressive_search' needs progressive_level greater than 0",
                ));
            }
            if config.target_size.is_some() || config.psnr_target.is_some() {
                return Err(Error::invalid(
                    "option 'progressive_search' cannot be combined with target_size or psnr_target",
                ));
            }
        }

        Ok(Self {
            format: options.format,
            config,
        })
    }

    /// Configured pixel format.
    #[must_use]
    pub const fn format(&self) -> JpegFormat {
        self.format
    }

    /// Validates dimensions against jpegli limits and returns the expected sample count.
    pub fn expected_samples(&self, width: usize, height: usize) -> Result<usize> {
        if width == 0 || height == 0 {
            return Err(Error::invalid("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(Error::invalid("image dimensions must not exceed 65500"));
        }
        width
            .checked_mul(height)
            .and_then(|samples| samples.checked_mul(self.format.channels()))
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    /// Encodes a borrowed [`Pixels`] buffer.
    pub fn encode<'a>(&self, pixels: impl Into<Pixels<'a>>) -> Result<Vec<u8>> {
        let width = self.config.width as usize;
        let height = self.config.height as usize;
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
            Pixels::U8(slice) => self.encode_u8(slice),
            Pixels::U16(slice) => self.encode_u16(slice),
            Pixels::F32(slice) => self.encode_f32(slice),
            _ => unreachable!("checked sample_type above"),
        }
    }

    /// Encodes an 8-bit buffer.
    pub fn encode_u8(&self, pixels: &[u8]) -> Result<Vec<u8>> {
        let expected =
            self.expected_samples(self.config.width as usize, self.config.height as usize)?;
        check_sample_count(pixels.len(), expected, SampleType::U8.label())?;
        self.config
            .encode_u8(pixels)
            .map(|output| output.data)
            .map_err(map_jpeg_error)
    }

    /// Encodes a 16-bit buffer.
    pub fn encode_u16(&self, pixels: &[u16]) -> Result<Vec<u8>> {
        let expected =
            self.expected_samples(self.config.width as usize, self.config.height as usize)?;
        check_sample_count(pixels.len(), expected, SampleType::U16.label())?;
        self.config
            .encode_u16(pixels)
            .map(|output| output.data)
            .map_err(map_jpeg_error)
    }

    /// Encodes a 32-bit float buffer.
    pub fn encode_f32(&self, pixels: &[f32]) -> Result<Vec<u8>> {
        let expected =
            self.expected_samples(self.config.width as usize, self.config.height as usize)?;
        check_sample_count(pixels.len(), expected, SampleType::F32.label())?;
        self.config
            .encode_f32(pixels)
            .map(|output| output.data)
            .map_err(map_jpeg_error)
    }
}
