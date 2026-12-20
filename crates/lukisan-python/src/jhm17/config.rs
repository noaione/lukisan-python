//! Parsed options for one jhm17 encode.
//!
//! The defaults follow the encoder guide: quality 90 with the optimized
//! progressive script, the improved detection model tables and rate-distortion
//! optimized quantization left on.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use jhm17::{
    ChromaSubsamplingMethod, Encoder, PixelDensity, PixelDensityUnit, Polish, ProgressiveMode,
    QuantizationTableType, SamplePrecision, SamplingFactor,
};

/// Extra APP segments as (segment number, payload) pairs.
type AppSegments = Vec<(u8, Vec<u8>)>;

use crate::jhm17::formats::{Jhm17Format, jhm17_format};
use crate::options;

/// Largest ICC profile jhm17 accepts.
const MAX_ICC_PROFILE: usize = 16_707_345;
/// Largest Exif payload jhm17 accepts; the encoder adds the Exif header itself.
const MAX_EXIF: usize = 65_528;
/// Largest APP segment payload jhm17 accepts.
const MAX_APP_SEGMENT: usize = 65_534;

pub(crate) const JHM17_KEYS: &[&str] = &[
    "format",
    "quality",
    "chroma_subsampling",
    "chroma_subsampling_method",
    "sample_precision",
    "quantization_table",
    "quantization_table_chroma",
    "progressive",
    "progressive_scans",
    "optimize_huffman",
    "arithmetic_coding",
    "restart_interval",
    "rdo",
    "polish",
    "auto_chroma_scale",
    "dpi",
    "density_unit",
    "icc_profile",
    "exif",
    "app_segments",
];

/// Chroma subsampling, with auto meaning "let the encoder decide".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subsampling {
    S444,
    S440,
    S422,
    S420,
    S411,
    S410,
}

const SUBSAMPLING_CHOICES: &[(&str, Option<Subsampling>)] = &[
    ("auto", None),
    ("444", Some(Subsampling::S444)),
    ("440", Some(Subsampling::S440)),
    ("422", Some(Subsampling::S422)),
    ("420", Some(Subsampling::S420)),
    ("411", Some(Subsampling::S411)),
    ("410", Some(Subsampling::S410)),
];

impl Subsampling {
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

/// Quantization table presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Table {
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

const TABLE_CHOICES: &[(&str, Table)] = &[
    ("default", Table::Default),
    ("flat", Table::Flat),
    ("ms_ssim", Table::MsSsim),
    ("psnr_hvs", Table::PsnrHvs),
    ("imagemagick", Table::ImageMagick),
    ("klein_silverstein_carney", Table::KleinSilversteinCarney),
    ("dental_xrays", Table::DentalXRays),
    ("visual_detection_model", Table::VisualDetectionModel),
    ("improved_detection_model", Table::ImprovedDetectionModel),
];

impl Table {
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progressive {
    Off,
    Standard,
    Optimized,
    Spectral(u8),
}

impl Progressive {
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
enum PolishMode {
    Off,
    Greedy,
    Trellis,
    TrellisGreedy,
}

const POLISH_CHOICES: &[(&str, PolishMode)] = &[
    ("off", PolishMode::Off),
    ("greedy", PolishMode::Greedy),
    ("trellis", PolishMode::Trellis),
    ("trellis_greedy", PolishMode::TrellisGreedy),
];

impl PolishMode {
    fn polish(self) -> Polish {
        match self {
            Self::Off => Polish::Off,
            Self::Greedy => Polish::Greedy,
            Self::Trellis => Polish::Trellis,
            Self::TrellisGreedy => Polish::TrellisGreedy,
        }
    }
}

/// Precision of the RGB to YCbCr conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Precision {
    Integer,
    Luma,
    All,
}

const PRECISION_CHOICES: &[(&str, Precision)] = &[
    ("integer", Precision::Integer),
    ("luma", Precision::Luma),
    ("all", Precision::All),
];

impl Precision {
    fn precision(self) -> SamplePrecision {
        match self {
            Self::Integer => SamplePrecision::Integer,
            Self::Luma => SamplePrecision::Luma,
            Self::All => SamplePrecision::All,
        }
    }
}

/// How a chroma block is reduced to one sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SubsamplingMethod {
    Average,
    Nearest,
}

const METHOD_CHOICES: &[(&str, SubsamplingMethod)] = &[
    ("average", SubsamplingMethod::Average),
    ("nearest", SubsamplingMethod::Nearest),
];

impl SubsamplingMethod {
    fn method(self) -> ChromaSubsamplingMethod {
        match self {
            Self::Average => ChromaSubsamplingMethod::Average,
            Self::Nearest => ChromaSubsamplingMethod::Nearest,
        }
    }
}

/// Unit of the JFIF density fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DensityUnit {
    Aspect,
    Inch,
    Cm,
}

