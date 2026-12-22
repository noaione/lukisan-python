//! Safe configuration and encoding API for the libjpegli bridge.

use crate::error::JpegError;
use crate::ffi::{self, DataType as FfiDataType};

/// Input colour space of the pixel buffer.
///
/// Mirrors the libjpeg J_COLOR_SPACE values the jpegli fork is built against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorSpace {
    /// One channel, 0..=255 (or 0..=65535 / float).
    Gray,
    /// Interleaved red, green, blue.
    #[default]
    Rgb,
    /// Interleaved Y, Cb, Cr.
    YCbCr,
    /// Interleaved cyan, magenta, yellow, black.
    Cmyk,
    /// Interleaved Y, Cb, Cr, black.
    Ycck,
    /// Interleaved red, green, blue (extended).
    ExtRgb,
    /// Interleaved red, green, blue, pad (extended).
    ExtRgbx,
    /// Interleaved blue, green, red (extended).
    ExtBgr,
    /// Interleaved blue, green, red, pad (extended).
    ExtBgrx,
    /// Interleaved pad, blue, green, red (extended).
    ExtXbgr,
    /// Interleaved pad, red, green, blue (extended).
    ExtXrgb,
    /// Interleaved red, green, blue, alpha (alpha is ignored).
    ExtRgba,
    /// Interleaved blue, green, red, alpha (alpha is ignored).
    ExtBgra,
    /// Interleaved alpha, blue, green, red (alpha is ignored).
    ExtAbgr,
    /// Interleaved alpha, red, green, blue (alpha is ignored).
    ExtArgb,
}

impl ColorSpace {
    /// Number of interleaved channels per pixel.
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb | Self::YCbCr | Self::ExtRgb | Self::ExtBgr => 3,
            Self::Cmyk
            | Self::Ycck
            | Self::ExtRgbx
            | Self::ExtBgrx
            | Self::ExtXbgr
            | Self::ExtXrgb
            | Self::ExtRgba
            | Self::ExtBgra
            | Self::ExtAbgr
            | Self::ExtArgb => 4,
        }
    }

    /// True for the 3/4 channel red-green-blue layouts.
    pub const fn is_rgb_family(self) -> bool {
        matches!(
            self,
            Self::Rgb
                | Self::ExtRgb
                | Self::ExtBgr
                | Self::ExtRgbx
                | Self::ExtBgrx
                | Self::ExtXbgr
                | Self::ExtXrgb
                | Self::ExtRgba
                | Self::ExtBgra
                | Self::ExtAbgr
                | Self::ExtArgb
        )
    }

    /// True for the cyan-magenta-yellow-black layouts.
    pub const fn is_cmyk_family(self) -> bool {
        matches!(self, Self::Cmyk | Self::Ycck)
    }

    fn to_ffi(self) -> ffi::Colorspace {
        match self {
            Self::Gray => ffi::Colorspace::Gray,
            Self::Rgb => ffi::Colorspace::Rgb,
            Self::YCbCr => ffi::Colorspace::YCbCr,
            Self::Cmyk => ffi::Colorspace::Cmyk,
            Self::Ycck => ffi::Colorspace::Ycck,
            Self::ExtRgb => ffi::Colorspace::ExtRgb,
            Self::ExtRgbx => ffi::Colorspace::ExtRgbx,
            Self::ExtBgr => ffi::Colorspace::ExtBgr,
            Self::ExtBgrx => ffi::Colorspace::ExtBgrx,
            Self::ExtXbgr => ffi::Colorspace::ExtXbgr,
            Self::ExtXrgb => ffi::Colorspace::ExtXrgb,
            Self::ExtRgba => ffi::Colorspace::ExtRgba,
            Self::ExtBgra => ffi::Colorspace::ExtBgra,
            Self::ExtAbgr => ffi::Colorspace::ExtAbgr,
            Self::ExtArgb => ffi::Colorspace::ExtArgb,
        }
    }
}

