//! Options and validated encoder for jhm17 JPEG encoding.
//!
//! The defaults follow the encoder guide: quality 90 with the optimized
//! progressive script, the improved detection model tables and rate-distortion
//! optimized quantization left on.

use jhm17::{
    ChromaSubsamplingMethod, Encoder, PixelDensity, PixelDensityUnit, Polish, ProgressiveMode,
    QuantizationTableType, SamplePrecision, SamplingFactor,
};

use crate::jhm17::formats::Jhm17Format;
use crate::pixels::{SampleType, check_sample_count};
use crate::{Error, Result};

/// Largest dimension accepted by jhm17.
pub const MAX_DIMENSION: usize = 65_535;
/// Largest ICC profile jhm17 accepts.
pub const MAX_ICC_PROFILE: usize = 16_707_345;
/// Largest Exif payload jhm17 accepts; the encoder adds the Exif header itself.
pub const MAX_EXIF: usize = 65_528;
/// Largest APP segment payload jhm17 accepts.
pub const MAX_APP_SEGMENT: usize = 65_534;

/// Chroma subsampling for jhm17.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jhm17Subsampling {
    S444,
    S440,
    S422,
    S420,
    S411,
    S410,
}

impl Jhm17Subsampling {
    fn factor(self) -> SamplingFactor {
        match self {
            Self::S444 => SamplingFactor::F_1_1,
            Self::S440 => SamplingFactor::F_1_2,
            Self::S422 => SamplingFactor::F_2_1,
            Self::S420 => SamplingFactor::F_2_2,
            Self::S411 => SamplingFactor::F_4_1,
            Self::S410 => SamplingFactor::F_4_2,
        }
    }
}

/// How a chroma block is reduced to one sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jhm17SubsamplingMethod {
    Average,
    Nearest,
}

impl Jhm17SubsamplingMethod {
    fn method(self) -> ChromaSubsamplingMethod {
        match self {
            Self::Average => ChromaSubsamplingMethod::Average,
            Self::Nearest => ChromaSubsamplingMethod::Nearest,
        }
    }
}

/// Precision of the RGB to YCbCr conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jhm17SamplePrecision {
    Integer,
    Luma,
    All,
}

impl Jhm17SamplePrecision {
    fn precision(self) -> SamplePrecision {
        match self {
            Self::Integer => SamplePrecision::Integer,
            Self::Luma => SamplePrecision::Luma,
            Self::All => SamplePrecision::All,
        }
    }
}

/// Quantization table presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jhm17QuantizationTable {
    Default,
    Flat,
    MsSsim,
    PsnrHvs,
    ImageMagick,
    KleinSilversteinCarney,
    DentalXRays,
    VisualDetectionModel,
    ImprovedDetectionModel,
}

impl Jhm17QuantizationTable {
    fn table(self) -> QuantizationTableType {
        match self {
            Self::Default => QuantizationTableType::Default,
            Self::Flat => QuantizationTableType::Flat,
            Self::MsSsim => QuantizationTableType::CustomMsSsim,
            Self::PsnrHvs => QuantizationTableType::CustomPsnrHvs,
            Self::ImageMagick => QuantizationTableType::ImageMagick,
            Self::KleinSilversteinCarney => QuantizationTableType::KleinSilversteinCarney,
            Self::DentalXRays => QuantizationTableType::DentalXRays,
            Self::VisualDetectionModel => QuantizationTableType::VisualDetectionModel,
            Self::ImprovedDetectionModel => QuantizationTableType::ImprovedDetectionModel,
        }
    }
}

/// Progressive scan layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Jhm17Progressive {
    Off,
    Standard,
    #[default]
    Optimized,
    Spectral(u8),
}

impl Jhm17Progressive {
    fn mode(self) -> Option<ProgressiveMode> {
        match self {
            Self::Off => None,
            Self::Standard => Some(ProgressiveMode::Standard),
            Self::Optimized => Some(ProgressiveMode::Optimized),
            Self::Spectral(scans) => Some(ProgressiveMode::Spectral(scans)),
        }
    }
}

/// Decoder-feedback coefficient polish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jhm17Polish {
    Off,
    Greedy,
    Trellis,
    TrellisGreedy,
}

impl Jhm17Polish {
    fn polish(self) -> Polish {
        match self {
            Self::Off => Polish::Off,
            Self::Greedy => Polish::Greedy,
            Self::Trellis => Polish::Trellis,
            Self::TrellisGreedy => Polish::TrellisGreedy,
        }
    }
}

