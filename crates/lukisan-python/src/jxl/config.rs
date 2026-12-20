//! Dict parsing helpers for JPEG XL options, delegated to `lukisan::jxl`.

use lukisan::jxl::{
    Arbiter, CodingTransform, ColorEncoding, DecodingSpeed, Grain, GroupOrder, InkConvention,
    JXL_FORMAT_NAMES, JxlEncoder, JxlFormat, JxlOptions, LossyModular, Orientation, Primaries,
    RenderingIntent, Speed, TransferFunction, WhitePoint,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors;
use crate::jxl::gain_map::parse_gain_map;
use crate::options;

pub(crate) const JXL_KEYS: &[&str] = &[
    "format",
    "distance",
    "quality",
    "lossless",
    "near_lossless",
    "speed",
    "progressive",
    "qprogressive_ac",
    "progressive_passes",
    "progressive_shifts",
    "progressive_dc",
    "progressive_dc_levels",
    "patches",
    "patch_epf",
    "glyph_templates",
    "splines",
    "edge_splines",
    "dots",
    "ink_layer",
    "vector_layers",
    "crop_frames",
    "upsampling",
    "function_fields",
    "function_fields_portable",
    "learned_rate",
    "lossy_modular",
    "modular_vertical_first",
    "group_order",
    "alpha_distance",
    "fill_invisible",
    "num_threads",
    "arbiter",
    "decoding_speed",
    "orientation",
    "color_space",
    "white_point",
    "primaries",
    "transfer_function",
    "rendering_intent",
    "icc_profile",
    "exif",
    "xmp",
    "brotli_metadata",
    "brotli_quality",
    "brotli_lgwin",
    "intensity_target",
    "min_nits",
    "relative_to_max_display",
    "linear_below",
    "coding_transform",
    "grain",
    "grain_multiplier",
    "grain_lut",
    "photon_noise_iso",
    "ink_convention",
    "gain_map",
];

pub(crate) const SPEED_CHOICES: &[(&str, Speed)] = &[
    ("ultra_fast", Speed::UltraFast),
    ("fastest", Speed::Fastest),
    ("fast", Speed::Fast),
    ("medium", Speed::Medium),
    ("medium_slow", Speed::MediumSlow),
    ("slow", Speed::Slow),
    ("extra_slow", Speed::ExtraSlow),
];

const LOSSY_MODULAR_CHOICES: &[(&str, LossyModular)] = &[
    ("off", LossyModular::Off),
    ("auto", LossyModular::Auto),
    ("force", LossyModular::Force),
];

const GROUP_ORDER_CHOICES: &[(&str, GroupOrder)] = &[
    ("scanline", GroupOrder::Scanline),
    ("center_first", GroupOrder::CenterFirst),
    ("diagonals", GroupOrder::Diagonals),
];

const ARBITER_CHOICES: &[(&str, Arbiter)] = &[
    ("ssimulacra2", Arbiter::Ssimulacra2),
    ("cvvdp", Arbiter::Cvvdp),
];

const DECODING_SPEED_CHOICES: &[(&str, DecodingSpeed)] = &[
    ("fastest", DecodingSpeed::Fastest),
    ("fast", DecodingSpeed::Fast),
    ("slow", DecodingSpeed::Slow),
];

const CODING_TRANSFORM_CHOICES: &[(&str, CodingTransform)] = &[
    ("xyb", CodingTransform::Xyb),
    ("ycbcr", CodingTransform::YCbCr),
    ("rgb", CodingTransform::Rgb),
];

pub(crate) const ORIENTATION_CHOICES: &[(&str, Orientation)] = &[
    ("normal", Orientation::Normal),
    ("flip_h", Orientation::FlipH),
    ("rotate_180", Orientation::Rotate180),
    ("flip_v", Orientation::FlipV),
    ("transpose", Orientation::Transpose),
    ("rotate_90", Orientation::Rotate90),
    ("transverse", Orientation::Transverse),
    ("rotate_270", Orientation::Rotate270),
];

pub(crate) const WHITE_POINT_CHOICES: &[(&str, WhitePoint)] = &[
    ("d65", WhitePoint::D65),
    ("custom", WhitePoint::Custom),
    ("e", WhitePoint::E),
    ("dci", WhitePoint::Dci),
];

pub(crate) const PRIMARIES_CHOICES: &[(&str, Primaries)] = &[
    ("reserved", Primaries::Reserved),
    ("bt709", Primaries::Bt709),
    ("unspecified", Primaries::Unspecified),
    ("bt470m", Primaries::Bt470M),
    ("bt470bg", Primaries::Bt470Bg),
    ("bt601", Primaries::Bt601),
    ("smpte240", Primaries::Smpte240),
    ("generic_film", Primaries::GenericFilm),
    ("bt2020", Primaries::Bt2020),
    ("xyz", Primaries::Xyz),
    ("smpte431", Primaries::Smpte431),
    ("smpte432", Primaries::Smpte432),
    ("ebu3213", Primaries::Ebu3213),
];

pub(crate) const TRANSFER_CHOICES: &[(&str, TransferFunction)] = &[
    ("reserved", TransferFunction::Reserved),
    ("bt709", TransferFunction::Bt709),
    ("unspecified", TransferFunction::Unspecified),
    ("bt470m", TransferFunction::Bt470M),
    ("bt470bg", TransferFunction::Bt470Bg),
    ("bt601", TransferFunction::Bt601),
    ("smpte240", TransferFunction::Smpte240),
    ("linear", TransferFunction::Linear),
    ("log100", TransferFunction::Log100),
    ("log100_sqrt10", TransferFunction::Log100sqrt10),
    ("iec61966", TransferFunction::Iec61966),
    ("bt1361", TransferFunction::Bt1361),
    ("srgb", TransferFunction::Srgb),
    ("bt2020_10bit", TransferFunction::Bt202010bit),
    ("bt2020_12bit", TransferFunction::Bt202012bit),
    ("smpte2084", TransferFunction::Smpte2084),
    ("smpte428", TransferFunction::Smpte428),
    ("hlg", TransferFunction::Hlg),
];

pub(crate) const INTENT_CHOICES: &[(&str, RenderingIntent)] = &[
    ("perceptual", RenderingIntent::Perceptual),
    ("relative", RenderingIntent::Relative),
    ("saturation", RenderingIntent::Saturation),
    ("absolute", RenderingIntent::Absolute),
];

pub(crate) const COLOR_ENCODING_CHOICES: &[(&str, ColorEncoding)] = &[
    ("srgb", ColorEncoding::srgb()),
    ("srgb_linear", ColorEncoding::srgb_linear()),
    ("display_p3", ColorEncoding::display_p3()),
    ("bt2020_pq", ColorEncoding::bt2020_pq()),
    ("bt2020_hlg", ColorEncoding::bt2020_hlg()),
];

const INK_CONVENTION_CHOICES: &[(&str, InkConvention)] = &[
    ("amount", InkConvention::Amount),
    ("inverted", InkConvention::Inverted),
];

pub(crate) fn parse_encoder(
    py: Python<'_>,
    options_dict: &Bound<'_, PyDict>,
) -> PyResult<JxlEncoder> {
    options::check_unknown(options_dict, JXL_KEYS, "jixel")?;
    let format_name =
        options::str_opt(options_dict, "format")?.unwrap_or_else(|| "rgb8".to_string());
    let format = JxlFormat::parse(&options::normalize(&format_name)).ok_or_else(|| {
        PyValueError::new_err(format!(
            "invalid value '{format_name}' for option 'format'; expected one of: {}",
            JXL_FORMAT_NAMES.join(", ")
        ))
    })?;

    let grain_lut = options::f32_list_opt(options_dict, "grain_lut")?;
    let photon_noise_iso = options::f32_opt(options_dict, "photon_noise_iso")?;
    let grain_multiplier = options::f32_opt(options_dict, "grain_multiplier")?.unwrap_or(1.0);
    let grain = if let Some(lut) = grain_lut {
        let array: [f32; 8] = lut
            .try_into()
            .map_err(|_| PyValueError::new_err("grain_lut must contain exactly 8 values"))?;
        Some(Grain::Lut(array))
    } else if let Some(iso) = photon_noise_iso {
        Some(Grain::PhotonIso(iso))
    } else if let Some(name) = options::str_opt(options_dict, "grain")? {
        let normalized = options::normalize(&name);
        Some(match normalized.as_str() {
            "off" => Grain::Off,
            "auto" => Grain::Auto,
            "measured" => Grain::Measured(grain_multiplier),
            other => {
                return Err(PyValueError::new_err(format!(
                    "invalid value '{other}' for option 'grain'; expected one of: off, auto, measured"
                )));
            }
        })
    } else {
        None
    };

    let gain_map = match options::get(options_dict, "gain_map")? {
        Some(object) => Some(parse_gain_map(py, &object)?),
        None => None,
    };

    let opts = JxlOptions {
        format,
        distance: options::f32_opt(options_dict, "distance")?,
        quality: options::f32_opt(options_dict, "quality")?,
        lossless: options::bool_opt(options_dict, "lossless")?,
        near_lossless: options::u16_opt(options_dict, "near_lossless")?,
        speed: options::str_choice_opt(options_dict, "speed", SPEED_CHOICES)?,
        progressive: options::bool_opt(options_dict, "progressive")?.unwrap_or(false),
        qprogressive_ac: options::bool_opt(options_dict, "qprogressive_ac")?,
        progressive_passes: options::u32_opt(options_dict, "progressive_passes")?,
        progressive_shifts: options::u32_list_opt(options_dict, "progressive_shifts")?,
        progressive_dc: options::bool_opt(options_dict, "progressive_dc")?,
        progressive_dc_levels: options::u32_opt(options_dict, "progressive_dc_levels")?,
        patches: options::bool_opt(options_dict, "patches")?,
        patch_epf: options::bool_opt(options_dict, "patch_epf")?,
        glyph_templates: options::bool_opt(options_dict, "glyph_templates")?,
        splines: options::bool_opt(options_dict, "splines")?,
        edge_splines: options::bool_opt(options_dict, "edge_splines")?,
        dots: options::bool_opt(options_dict, "dots")?,
        ink_layer: options::bool_opt(options_dict, "ink_layer")?,
        vector_layers: options::bool_opt(options_dict, "vector_layers")?,
        crop_frames: options::bool_opt(options_dict, "crop_frames")?,
        upsampling: options::bool_opt(options_dict, "upsampling")?,
        function_fields: options::bool_opt(options_dict, "function_fields")?,
        function_fields_portable: options::bool_opt(options_dict, "function_fields_portable")?,
        learned_rate: options::bool_opt(options_dict, "learned_rate")?,
        lossy_modular: options::str_choice_opt(
            options_dict,
            "lossy_modular",
            LOSSY_MODULAR_CHOICES,
        )?,
        modular_vertical_first: options::bool_opt(options_dict, "modular_vertical_first")?,
        group_order: options::str_choice_opt(options_dict, "group_order", GROUP_ORDER_CHOICES)?,
        alpha_distance: options::f32_opt(options_dict, "alpha_distance")?,
        fill_invisible: options::bool_opt(options_dict, "fill_invisible")?,
        num_threads: options::u32_opt(options_dict, "num_threads")?.map(|n| n as usize),
        arbiter: options::str_choice_opt(options_dict, "arbiter", ARBITER_CHOICES)?,
        decoding_speed: options::str_choice_opt(
            options_dict,
            "decoding_speed",
            DECODING_SPEED_CHOICES,
        )?,
        orientation: options::str_choice_opt(options_dict, "orientation", ORIENTATION_CHOICES)?,
        color_space: options::str_choice_opt(options_dict, "color_space", COLOR_ENCODING_CHOICES)?,
        white_point: options::str_choice_opt(options_dict, "white_point", WHITE_POINT_CHOICES)?,
        primaries: options::str_choice_opt(options_dict, "primaries", PRIMARIES_CHOICES)?,
        transfer_function: options::str_choice_opt(
            options_dict,
            "transfer_function",
            TRANSFER_CHOICES,
        )?,
        rendering_intent: options::str_choice_opt(
            options_dict,
            "rendering_intent",
            INTENT_CHOICES,
        )?,
        icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
        exif: options::bytes_opt(options_dict, "exif")?,
        xmp: options::bytes_opt(options_dict, "xmp")?,
        brotli_metadata: options::bool_opt(options_dict, "brotli_metadata")?.unwrap_or(false),
        brotli_quality: options::u8_opt(options_dict, "brotli_quality")?,
        brotli_lgwin: options::u8_opt(options_dict, "brotli_lgwin")?,
        intensity_target: options::f32_opt(options_dict, "intensity_target")?,
        min_nits: options::f32_opt(options_dict, "min_nits")?,
        relative_to_max_display: options::bool_opt(options_dict, "relative_to_max_display")?,
        linear_below: options::f32_opt(options_dict, "linear_below")?,
        coding_transform: options::str_choice_opt(
            options_dict,
            "coding_transform",
            CODING_TRANSFORM_CHOICES,
        )?,
        grain,
        ink_convention: options::str_choice_opt(
            options_dict,
            "ink_convention",
            INK_CONVENTION_CHOICES,
        )?,
        gain_map,
    };

    JxlEncoder::new(opts).map_err(|error| errors::map_error(py, error))
}