/// Chroma subsampling. Auto lets jpegli's distance heuristics choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Subsampling {
    /// Let the encoder decide from the butteraugli distance.
    #[default]
    Auto,
    /// 4:4:4, no chroma subsampling.
    S444,
    /// 4:4:0, vertical chroma halving.
    S440,
    /// 4:2:2, horizontal chroma halving.
    S422,
    /// 4:2:0, horizontal and vertical chroma halving.
    S420,
}

impl Subsampling {
    fn to_ffi(self) -> ffi::Subsampling {
        match self {
            Self::Auto => ffi::Subsampling::Auto,
            Self::S444 => ffi::Subsampling::S444,
            Self::S440 => ffi::Subsampling::S440,
            Self::S422 => ffi::Subsampling::S422,
            Self::S420 => ffi::Subsampling::S420,
        }
    }
}

/// Sample type of the interleaved input buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataType {
    /// 8-bit unsigned samples (the JPEG output precision).
    #[default]
    U8,
    /// 16-bit unsigned samples; the encoder converts them to 8 bits.
    U16,
    /// 32-bit IEEE-754 samples in 0.0..=1.0.
    F32,
}

impl DataType {
    /// Bytes per sample in the interleaved buffer.
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::U16 => 2,
            Self::F32 => 4,
        }
    }

    fn to_ffi(self) -> FfiDataType {
        match self {
            Self::U8 => FfiDataType::U8,
            Self::U16 => FfiDataType::U16,
            Self::F32 => FfiDataType::F32,
        }
    }
}

/// One scan of a custom progressive script.
///
/// `components` are indices into the encoder's component array (0 = first
/// component). DC scans may interleave several components; jpegli requires
/// AC scans to name exactly one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    /// Component indices taking part in the scan, in ascending order.
    pub components: Vec<u8>,
    /// Spectral selection range `Ss..=Se` (0..=63).
    pub spectral: (u8, u8),
    /// Successive approximation bits `(Ah, Al)` (0..=10).
    pub approximation: (u8, u8),
}

impl Scan {
    fn to_ffi(&self) -> ffi::Scan {
        let mut components = [0i32; 4];
        for (slot, component) in components.iter_mut().zip(self.components.iter()) {
            *slot = i32::from(*component);
        }
        ffi::Scan {
            num_components: self.components.len() as i32,
            components,
            ss: i32::from(self.spectral.0),
            se: i32::from(self.spectral.1),
            ah: i32::from(self.approximation.0),
            al: i32::from(self.approximation.1),
        }
    }
}

/// Result of a successful encode.
#[derive(Debug, Clone)]
pub struct EncodeOutput {
    /// Encoded JPEG bytes.
    pub data: Vec<u8>,
    /// Butteraugli distance that produced this output. When quality, PSNR or
    /// target size drove the encoder this reports the derived/attempted
    /// distance, not a measured one.
    pub distance: f32,
}

