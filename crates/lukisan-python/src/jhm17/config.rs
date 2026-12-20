//! Dict parsing helpers for jhm17 options delegated to `lukisan::jhm17`.

use lukisan::jhm17::{
    Jhm17DensityUnit, Jhm17Encoder, Jhm17Format, Jhm17Options, Jhm17Polish, Jhm17Progressive,
    Jhm17QuantizationTable, Jhm17SamplePrecision, Jhm17Subsampling, Jhm17SubsamplingMethod,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors;
use crate::options;

const JHM17_KEYS: &[&str] = &[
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

const JHM17_FORMAT_CHOICES: &[(&str, Jhm17Format)] = &[
    ("gray", Jhm17Format::Gray),
    ("rgb", Jhm17Format::Rgb),
    ("rgba", Jhm17Format::Rgba),
    ("bgr", Jhm17Format::Bgr),
    ("bgra", Jhm17Format::Bgra),
    ("ycbcr", Jhm17Format::Ycbcr),
    ("cmyk", Jhm17Format::Cmyk),
    ("cmyk_as_ycck", Jhm17Format::CmykAsYcck),
    ("ycck", Jhm17Format::Ycck),
];

const SUBSAMPLING_CHOICES: &[(&str, Option<Jhm17Subsampling>)] = &[
    ("auto", None),
    ("444", Some(Jhm17Subsampling::S444)),
    ("440", Some(Jhm17Subsampling::S440)),
    ("422", Some(Jhm17Subsampling::S422)),
    ("420", Some(Jhm17Subsampling::S420)),
    ("411", Some(Jhm17Subsampling::S411)),
    ("410", Some(Jhm17Subsampling::S410)),
];

const METHOD_CHOICES: &[(&str, Jhm17SubsamplingMethod)] = &[
    ("average", Jhm17SubsamplingMethod::Average),
    ("nearest", Jhm17SubsamplingMethod::Nearest),
];

const PRECISION_CHOICES: &[(&str, Jhm17SamplePrecision)] = &[
    ("integer", Jhm17SamplePrecision::Integer),
    ("luma", Jhm17SamplePrecision::Luma),
    ("all", Jhm17SamplePrecision::All),
];

const TABLE_CHOICES: &[(&str, Jhm17QuantizationTable)] = &[
    ("default", Jhm17QuantizationTable::Default),
    ("flat", Jhm17QuantizationTable::Flat),
    ("ms_ssim", Jhm17QuantizationTable::MsSsim),
    ("psnr_hvs", Jhm17QuantizationTable::PsnrHvs),
    ("imagemagick", Jhm17QuantizationTable::ImageMagick),
    (
        "klein_silverstein_carney",
        Jhm17QuantizationTable::KleinSilversteinCarney,
    ),
    ("dental_xrays", Jhm17QuantizationTable::DentalXRays),
    (
        "visual_detection_model",
        Jhm17QuantizationTable::VisualDetectionModel,
    ),
    (
        "improved_detection_model",
        Jhm17QuantizationTable::ImprovedDetectionModel,
    ),
];

const POLISH_CHOICES: &[(&str, Jhm17Polish)] = &[
    ("off", Jhm17Polish::Off),
    ("greedy", Jhm17Polish::Greedy),
    ("trellis", Jhm17Polish::Trellis),
    ("trellis_greedy", Jhm17Polish::TrellisGreedy),
];

const DENSITY_UNIT_CHOICES: &[(&str, Jhm17DensityUnit)] = &[
    ("aspect", Jhm17DensityUnit::Aspect),
    ("inch", Jhm17DensityUnit::Inch),
    ("cm", Jhm17DensityUnit::Cm),
];

fn parse_progressive(
    options_dict: &Bound<'_, PyDict>,
    scans: Option<u8>,
) -> PyResult<Jhm17Progressive> {
    let value = options::str_opt(options_dict, "progressive")?;
    let normalized = value.as_deref().map(options::normalize);
    let reject_scans = |scans: Option<u8>| -> PyResult<()> {
        if scans.is_some() {
            return Err(PyValueError::new_err(
                "option 'progressive_scans' is only valid with progressive=\"spectral\"",
            ));
        }
        Ok(())
    };
    match normalized.as_deref() {
        None => Ok(match scans {
            Some(scans) => Jhm17Progressive::Spectral(scans),
            None => Jhm17Progressive::Optimized,
        }),
        Some("off") => {
            reject_scans(scans)?;
            Ok(Jhm17Progressive::Off)
        }
        Some("standard") => {
            reject_scans(scans)?;
            Ok(Jhm17Progressive::Standard)
        }
        Some("optimized") => {
            reject_scans(scans)?;
            Ok(Jhm17Progressive::Optimized)
        }
        Some("spectral") => match scans {
            Some(scans) => Ok(Jhm17Progressive::Spectral(scans)),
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

pub(crate) fn parse_encoder(
    py: Python<'_>,
    options_dict: &Bound<'_, PyDict>,
) -> PyResult<Jhm17Encoder> {
    options::check_unknown(options_dict, JHM17_KEYS, "jhm17")?;
    let format = options::str_choice_opt(options_dict, "format", JHM17_FORMAT_CHOICES)?
        .unwrap_or(Jhm17Format::Rgb);
    let scans = options::u8_opt(options_dict, "progressive_scans")?;
    let progressive = parse_progressive(options_dict, scans)?;
    let app_segments = match options::get(options_dict, "app_segments")? {
        Some(value) => Some(value.extract::<Vec<(u8, Vec<u8>)>>().map_err(|_| {
            PyValueError::new_err(
                "option 'app_segments' must be a list of (segment_number, bytes) pairs",
            )
        })?),
        None => None,
    };

    let opts = Jhm17Options {
        format,
        quality: options::u8_opt(options_dict, "quality")?.unwrap_or(90),
        chroma_subsampling: options::str_choice_opt(
            options_dict,
            "chroma_subsampling",
            SUBSAMPLING_CHOICES,
        )?
        .flatten(),
        chroma_subsampling_method: options::str_choice_opt(
            options_dict,
            "chroma_subsampling_method",
            METHOD_CHOICES,
        )?,
        sample_precision: options::str_choice_opt(
            options_dict,
            "sample_precision",
            PRECISION_CHOICES,
        )?,
        quantization_table: options::str_choice_opt(
            options_dict,
            "quantization_table",
            TABLE_CHOICES,
        )?,
        quantization_table_chroma: options::str_choice_opt(
            options_dict,
            "quantization_table_chroma",
            TABLE_CHOICES,
        )?,
        progressive,
        optimize_huffman: options::bool_opt(options_dict, "optimize_huffman")?,
        arithmetic_coding: options::bool_opt(options_dict, "arithmetic_coding")?,
        restart_interval: options::u16_opt(options_dict, "restart_interval")?,
        rdo: options::bool_opt(options_dict, "rdo")?,
        polish: options::str_choice_opt(options_dict, "polish", POLISH_CHOICES)?,
        auto_chroma_scale: options::bool_opt(options_dict, "auto_chroma_scale")?,
        dpi: options::u16_pair_opt(options_dict, "dpi")?,
        density_unit: options::str_choice_opt(options_dict, "density_unit", DENSITY_UNIT_CHOICES)?
            .unwrap_or(Jhm17DensityUnit::Inch),
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        exif: options::bytes_opt(options_dict, "exif")?,
        app_segments,
    };

    Jhm17Encoder::new(opts).map_err(|error| errors::map_error(py, error))
}