const DENSITY_UNIT_CHOICES: &[(&str, DensityUnit)] = &[
    ("aspect", DensityUnit::Aspect),
    ("inch", DensityUnit::Inch),
    ("cm", DensityUnit::Cm),
];

impl DensityUnit {
    fn unit(self) -> PixelDensityUnit {
        match self {
            Self::Aspect => PixelDensityUnit::PixelAspectRatio,
            Self::Inch => PixelDensityUnit::Inches,
            Self::Cm => PixelDensityUnit::Centimeters,
        }
    }
}

pub(crate) struct Jhm17Settings {
    pub(crate) format: Jhm17Format,
    pub(crate) quality: u8,
    subsampling: Option<Subsampling>,
    subsampling_method: Option<SubsamplingMethod>,
    precision: Option<Precision>,
    quantization_table: Option<Table>,
    quantization_table_chroma: Option<Table>,
    progressive: Progressive,
    optimize_huffman: Option<bool>,
    arithmetic_coding: Option<bool>,
    restart_interval: Option<u16>,
    rdo: Option<bool>,
    polish: Option<PolishMode>,
    auto_chroma_scale: Option<bool>,
    dpi: Option<(u16, u16)>,
    density_unit: DensityUnit,
    icc_profile: Option<Vec<u8>>,
    exif: Option<Vec<u8>>,
    app_segments: Option<AppSegments>,
}