/// JPEG encoder configuration.
///
/// All optional knobs default to "let the encoder decide"; see the field docs.
/// The struct is plain data and is Send + Sync.
#[derive(Debug, Clone)]
pub struct JpegConfig {
    /// Image width in pixels (1..=65500).
    pub width: u32,
    /// Image height in pixels (1..=65500).
    pub height: u32,
    /// Interleaved input colour space.
    pub color_space: ColorSpace,
    /// libjpeg-style quality, 1..=100. Mutually exclusive with distance, PS
    /// NR target and target size.
    pub quality: Option<u8>,
    /// Butteraugli distance (0..=25). Lower is better quality.
    pub distance: Option<f32>,
    /// Ask for a specific output size in bytes; runs an iterative search that
    /// re-encodes with different distances.
    pub target_size: Option<usize>,
    /// Aim for a PSNR instead of a distance.
    pub psnr_target: Option<f32>,
    /// PSNR search tolerance (default 0.01).
    pub psnr_tolerance: f32,
    /// PSNR search lower distance bound (default 0.1).
    pub psnr_min_distance: f32,
    /// PSNR search upper distance bound (default 25.0).
    pub psnr_max_distance: f32,
    /// Explicit chroma subsampling.
    pub subsampling: Subsampling,
    /// Progressive level, 0 (sequential) ..= 2 (default 2).
    pub progressive_level: u8,
    /// Optimise the Huffman tables (default true). Disabling requires a
    /// progressive level of 0.
    pub optimize_coding: bool,
    /// Encode in the RGB colour space (very inefficient, but lossless
    /// chroma). Requires `yuv = false`.
    pub rgb: bool,
    /// Stay in YCbCr at quality 100 (default true). Without it jpegli switches
    /// RGB input to an RGB JPEG at distance 0.
    pub yuv: bool,
    /// Use linear-light sharp YUV downsampling for 4:2:0.
    pub sharp_yuv: bool,
    /// Adaptive quantization mode: 0 = off, 1 = legacy, 2 = AQ + visual
    /// energy correction. None leaves the library default (2).
    pub aq_mode: Option<u8>,
    /// Adaptive quantization scale. None lets the encoder derive it from the
    /// distance.
    pub aq_scale: Option<f32>,
    /// Visual energy correction toggle. None derives it from aq_mode.
    pub visual_energy_correction: Option<bool>,
    /// Energy-based RDOQ toggle. None derives it from aq_mode.
    pub energy_based_rdoq: Option<bool>,
    /// Wasserstein optimal-transport quantization.
    pub wasserstein_quant: bool,
    /// Use the Annex K standard quantization tables.
    pub std_quant: bool,
    /// Base quantization tables `(luma, chroma)` in natural order, scaled by the
    /// distance like the standard tables. Not usable with `psnr_target`.
    pub quant_tables: Option<([u16; 64], [u16; 64])>,
    /// Encode in jpegli's XYB colour space and embed the XYB ICC profile, like
    /// `cjpegli --xyb`. Needs 3 channel sRGB input. Few decoders understand the
    /// result: it looks wrong without XYB-aware colour management.
    pub xyb: bool,
    /// Colour-shift correction factor in 0.0..=1.0. None auto-detects it from
    /// warm yellow pixels, like cjpegli.
    pub color_shift_correction: Option<f32>,
    /// CICP transfer function code. None derives it from the ICC profile.
    pub cicp_transfer_function: Option<u8>,
    /// libjpeg smoothing factor, 0..=100.
    pub smoothing_factor: u8,
    /// Physical resolution in dots per inch.
    pub dpi: Option<(u16, u16)>,
    /// JFIF density unit: 0 = aspect ratio, 1 = dots per inch, 2 = dots per
    /// cm. None leaves the library default.
    pub density_unit: Option<u8>,
    /// Write the JFIF APP0 marker. None leaves the library default. RGB output
    /// never gets one: decoders would read it as YCbCr.
    pub jfif: Option<bool>,
    /// Restart interval in MCUs (0 = none).
    pub restart_interval: u16,
    /// ICC profile embedded as APP2 segments.
    pub icc_profile: Option<Vec<u8>>,
    /// Raw concatenated APPn segments. When set, the JFIF and Adobe markers
    /// are suppressed and exactly these segments are written.
    pub app_markers: Option<Vec<u8>>,
    /// Custom progressive scan script. When set, `progressive_level` is
    /// ignored and the scans below are written verbatim.
    pub scan_script: Option<Vec<Scan>>,
    /// Run mozjpeg's progressive scan-script search on the quantized DCT
    /// coefficients and keep the smallest output.
    pub progressive_search: bool,
    /// Worker threads for `progressive_search` (0 = auto, capped by hardware
    /// concurrency; 1 = serial).
    pub threads: usize,
}

