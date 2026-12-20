//! Dict parsing helpers for jpegli JPEG options.

use lukisan::jpegli::{
    DensityUnit, JPEG_FORMAT_NAMES, JpegEncoder, JpegFormat, JpegOptions, QuantTable, Subsampling,
    quant_presets,
};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors;
use crate::jpegli::parse_scan_script;
use crate::options;

const JPEG_KEYS: &[&str] = &[
    "format",
    "quality",
    "distance",
    "target_size",
    "psnr_target",
    "psnr_tolerance",
    "psnr_min_distance",
    "psnr_max_distance",
    "chroma_subsampling",
    "progressive_level",
    "optimize_coding",
    "rgb",
    "yuv",
    "sharp_yuv",
    "aq_mode",
    "aq_scale",
    "visual_energy_correction",
    "energy_based_rdoq",
    "wasserstein_quant",
    "std_quant",
    "quant_table",
    "xyb",
    "color_shift_correction",
    "smoothing_factor",
    "cicp_transfer_function",
    "dpi",
    "density_unit",
    "jfif",
    "restart_interval",
    "icc_profile",
    "app_markers",
    "scan_script",
    "progressive_search",
    "threads",
];

const SUBSAMPLING_CHOICES: &[(&str, Subsampling)] = &[
    ("auto", Subsampling::Auto),
    ("444", Subsampling::S444),
    ("440", Subsampling::S440),
    ("422", Subsampling::S422),
    ("420", Subsampling::S420),
];

const DENSITY_UNIT_CHOICES: &[(&str, DensityUnit)] = &[
    ("aspect", DensityUnit::Aspect),
    ("inch", DensityUnit::Inch),
    ("cm", DensityUnit::Cm),
];

fn parse_quant_table(value: &Bound<'_, PyAny>) -> PyResult<QuantTable> {
    if let Ok(name) = value.extract::<String>() {
        let choices: Vec<_> = quant_presets()
            .map(|preset| (preset.name, preset))
            .collect();
        let preset = options::choice(&name, "quant_table", &choices)?;
        return Ok(QuantTable::Preset(preset.name.to_string()));
    }
    let (luma, chroma) = value.extract::<(Vec<u16>, Vec<u16>)>().map_err(|_| {
        PyTypeError::new_err(
            "option 'quant_table' must be a preset name or a (luma, chroma) pair of integer lists",
        )
    })?;
    let to_array = |table: Vec<u16>| {
        <[u16; 64]>::try_from(table).map_err(|table| {
            PyValueError::new_err(format!(
                "option 'quant_table' tables need 64 entries, got {}",
                table.len()
            ))
        })
    };
    Ok(QuantTable::Custom(Box::new((
        to_array(luma)?,
        to_array(chroma)?,
    ))))
}

pub(crate) fn parse_encoder(
    py: Python<'_>,
    options_dict: &Bound<'_, PyDict>,
    width: usize,
    height: usize,
) -> PyResult<JpegEncoder> {
    options::check_unknown(options_dict, JPEG_KEYS, "jpegli")?;
    let format_name =
        options::str_opt(options_dict, "format")?.unwrap_or_else(|| "rgb".to_string());
    let format = JpegFormat::parse(&options::normalize(&format_name)).ok_or_else(|| {
        PyValueError::new_err(format!(
            "invalid value '{format_name}' for option 'format'; expected one of: {}",
            JPEG_FORMAT_NAMES.join(", ")
        ))
    })?;

    let quant_table = match options::get(options_dict, "quant_table")? {
        Some(value) => Some(parse_quant_table(&value)?),
        None => None,
    };
    let scan_script = match options::get(options_dict, "scan_script")? {
        Some(value) => Some(parse_scan_script(&value)?),
        None => None,
    };

    let opts = JpegOptions {
        format,
        quality: options::u8_opt(options_dict, "quality")?,
        distance: options::f32_opt(options_dict, "distance")?,
        target_size: options::usize_opt(options_dict, "target_size")?,
        psnr_target: options::f32_opt(options_dict, "psnr_target")?,
        psnr_tolerance: options::f32_opt(options_dict, "psnr_tolerance")?,
        psnr_min_distance: options::f32_opt(options_dict, "psnr_min_distance")?,
        psnr_max_distance: options::f32_opt(options_dict, "psnr_max_distance")?,
        chroma_subsampling: options::str_choice_opt(
            options_dict,
            "chroma_subsampling",
            SUBSAMPLING_CHOICES,
        )?,
        progressive_level: options::u8_opt(options_dict, "progressive_level")?,
        optimize_coding: options::bool_opt(options_dict, "optimize_coding")?,
        rgb: options::bool_opt(options_dict, "rgb")?,
        yuv: options::bool_opt(options_dict, "yuv")?,
        sharp_yuv: options::bool_opt(options_dict, "sharp_yuv")?,
        aq_mode: options::u8_opt(options_dict, "aq_mode")?,
        aq_scale: options::f32_opt(options_dict, "aq_scale")?,
        visual_energy_correction: options::bool_opt(options_dict, "visual_energy_correction")?,
        energy_based_rdoq: options::bool_opt(options_dict, "energy_based_rdoq")?,
        wasserstein_quant: options::bool_opt(options_dict, "wasserstein_quant")?,
        std_quant: options::bool_opt(options_dict, "std_quant")?,
        quant_table,
        xyb: options::bool_opt(options_dict, "xyb")?,
        color_shift_correction: options::f32_opt(options_dict, "color_shift_correction")?,
        smoothing_factor: options::u8_opt(options_dict, "smoothing_factor")?,
        cicp_transfer_function: options::u8_opt(options_dict, "cicp_transfer_function")?,
        dpi: options::u16_pair_opt(options_dict, "dpi")?,
        density_unit: options::str_choice_opt(options_dict, "density_unit", DENSITY_UNIT_CHOICES)?,
        jfif: options::bool_opt(options_dict, "jfif")?,
        restart_interval: options::u16_opt(options_dict, "restart_interval")?,
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        app_markers: options::bytes_opt(options_dict, "app_markers")?,
        scan_script,
        progressive_search: options::bool_opt(options_dict, "progressive_search")?,
        threads: options::usize_opt(options_dict, "threads")?,
    };

    JpegEncoder::new(opts, width, height).map_err(|error| errors::map_error(py, error))
}