impl Jhm17Settings {
    pub(crate) fn parse(
        options_dict: &Bound<'_, PyDict>,
        _width: usize,
        _height: usize,
    ) -> PyResult<Self> {
        options::check_unknown(options_dict, JHM17_KEYS, "jhm17")?;
        let format = jhm17_format(options_dict)?;

        let quality = options::u8_opt(options_dict, "quality")?.unwrap_or(90);
        if !(1..=100).contains(&quality) {
            return Err(PyValueError::new_err(format!(
                "option 'quality' must be in 1..=100, got {quality}"
            )));
        }

        let subsampling =
            options::str_choice_opt(options_dict, "chroma_subsampling", SUBSAMPLING_CHOICES)?
                .flatten();
        let subsampling_method =
            options::str_choice_opt(options_dict, "chroma_subsampling_method", METHOD_CHOICES)?;
        let precision =
            options::str_choice_opt(options_dict, "sample_precision", PRECISION_CHOICES)?;
        let quantization_table =
            options::str_choice_opt(options_dict, "quantization_table", TABLE_CHOICES)?;
        let quantization_table_chroma =
            options::str_choice_opt(options_dict, "quantization_table_chroma", TABLE_CHOICES)?;

        let scans = options::u8_opt(options_dict, "progressive_scans")?;
        if let Some(value) = scans
            && !(2..=64).contains(&value)
        {
            return Err(PyValueError::new_err(format!(
                "option 'progressive_scans' must be in 2..=64, got {value}"
            )));
        }
        let progressive = parse_progressive(options_dict, scans)?;

        let polish = options::str_choice_opt(options_dict, "polish", POLISH_CHOICES)?;
        if let Some(mode) = polish
            && mode != PolishMode::Off
        {
            if format != Jhm17Format::Rgb {
                return Err(PyValueError::new_err(
                    "option 'polish' only applies to the \"rgb\" format",
                ));
            }
            if let Some(value) = subsampling
                && !matches!(value, Subsampling::S444 | Subsampling::S420)
            {
                return Err(PyValueError::new_err(
                    "option 'polish' requires 4:4:4 or 4:2:0 chroma subsampling",
                ));
            }
        }

        let optimize_huffman = options::bool_opt(options_dict, "optimize_huffman")?;
        let arithmetic_coding = options::bool_opt(options_dict, "arithmetic_coding")?;
        let restart_interval = options::u16_opt(options_dict, "restart_interval")?;
        let rdo = options::bool_opt(options_dict, "rdo")?;
        let auto_chroma_scale = options::bool_opt(options_dict, "auto_chroma_scale")?;
        let dpi = options::u16_pair_opt(options_dict, "dpi")?;
        let density_unit =
            options::str_choice_opt(options_dict, "density_unit", DENSITY_UNIT_CHOICES)?
                .unwrap_or(DensityUnit::Inch);

        let icc_profile = options::bytes_opt(options_dict, "icc_profile")?;
        if let Some(profile) = &icc_profile
            && profile.len() > MAX_ICC_PROFILE
        {
            return Err(PyValueError::new_err(format!(
                "the ICC profile is {} bytes, jhm17 accepts at most {MAX_ICC_PROFILE}",
                profile.len()
            )));
        }
        let exif = options::bytes_opt(options_dict, "exif")?;
        if let Some(data) = &exif
            && data.len() > MAX_EXIF
        {
            return Err(PyValueError::new_err(format!(
                "the Exif metadata is {} bytes, jhm17 accepts at most {MAX_EXIF}",
                data.len()
            )));
        }
        let app_segments = app_segments(options_dict)?;

        Ok(Self {
            format,
            quality,
            subsampling,
            subsampling_method,
            precision,
            quantization_table,
            quantization_table_chroma,
            progressive,
            optimize_huffman,
            arithmetic_coding,
            restart_interval,
            rdo,
            polish,
            auto_chroma_scale,
            dpi,
            density_unit,
            icc_profile,
            exif,
            app_segments,
        })
    }

    /// Applies the options and encodes one interleaved buffer.
    pub(crate) fn encode(
        &self,
        pixels: &[u8],
        width: u16,
        height: u16,
    ) -> Result<Vec<u8>, jhm17::EncodingError> {
        let mut output: Vec<u8> = Vec::new();
        let mut encoder = Encoder::new(&mut output, self.quality);

        // "auto" follows the jpegli bridge's style: 4:2:0 while chroma
        // resolution is not the limiting factor, 4:4:4 above the crossover.
        // Measured on the sandbox photograph, 4:2:0 stays within +0.13
        // butteraugli of 4:4:4 up to q98 (and beats Pillow's q98 at the same
        // SSIMULACRA2), so only the top two qualities keep 4:4:4.
        let subsampling = self.subsampling.or_else(|| {
            (self.format.channels() >= 3).then_some({
                if self.quality <= 98 {
                    Subsampling::S420
                } else {
                    Subsampling::S444
                }
            })
        });
        if let Some(value) = subsampling {
            encoder.set_sampling_factor(value.factor());
        }
        if let Some(value) = self.subsampling_method {
            encoder.set_chroma_subsampling_method(value.method());
        }
        if let Some(value) = self.precision {
            encoder.set_sample_precision(value.precision());
        }
        // The default tables follow the measured crossover: improved
        // detection tables keep the quality anchor up to q97, and q98+
        // switches to psnr_hvs, which is about 10% smaller at the same
        // SSIMULACRA2 in that range.
        let luma = self.quantization_table.unwrap_or(if self.quality >= 98 {
            Table::PsnrHvs
        } else {
            Table::ImprovedDetectionModel
        });
        let chroma = self.quantization_table_chroma.unwrap_or(luma);
        encoder.set_quantization_tables(luma.table(), chroma.table());
        encoder.set_progressive_mode(self.progressive.mode());
        if let Some(value) = self.optimize_huffman {
            encoder.set_optimized_huffman_tables(value);
        }
        if let Some(value) = self.arithmetic_coding {
            encoder.set_arithmetic_coding(value);
        }
        if let Some(value) = self.restart_interval {
            encoder.set_restart_interval(value);
        }
        if self.rdo == Some(false) {
            encoder.set_rdo(None);
        }
        if let Some(value) = self.polish {
            encoder.set_polish(value.polish());
        }
        if let Some(value) = self.auto_chroma_scale {
            encoder.set_auto_chroma_scale(value);
        }
        if let Some(density) = self.dpi {
            encoder.set_density(PixelDensity {
                density,
                unit: self.density_unit.unit(),
            });
        }
        if let Some(profile) = &self.icc_profile {
            encoder.add_icc_profile(profile)?;
        }
        if let Some(data) = &self.exif {
            encoder.add_exif_metadata(data)?;
        }
        if let Some(segments) = &self.app_segments {
            for (number, data) in segments {
                encoder.add_app_segment(*number, data.clone())?;
            }
        }

        encoder.encode(pixels, width, height, self.format.color_type())?;
        Ok(output)
    }
}