impl JpegConfig {
    /// Creates a configuration with YCbCr output by default.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            color_space: ColorSpace::Rgb,
            quality: None,
            distance: None,
            target_size: None,
            psnr_target: None,
            psnr_tolerance: 0.01,
            psnr_min_distance: 0.1,
            psnr_max_distance: 25.0,
            subsampling: Subsampling::Auto,
            progressive_level: 2,
            optimize_coding: true,
            rgb: false,
            yuv: true,
            sharp_yuv: false,
            aq_mode: None,
            aq_scale: None,
            visual_energy_correction: None,
            energy_based_rdoq: None,
            wasserstein_quant: false,
            std_quant: false,
            quant_tables: None,
            xyb: false,
            color_shift_correction: None,
            cicp_transfer_function: None,
            smoothing_factor: 0,
            dpi: None,
            density_unit: None,
            jfif: None,
            restart_interval: 0,
            icc_profile: None,
            app_markers: None,
            scan_script: None,
            progressive_search: false,
            threads: 0,
        }
    }

    /// Sets the input colour space.
    pub fn with_color_space(mut self, color_space: ColorSpace) -> Self {
        self.color_space = color_space;
        self
    }

    /// Sets a libjpeg-style quality.
    pub fn with_quality(mut self, quality: u8) -> Self {
        self.quality = Some(quality);
        self.distance = None;
        self.psnr_target = None;
        self.target_size = None;
        self
    }

    /// Sets the butteraugli distance.
    pub fn with_distance(mut self, distance: f32) -> Self {
        self.distance = Some(distance);
        self.quality = None;
        self.psnr_target = None;
        self.target_size = None;
        self
    }

    /// Sets explicit chroma subsampling.
    pub fn with_subsampling(mut self, subsampling: Subsampling) -> Self {
        self.subsampling = subsampling;
        self
    }

    /// Sets the progressive level (0..=2).
    pub fn with_progressive_level(mut self, level: u8) -> Self {
        self.progressive_level = level;
        self
    }

    /// Sets a custom progressive scan script.
    pub fn with_scan_script(mut self, script: Vec<Scan>) -> Self {
        self.scan_script = Some(script);
        self
    }

    /// Enables or disables mozjpeg's progressive scan-script search.
    pub fn with_progressive_search(mut self, enabled: bool) -> Self {
        self.progressive_search = enabled;
        self
    }

    /// Sets the worker thread cap for `progressive_search` (0 = auto).
    pub fn with_threads(mut self, threads: usize) -> Self {
        self.threads = threads;
        self
    }

    /// Sets the ICC profile.
    pub fn with_icc_profile(mut self, icc: Vec<u8>) -> Self {
        self.icc_profile = Some(icc);
        self
    }

    /// Encodes an 8-bit interleaved buffer.
    pub fn encode_u8(&self, pixels: &[u8]) -> Result<EncodeOutput, JpegError> {
        self.encode_samples(pixels.as_ptr(), pixels.len(), DataType::U8)
    }

    /// Encodes a 16-bit interleaved buffer.
    pub fn encode_u16(&self, pixels: &[u16]) -> Result<EncodeOutput, JpegError> {
        self.encode_samples(pixels.as_ptr().cast::<u8>(), pixels.len(), DataType::U16)
    }

    /// Encodes a 32-bit float interleaved buffer with samples in 0.0..=1.0.
    pub fn encode_f32(&self, pixels: &[f32]) -> Result<EncodeOutput, JpegError> {
        self.encode_samples(pixels.as_ptr().cast::<u8>(), pixels.len(), DataType::F32)
    }

    /// The butteraugli distance the configuration resolves to (quality is
    /// mapped through jpegli's quality-to-distance table).
    pub fn effective_distance(&self) -> f32 {
        if let Some(quality) = self.quality {
            ffi::quality_to_distance(quality)
        } else {
            self.distance.unwrap_or(1.0)
        }
    }

    fn encode_samples(
        &self,
        pixels: *const u8,
        samples: usize,
        data_type: DataType,
    ) -> Result<EncodeOutput, JpegError> {
        self.validate(data_type, samples)?;

        if let Some(target) = self.target_size {
            return self.encode_to_target(pixels, data_type, target);
        }

        let bytes = self.encode_once(pixels, data_type, None)?;
        Ok(EncodeOutput {
            data: bytes,
            distance: self.effective_distance(),
        })
    }

    fn validate(&self, data_type: DataType, samples: usize) -> Result<(), JpegError> {
        if self.width == 0 || self.height == 0 {
            return Err(invalid("image dimensions must be non-zero"));
        }
        if self.width > 65500 || self.height > 65500 {
            return Err(invalid("image dimensions must not exceed 65500"));
        }

        let expected = (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|n| n.checked_mul(self.color_space.channels()))
            .ok_or_else(|| invalid("image dimensions overflow the sample count"))?;
        if samples != expected {
            return Err(JpegError::BufferMismatch {
                expected,
                got: samples,
            });
        }
        let _ = data_type;

        let quality_settings = usize::from(self.quality.is_some())
            + usize::from(self.distance.is_some())
            + usize::from(self.psnr_target.is_some())
            + usize::from(self.target_size.is_some());
        if quality_settings > 1 {
            return Err(invalid(
                "only one of quality, distance, psnr_target and target_size may be set",
            ));
        }

        if let Some(quality) = self.quality
            && !(1..=100).contains(&quality)
        {
            return Err(invalid("quality must be in 1..=100"));
        }
        if let Some(distance) = self.distance
            && (!distance.is_finite() || !(0.0..=25.0).contains(&distance))
        {
            return Err(invalid("distance must be finite and in 0.0..=25.0"));
        }
        if let Some(target) = self.target_size
            && target == 0
        {
            return Err(invalid("target_size must be greater than zero"));
        }
        if let Some(psnr) = self.psnr_target
            && (!psnr.is_finite() || psnr <= 0.0)
        {
            return Err(invalid("psnr_target must be finite and greater than zero"));
        }
        if self.xyb {
            if self.color_space != ColorSpace::Rgb {
                return Err(invalid("xyb needs ColorSpace::Rgb input"));
            }
            if self.rgb
                || self.std_quant
                || self.quant_tables.is_some()
                || self.sharp_yuv
                || self.icc_profile.is_some()
                || self.cicp_transfer_function.is_some()
            {
                return Err(invalid(
                    "xyb cannot be combined with rgb, std_quant, quant_tables, sharp_yuv, \
                     icc_profile or cicp_transfer_function",
                ));
            }
        }
        if let Some((luma, chroma)) = &self.quant_tables {
            if self.std_quant || self.wasserstein_quant || self.psnr_target.is_some() {
                return Err(invalid(
                    "quant_tables cannot be combined with std_quant, wasserstein_quant or psnr_target",
                ));
            }
            // Base entries may exceed 255: they are scaled and clamped afterwards.
            if luma.iter().chain(chroma).any(|&value| value == 0) {
                return Err(invalid("quant_tables entries must be greater than zero"));
            }
        }
        if self.progressive_level > 2 {
            return Err(invalid("progressive_level must be 0, 1 or 2"));
        }
        if !self.optimize_coding && self.progressive_level != 0 {
            return Err(invalid(
                "optimize_coding = false must be used together with progressive_level = 0",
            ));
        }
        if let Some(script) = &self.scan_script {
            validate_scan_script(script, self.color_space.channels())?;
        }
        if self.progressive_search {
            if self.scan_script.is_some() {
                return Err(invalid(
                    "progressive_search cannot be combined with scan_script",
                ));
            }
            if self.progressive_level == 0 {
                return Err(invalid(
                    "progressive_search needs progressive_level greater than 0",
                ));
            }
            if self.target_size.is_some() || self.psnr_target.is_some() {
                return Err(invalid(
                    "progressive_search cannot be combined with target_size or psnr_target",
                ));
            }
        }
        if let Some(mode) = self.aq_mode
            && mode > 2
        {
            return Err(invalid("aq_mode must be 0, 1 or 2"));
        }
        if let Some(scale) = self.aq_scale
            && (!scale.is_finite() || scale < 0.0)
        {
            return Err(invalid("aq_scale must be finite and non-negative"));
        }
        if let Some(factor) = self.color_shift_correction
            && (!factor.is_finite() || !(0.0..=1.0).contains(&factor))
        {
            return Err(invalid("color_shift_correction must be in 0.0..=1.0"));
        }
        if self.smoothing_factor > 100 {
            return Err(invalid("smoothing_factor must be in 0..=100"));
        }
        if let Some((x, y)) = self.dpi
            && (x == 0 || y == 0)
        {
            return Err(invalid("dpi values must be greater than zero"));
        }
        if let Some(unit) = self.density_unit
            && unit > 2
        {
            return Err(invalid("density_unit must be 0, 1 or 2"));
        }
        if self.rgb && self.yuv {
            return Err(invalid("rgb and yuv cannot both be set"));
        }
        if self.rgb {
            if !self.color_space.is_rgb_family() {
                return Err(invalid(
                    "rgb output requires a 3 or 4 channel RGB input colour space",
                ));
            }
            if !matches!(self.subsampling, Subsampling::Auto | Subsampling::S444) {
                return Err(invalid("rgb output only supports 4:4:4 subsampling"));
            }
        }
        if let Some(app_markers) = &self.app_markers {
            validate_app_markers(app_markers)?;
        }
        Ok(())
    }

    fn encode_once(
        &self,
        pixels: *const u8,
        data_type: DataType,
        distance_override: Option<f32>,
    ) -> Result<Vec<u8>, JpegError> {
        let mut config = self.to_ffi(data_type);
        let scans: Vec<ffi::Scan> = self
            .scan_script
            .as_ref()
            .map(|script| script.iter().map(Scan::to_ffi).collect())
            .unwrap_or_default();
        if !scans.is_empty() {
            config.scans = scans.as_ptr();
            config.num_scans = scans.len() as i32;
        }
        if let Some(distance) = distance_override {
            config.quality = 0;
            config.psnr_target = 0.0;
            config.distance = distance;
        }
        ffi::encode(pixels, &config)
    }

    fn encode_to_target(
        &self,
        pixels: *const u8,
        data_type: DataType,
        target_size: usize,
    ) -> Result<EncodeOutput, JpegError> {
        let mut best: Option<(Vec<u8>, f32)> = None;
        let mut best_error = usize::MAX;
        let mut distance_low = -1.0f32;
        let mut distance_high = -1.0f32;
        let mut distance = 1.0f32;

        for _ in 0..15 {
            let clamped = distance.clamp(0.05, 25.0);
            let bytes = self.encode_once(pixels, data_type, Some(clamped))?;
            let size = bytes.len();
            // Prefer being under the requested size to being over it.
            let error = if size < target_size {
                target_size - size
            } else {
                ((size - target_size) as f64 * 1.2) as usize
            };
            if error < best_error {
                best_error = error;
                best = Some((bytes, clamped));
            }

            let relative = size as f32 / target_size as f32;
            if (relative - 1.0).abs() < 0.002 {
                break;
            }
            if size < target_size {
                distance_high = clamped;
            } else {
                distance_low = clamped;
            }

            if distance_high < 0.0 {
                distance *= relative.powf(1.5) * 1.05;
            } else if distance_low < 0.0 {
                distance *= relative.powf(1.5) * 0.95;
            } else {
                distance = 0.5 * (distance_low + distance_high);
            }
        }

        match best {
            Some((data, distance)) => Ok(EncodeOutput { data, distance }),
            None => Err(invalid("target_size search did not produce a result")),
        }
    }

    fn to_ffi(&self, data_type: DataType) -> ffi::Config {
        let (x_dpi, y_dpi) = self.dpi.unwrap_or((0, 0));
        let (icc, icc_len) = optional_slice(&self.icc_profile);
        let (app_markers, app_markers_len) = optional_slice(&self.app_markers);

        ffi::Config {
            width: self.width as i32,
            height: self.height as i32,
            quality: self.quality.map(i32::from).unwrap_or(0),
            distance: self.distance.unwrap_or(-1.0),
            psnr_target: self.psnr_target.unwrap_or(0.0),
            psnr_tolerance: self.psnr_tolerance,
            psnr_min_distance: self.psnr_min_distance,
            psnr_max_distance: self.psnr_max_distance,
            colorspace: self.color_space.to_ffi(),
            subsampling: self.subsampling.to_ffi(),
            datatype: data_type.to_ffi(),
            progressive_level: i32::from(self.progressive_level),
            optimize_coding: i32::from(self.optimize_coding),
            aq_mode: self.aq_mode.map(i32::from).unwrap_or(-1),
            aq_scale: self.aq_scale.unwrap_or(-1.0),
            visual_energy_correction: tri_state(self.visual_energy_correction),
            energy_based_rdoq: tri_state(self.energy_based_rdoq),
            wasserstein_quant: i32::from(self.wasserstein_quant),
            std_quant: i32::from(self.std_quant),
            sharp_yuv: i32::from(self.sharp_yuv),
            color_shift_correction: self.color_shift_correction.unwrap_or(-1.0),
            rgb_colorspace: i32::from(self.rgb),
            force_yuv: i32::from(self.yuv),
            cicp_transfer_function: self.cicp_transfer_function.map(i32::from).unwrap_or(-1),
            smoothing_factor: i32::from(self.smoothing_factor),
            x_dpi: i32::from(x_dpi),
            y_dpi: i32::from(y_dpi),
            density_unit: self.density_unit.map(i32::from).unwrap_or(-1),
            write_jfif: tri_state(self.jfif),
            restart_interval: i32::from(self.restart_interval),
            icc,
            icc_len,
            app_markers,
            app_markers_len,
            scans: std::ptr::null(),
            num_scans: 0,
            progressive_search: i32::from(self.progressive_search),
            threads: i32::try_from(self.threads).unwrap_or(i32::MAX),
            quant_luma: self
                .quant_tables
                .as_ref()
                .map_or(std::ptr::null(), |(luma, _)| luma.as_ptr()),
            quant_chroma: self
                .quant_tables
                .as_ref()
                .map_or(std::ptr::null(), |(_, chroma)| chroma.as_ptr()),
            xyb: i32::from(self.xyb),
        }
    }
}

