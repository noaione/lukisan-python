//! Parsed options for one JPEG encode.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use jpegli_bridge::{EncodeOutput, JpegConfig, JpegError, Subsampling, quant_presets};

use crate::jpegli::formats::{JpegFormat, jpeg_format};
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

pub(crate) const SUBSAMPLING_CHOICES: &[(&str, Subsampling)] = &[
    ("auto", Subsampling::Auto),
    ("444", Subsampling::S444),
    ("440", Subsampling::S440),
    ("422", Subsampling::S422),
    ("420", Subsampling::S420),
];

const DENSITY_UNIT_CHOICES: &[(&str, u8)] = &[("aspect", 0), ("inch", 1), ("cm", 2)];

pub(crate) struct JpegSettings {
    pub(crate) format: JpegFormat,
    pub(crate) config: JpegConfig,
}

impl JpegSettings {
    pub(crate) fn parse(
        options_dict: &Bound<'_, PyDict>,
        width: usize,
        height: usize,
    ) -> PyResult<Self> {
        options::check_unknown(options_dict, JPEG_KEYS, "jpegli")?;
        let format = jpeg_format(options_dict)?;

        let width = u32::try_from(width)
            .map_err(|_| PyValueError::new_err("width does not fit into 32 bits"))?;
        let height = u32::try_from(height)
            .map_err(|_| PyValueError::new_err("height does not fit into 32 bits"))?;
        let mut config = JpegConfig::new(width, height);
        config.color_space = format.color_space();

        config.quality = options::u8_opt(options_dict, "quality")?;
        config.distance = options::f32_opt(options_dict, "distance")?;
        config.target_size = options::usize_opt(options_dict, "target_size")?;
        config.psnr_target = options::f32_opt(options_dict, "psnr_target")?;
        if let Some(value) = options::f32_opt(options_dict, "psnr_tolerance")? {
            config.psnr_tolerance = value;
        }
        if let Some(value) = options::f32_opt(options_dict, "psnr_min_distance")? {
            config.psnr_min_distance = value;
        }
        if let Some(value) = options::f32_opt(options_dict, "psnr_max_distance")? {
            config.psnr_max_distance = value;
        }

        if let Some(value) =
            options::str_choice_opt(options_dict, "chroma_subsampling", SUBSAMPLING_CHOICES)?
        {
            config.subsampling = value;
        }
        if let Some(value) = options::u8_opt(options_dict, "progressive_level")? {
            config.progressive_level = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "optimize_coding")? {
            config.optimize_coding = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "rgb")? {
            config.rgb = value;
        }
        config.yuv = options::bool_opt(options_dict, "yuv")?.unwrap_or(!config.rgb);
        if config.rgb && config.yuv {
            return Err(PyValueError::new_err("rgb and yuv cannot both be set"));
        }
        if let Some(value) = options::bool_opt(options_dict, "sharp_yuv")? {
            config.sharp_yuv = value;
        }
        config.aq_mode = options::u8_opt(options_dict, "aq_mode")?;
        config.aq_scale = options::f32_opt(options_dict, "aq_scale")?;
        config.visual_energy_correction =
            options::bool_opt(options_dict, "visual_energy_correction")?;
        config.energy_based_rdoq = options::bool_opt(options_dict, "energy_based_rdoq")?;
        if let Some(value) = options::bool_opt(options_dict, "wasserstein_quant")? {
            config.wasserstein_quant = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "std_quant")? {
            config.std_quant = value;
        }
        if let Some(value) = options::get(options_dict, "quant_table")? {
            config.quant_tables = Some(parse_quant_table(&value)?);
        }
        if let Some(value) = options::bool_opt(options_dict, "xyb")? {
            config.xyb = value;
        }
        config.color_shift_correction = options::f32_opt(options_dict, "color_shift_correction")?;
        if let Some(value) = options::u8_opt(options_dict, "smoothing_factor")? {
            config.smoothing_factor = value;
        }
        config.cicp_transfer_function = options::u8_opt(options_dict, "cicp_transfer_function")?;
        config.dpi = options::u16_pair_opt(options_dict, "dpi")?;
        config.density_unit =
            options::str_choice_opt(options_dict, "density_unit", DENSITY_UNIT_CHOICES)?;
        config.jfif = options::bool_opt(options_dict, "jfif")?;
        if let Some(value) = options::u16_opt(options_dict, "restart_interval")? {
            config.restart_interval = value;
        }
        config.icc_profile = options::bytes_opt(options_dict, "icc_profile")?;
        config.app_markers = options::bytes_opt(options_dict, "app_markers")?;

        if let Some(value) = options::get(options_dict, "scan_script")? {
            config.scan_script = Some(parse_scan_script(&value)?);
        }

        if let Some(value) = options::bool_opt(options_dict, "progressive_search")? {
            config.progressive_search = value;
        }
        if let Some(value) = options::usize_opt(options_dict, "threads")? {
            config.threads = value;
        }
        if config.progressive_search {
            if config.scan_script.is_some() {
                return Err(PyValueError::new_err(
                    "option 'progressive_search' cannot be combined with 'scan_script'",
                ));
            }
            if config.progressive_level == 0 {
                return Err(PyValueError::new_err(
                    "option 'progressive_search' needs progressive_level greater than 0",
                ));
            }
            if config.target_size.is_some() || config.psnr_target.is_some() {
                return Err(PyValueError::new_err(
                    "option 'progressive_search' cannot be combined with target_size or psnr_target",
                ));
            }
        }

        Ok(JpegSettings { format, config })
    }
}

/// Accepts a preset name or a `(luma, chroma)` pair of 64 natural-order entries.
fn parse_quant_table(value: &Bound<'_, PyAny>) -> PyResult<([u16; 64], [u16; 64])> {
    if let Ok(name) = value.extract::<String>() {
        let choices: Vec<_> = quant_presets()
            .map(|preset| (preset.name, preset))
            .collect();
        let preset = options::choice(&name, "quant_table", &choices)?;
        return Ok((*preset.luma, *preset.chroma));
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
    Ok((to_array(luma)?, to_array(chroma)?))
}

impl JpegSettings {
    /// Encodes an 8-bit buffer.
    pub(crate) fn encode_u8(&self, pixels: &[u8]) -> Result<EncodeOutput, JpegError> {
        self.config.encode_u8(pixels)
    }

    /// Encodes a 16-bit buffer.
    pub(crate) fn encode_u16(&self, pixels: &[u16]) -> Result<EncodeOutput, JpegError> {
        self.config.encode_u16(pixels)
    }

    /// Encodes a float buffer.
    pub(crate) fn encode_f32(&self, pixels: &[f32]) -> Result<EncodeOutput, JpegError> {
        self.config.encode_f32(pixels)
    }
}