/// Parses the progressive layout; spectral takes its scan count from
/// progressive_scans, and a bare progressive_scans implies spectral.
fn parse_progressive(options_dict: &Bound<'_, PyDict>, scans: Option<u8>) -> PyResult<Progressive> {
    let value = options::str_opt(options_dict, "progressive")?;
    let normalized = value.as_deref().map(options::normalize);
    match normalized.as_deref() {
        None => Ok(match scans {
            Some(scans) => Progressive::Spectral(scans),
            None => Progressive::Optimized,
        }),
        Some("off") => {
            reject_scans(scans)?;
            Ok(Progressive::Off)
        }
        Some("standard") => {
            reject_scans(scans)?;
            Ok(Progressive::Standard)
        }
        Some("optimized") => {
            reject_scans(scans)?;
            Ok(Progressive::Optimized)
        }
        Some("spectral") => match scans {
            Some(scans) => Ok(Progressive::Spectral(scans)),
            None => Err(PyValueError::new_err(
                "option 'progressive' is \"spectral\" but 'progressive_scans' is missing",
            )),
        },
        Some(_) => Err(PyValueError::new_err(format!(
            "invalid value '{}' for option 'progressive'; expected one of: off, standard, optimized, spectral",
            value.as_deref().unwrap_or_default()
        ))),
    }
}

fn reject_scans(scans: Option<u8>) -> PyResult<()> {
    match scans {
        Some(_) => Err(PyValueError::new_err(
            "option 'progressive_scans' is only valid with progressive=\"spectral\"",
        )),
        None => Ok(()),
    }
}

/// Reads the (segment number, payload) APP segment list.
fn app_segments(options_dict: &Bound<'_, PyDict>) -> PyResult<Option<AppSegments>> {
    let Some(value) = options::get(options_dict, "app_segments")? else {
        return Ok(None);
    };
    let segments = value.extract::<Vec<(u8, Vec<u8>)>>().map_err(|_| {
        PyValueError::new_err(
            "option 'app_segments' must be a list of (segment_number, bytes) pairs",
        )
    })?;
    for (number, data) in &segments {
        if !(1..=15).contains(number) {
            return Err(PyValueError::new_err(format!(
                "APP segment numbers must be in 1..=15, got {number}"
            )));
        }
        if data.len() > MAX_APP_SEGMENT {
            return Err(PyValueError::new_err(format!(
                "APP segment {number} is {} bytes, jhm17 accepts at most {MAX_APP_SEGMENT}",
                data.len()
            )));
        }
    }
    Ok(Some(segments))
}