fn invalid(message: impl Into<String>) -> JpegError {
    JpegError::InvalidInput(message.into())
}

fn tri_state(value: Option<bool>) -> i32 {
    match value {
        Some(true) => 1,
        Some(false) => 0,
        None => -1,
    }
}

fn optional_slice(value: &Option<Vec<u8>>) -> (*const u8, usize) {
    match value {
        Some(bytes) if !bytes.is_empty() => (bytes.as_ptr(), bytes.len()),
        _ => (std::ptr::null(), 0),
    }
}

/// Validates the concatenated APPn segment blob the same way the bridge does.
/// Validates a custom progressive script before it reaches the bridge.
pub fn validate_scan_script(script: &[Scan], channels: usize) -> Result<(), JpegError> {
    if script.is_empty() || script.len() > 128 {
        return Err(invalid("scan_script must hold between 1 and 128 scans"));
    }
    for scan in script {
        if scan.components.is_empty() || scan.components.len() > 4 {
            return Err(invalid("each scan takes between 1 and 4 components"));
        }
        let mut previous: Option<u8> = None;
        for component in &scan.components {
            if usize::from(*component) >= channels {
                return Err(invalid("scan component index is out of range"));
            }
            if let Some(last) = previous
                && *component <= last
            {
                return Err(invalid("scan component indices must ascend"));
            }
            previous = Some(*component);
        }
        if scan.spectral.0 > scan.spectral.1 || scan.spectral.1 > 63 {
            return Err(invalid("scan spectral range must be within 0..=63"));
        }
        if scan.approximation.0 > 10 || scan.approximation.1 > 10 {
            return Err(invalid("scan approximation bits must be within 0..=10"));
        }
    }
    Ok(())
}