/// Unit of the JFIF density fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Jhm17DensityUnit {
    Aspect,
    #[default]
    Inch,
    Cm,
}

impl Jhm17DensityUnit {
    fn unit(self) -> PixelDensityUnit {
        match self {
            Self::Aspect => PixelDensityUnit::PixelAspectRatio,
            Self::Inch => PixelDensityUnit::Inches,
            Self::Cm => PixelDensityUnit::Centimeters,
        }
    }
}

/// Options for one jhm17 JPEG encode.
#[derive(Debug, Clone)]
pub struct Jhm17Options {
    pub format: Jhm17Format,
    pub quality: u8,
    pub chroma_subsampling: Option<Jhm17Subsampling>,
    pub chroma_subsampling_method: Option<Jhm17SubsamplingMethod>,
    pub sample_precision: Option<Jhm17SamplePrecision>,
    pub quantization_table: Option<Jhm17QuantizationTable>,
    pub quantization_table_chroma: Option<Jhm17QuantizationTable>,
    pub progressive: Jhm17Progressive,
    pub optimize_huffman: Option<bool>,
    pub arithmetic_coding: Option<bool>,
    pub restart_interval: Option<u16>,
    pub rdo: Option<bool>,
    pub polish: Option<Jhm17Polish>,
    pub auto_chroma_scale: Option<bool>,
    pub dpi: Option<(u16, u16)>,
    pub density_unit: Jhm17DensityUnit,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub app_segments: Option<Vec<(u8, Vec<u8>)>>,
}

impl Default for Jhm17Options {
    fn default() -> Self {
        Self {
            format: Jhm17Format::Rgb,
            quality: 90,
            chroma_subsampling: None,
            chroma_subsampling_method: None,
            sample_precision: None,
            quantization_table: None,
            quantization_table_chroma: None,
            progressive: Jhm17Progressive::Optimized,
            optimize_huffman: None,
            arithmetic_coding: None,
            restart_interval: None,
            rdo: None,
            polish: None,
            auto_chroma_scale: None,
            dpi: None,
            density_unit: Jhm17DensityUnit::Inch,
            icc_profile: None,
            exif: None,
            app_segments: None,
        }
    }
}

impl Jhm17Options {
    /// Creates default options for the given pixel format.
    #[must_use]
    pub fn new(format: Jhm17Format) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_format(mut self, format: Jhm17Format) -> Self {
        self.format = format;
        self
    }