fn validate_app_markers(markers: &[u8]) -> Result<(), JpegError> {
    let mut pos = 0usize;
    while pos < markers.len() {
        if pos + 4 > markers.len() {
            return Err(invalid("incomplete APP marker header"));
        }
        let marker = markers[pos + 1];
        let segment_len = ((markers[pos + 2] as usize) << 8) + markers[pos + 3] as usize + 2;
        if markers[pos] != 0xff || !(0xe0..=0xef).contains(&marker) {
            return Err(invalid("invalid APP marker segment"));
        }
        if segment_len <= 4 {
            return Err(invalid("APP marker segment is too short"));
        }
        if pos + segment_len > markers.len() {
            return Err(invalid("incomplete APP marker payload"));
        }
        pos += segment_len;
    }
    Ok(())
}

/// Maps a libjpeg quality (1..=100) onto jpegli's butteraugli distance.
pub fn quality_to_distance(quality: u8) -> f32 {
    ffi::quality_to_distance(quality)
}

/// Settings for [`optimize_jpeg`].
///
/// The defaults reproduce `jpegtran -optimize`: the scan search is enabled,
/// the Huffman tables are optimized and every marker is copied.
#[derive(Debug, Clone)]
pub struct OptimizeConfig {
    /// Search for the smallest progressive scan script.
    pub progressive_search: bool,
    /// Progressive level used when the search is disabled (0 sequential, 1/2
    /// progressive).
    pub progressive_level: u8,
    /// Custom scan script; it disables the search.
    pub scans: Option<Vec<Scan>>,
    /// Rewrite the Huffman tables.
    pub optimize_huffman: bool,
    /// Restart interval, 0 disables restart markers.
    pub restart_interval: u16,
    /// Copy the ICC profile (APP2 `ICC_PROFILE`).
    pub keep_icc: bool,
    /// Copy the Exif payload (APP1 `Exif`).
    pub keep_exif: bool,
    /// Copy the XMP payload (APP1 `http://ns.adobe.com/xap/1.0/` and its
    /// `http://ns.adobe.com/xmp/extension/` continuation).
    pub keep_xmp: bool,
    /// Copy comments (COM).
    pub keep_comments: bool,
    /// Worker threads for `progressive_search` (0 = auto, capped by hardware
    /// concurrency; 1 = serial).
    pub threads: usize,
    /// Drop chroma losslessly (`jpegtran -grayscale`), keeping only the Y
    /// component. Drops any RGB ICC profile when converting from YCbCr.
    pub grayscale: bool,
    /// Re-encode RGB JPEGs as YCbCr at quality 100 and 4:4:4 sampling.
    /// This changes pixels and may increase the file size.
    pub convert_rgb: bool,
}

impl Default for OptimizeConfig {
    fn default() -> Self {
        Self {
            progressive_search: true,
            progressive_level: 2,
            scans: None,
            optimize_huffman: true,
            restart_interval: 0,
            keep_icc: true,
            keep_exif: true,
            keep_xmp: true,
            keep_comments: true,
            threads: 0,
            grayscale: false,
            convert_rgb: false,
        }
    }
}

impl OptimizeConfig {
    fn to_raw(&self, scans: &[ffi::Scan]) -> ffi::OptimizeConfig {
        let num_scans = i32::try_from(scans.len()).unwrap_or(0);
        ffi::OptimizeConfig {
            progressive_search: i32::from(self.progressive_search),
            progressive_level: i32::from(self.progressive_level),
            scans: scans.as_ptr(),
            num_scans,
            optimize_huffman: i32::from(self.optimize_huffman),
            restart_interval: i32::from(self.restart_interval),
            keep_icc: i32::from(self.keep_icc),
            keep_exif: i32::from(self.keep_exif),
            keep_xmp: i32::from(self.keep_xmp),
            keep_comments: i32::from(self.keep_comments),
            threads: i32::try_from(self.threads).unwrap_or(i32::MAX),
            grayscale: i32::from(self.grayscale),
            convert_rgb: i32::from(self.convert_rgb),
        }
    }
}

/// Optimizes a JPEG with the given settings.
///
/// The quantized coefficients are copied, so decoding the result yields the
/// same pixels; only the Huffman tables, the scan script and the markers of
/// the output change. With `convert_rgb`, RGB JPEGs are decoded and re-encoded
/// as YCbCr, which changes pixels and may produce a larger file.
///
/// # Errors
///
/// Returns [`JpegError::InvalidInput`] for data that is not a JPEG, and
/// [`JpegError::Jpegli`] when jpegli cannot read the file (arithmetic-coded,
/// 12-bit or CMYK JPEGs) or when it ends before its EOI marker.
pub fn optimize_jpeg(data: &[u8], config: &OptimizeConfig) -> Result<Vec<u8>, JpegError> {
    let scans: Vec<ffi::Scan> = config
        .scans
        .as_ref()
        .map(|script| script.iter().map(Scan::to_ffi).collect())
        .unwrap_or_default();
    let raw = config.to_raw(&scans);
    ffi::optimize(data, &raw)
}