    #[must_use]
    pub fn with_quality(mut self, quality: u8) -> Self {
        self.quality = quality;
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

/// Validated jhm17 JPEG encoder.
pub struct Jhm17Encoder {
    options: Jhm17Options,
}

impl Jhm17Encoder {
    /// Validates `options` and constructs a reusable encoder.
    pub fn new(options: Jhm17Options) -> Result<Self> {
        if !(1..=100).contains(&options.quality) {
            return Err(Error::invalid(format!(
                "option 'quality' must be in 1..=100, got {}",
                options.quality
            )));
        }
        if let Jhm17Progressive::Spectral(scans) = options.progressive
            && !(2..=64).contains(&scans)
        {
            return Err(Error::invalid(format!(
                "option 'progressive_scans' must be in 2..=64, got {scans}"
            )));
        }
        if let Some(mode) = options.polish
            && mode != Jhm17Polish::Off
        {
            if options.format != Jhm17Format::Rgb {
                return Err(Error::invalid(
                    "option 'polish' only applies to the \"rgb\" format",
                ));
            }
            if let Some(value) = options.chroma_subsampling
                && !matches!(value, Jhm17Subsampling::S444 | Jhm17Subsampling::S420)
            {
                return Err(Error::invalid(
                    "option 'polish' requires 4:4:4 or 4:2:0 chroma subsampling",
                ));
            }
        }
        if let Some(profile) = &options.icc_profile
            && profile.len() > MAX_ICC_PROFILE
        {
            return Err(Error::invalid(format!(
                "the ICC profile is {} bytes, jhm17 accepts at most {MAX_ICC_PROFILE}",
                profile.len()
            )));
        }
        if let Some(data) = &options.exif
            && data.len() > MAX_EXIF
        {
            return Err(Error::invalid(format!(
                "the Exif metadata is {} bytes, jhm17 accepts at most {MAX_EXIF}",
                data.len()
            )));
        }
        if let Some(segments) = &options.app_segments {
            for (number, data) in segments {
                if !(1..=15).contains(number) {
                    return Err(Error::invalid(format!(
                        "APP segment numbers must be in 1..=15, got {number}"
                    )));
                }
                if data.len() > MAX_APP_SEGMENT {
                    return Err(Error::invalid(format!(
                        "APP segment {number} is {} bytes, jhm17 accepts at most {MAX_APP_SEGMENT}",
                        data.len()
                    )));
                }
            }
        }
        Ok(Self { options })
    }

    /// Configured pixel format.
    #[must_use]
    pub const fn format(&self) -> Jhm17Format {
        self.options.format
    }

    /// Validates dimensions and returns the expected sample count.
    pub fn expected_samples(&self, width: usize, height: usize) -> Result<usize> {
        if width == 0 || height == 0 {
            return Err(Error::invalid("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(Error::invalid("image dimensions must not exceed 65535"));
        }
        width
            .checked_mul(height)
            .and_then(|samples| samples.checked_mul(self.options.format.channels()))
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    /// Encodes an interleaved 8-bit buffer into a JPEG.
    pub fn encode(&self, pixels: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U8.label())?;
        let width_u16 =
            u16::try_from(width).map_err(|_| Error::invalid("width does not fit into 16 bits"))?;
        let height_u16 = u16::try_from(height)
            .map_err(|_| Error::invalid("height does not fit into 16 bits"))?;
        self.encode_inner(pixels, width_u16, height_u16)
            .map_err(|error| Error::Jhm17(error.to_string()))
    }

    fn encode_inner(
        &self,
        pixels: &[u8],
        width: u16,
        height: u16,
    ) -> std::result::Result<Vec<u8>, jhm17::EncodingError> {
        let options = &self.options;
        let mut output: Vec<u8> = Vec::new();
        let mut encoder = Encoder::new(&mut output, options.quality);

        // "auto" follows the jpegli bridge's style: 4:2:0 while chroma
        // resolution is not the limiting factor, 4:4:4 above the crossover.
        // Measured on the sandbox photograph, 4:2:0 stays within +0.13
        // butteraugli of 4:4:4 up to q98 (and beats Pillow's q98 at the same
        // SSIMULACRA2), so only the top two qualities keep 4:4:4.
        let subsampling = options.chroma_subsampling.or_else(|| {
            (options.format.channels() >= 3).then_some({
                if options.quality <= 98 {
                    Jhm17Subsampling::S420
                } else {
                    Jhm17Subsampling::S444
                }
            })
        });
        if let Some(value) = subsampling {
            encoder.set_sampling_factor(value.factor());
        }
        if let Some(value) = options.chroma_subsampling_method {
            encoder.set_chroma_subsampling_method(value.method());
        }
        if let Some(value) = options.sample_precision {
            encoder.set_sample_precision(value.precision());
        }
        // The default tables follow the measured crossover: improved
        // detection tables keep the quality anchor up to q97, and q98+
        // switches to psnr_hvs, which is about 10% smaller at the same
        // SSIMULACRA2 in that range.
        let luma = options
            .quantization_table
            .unwrap_or(if options.quality >= 98 {
                Jhm17QuantizationTable::PsnrHvs
            } else {
                Jhm17QuantizationTable::ImprovedDetectionModel
            });
        let chroma = options.quantization_table_chroma.unwrap_or(luma);
        encoder.set_quantization_tables(luma.table(), chroma.table());
        encoder.set_progressive_mode(options.progressive.mode());
        if let Some(value) = options.optimize_huffman {
            encoder.set_optimized_huffman_tables(value);
        }
        if let Some(value) = options.arithmetic_coding {
            encoder.set_arithmetic_coding(value);
        }
        if let Some(value) = options.restart_interval {
            encoder.set_restart_interval(value);
        }
        if options.rdo == Some(false) {
            encoder.set_rdo(None);
        }
        if let Some(value) = options.polish {
            encoder.set_polish(value.polish());
        }
        if let Some(value) = options.auto_chroma_scale {
            encoder.set_auto_chroma_scale(value);
        }
        if let Some(density) = options.dpi {
            encoder.set_density(PixelDensity {
                density,
                unit: options.density_unit.unit(),
            });
        }
        if let Some(profile) = &options.icc_profile {
            encoder.add_icc_profile(profile)?;
        }
        if let Some(data) = &options.exif {
            encoder.add_exif_metadata(data)?;
        }
        if let Some(segments) = &options.app_segments {
            for (number, data) in segments {
                encoder.add_app_segment(*number, data.clone())?;
            }
        }

        encoder.encode(pixels, width, height, options.format.color_type())?;
        Ok(output)
    }
}
