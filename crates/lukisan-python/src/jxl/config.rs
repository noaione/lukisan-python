//! Parsed options for one JPEG XL encode.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use jixel::{
    Arbiter, CodingTransform, ColorEncoding, DecodingSpeed, EncodeConfig, Grain, GroupOrder,
    InkConvention, LossyModular, Orientation, Primaries, RenderingIntent, Speed, TransferFunction,
    WhitePoint,
};

use crate::jxl::brotli::BrotliCodec;
use crate::jxl::formats::{JxlFormat, jxl_format};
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

pub(crate) const LOSSY_MODULAR_CHOICES: &[(&str, LossyModular)] = &[
    ("off", LossyModular::Off),
    ("auto", LossyModular::Auto),
    ("force", LossyModular::Force),
];

pub(crate) const GROUP_ORDER_CHOICES: &[(&str, GroupOrder)] = &[
    ("scanline", GroupOrder::Scanline),
    ("center_first", GroupOrder::CenterFirst),
    ("diagonals", GroupOrder::Diagonals),
];

pub(crate) const ARBITER_CHOICES: &[(&str, Arbiter)] = &[
    ("ssimulacra2", Arbiter::Ssimulacra2),
    ("cvvdp", Arbiter::Cvvdp),
];

pub(crate) const DECODING_SPEED_CHOICES: &[(&str, DecodingSpeed)] = &[
    ("fastest", DecodingSpeed::Fastest),
    ("fast", DecodingSpeed::Fast),
    ("slow", DecodingSpeed::Slow),
];

pub(crate) const CODING_TRANSFORM_CHOICES: &[(&str, CodingTransform)] = &[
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

pub(crate) const INK_CONVENTION_CHOICES: &[(&str, InkConvention)] = &[
    ("amount", InkConvention::Amount),
    ("inverted", InkConvention::Inverted),
];

/// Parsed options for one JPEG XL encode.
pub(crate) struct JxlSettings {
    pub(crate) format: JxlFormat,
    pub(crate) config: EncodeConfig,
    pub(crate) ink_convention: InkConvention,
}

impl JxlSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, JXL_KEYS, "jixel")?;
        let format = jxl_format(options_dict)?;

        let mut config = EncodeConfig::default();

        let quality = options::f32_opt(options_dict, "quality")?;
        let distance = options::f32_opt(options_dict, "distance")?;
        if quality.is_some() && distance.is_some() {
            return Err(PyValueError::new_err(
                "only one of quality and distance may be set",
            ));
        }
        if let Some(quality) = quality {
            if !quality.is_finite() || quality <= 0.0 || quality > 100.0 {
                return Err(PyValueError::new_err("quality must be in (0, 100]"));
            }
            config = config.with_quality(quality);
        } else {
            let distance = distance.unwrap_or(1.0);
            if !distance.is_finite() || distance <= 0.0 {
                return Err(PyValueError::new_err(
                    "distance must be a finite positive number",
                ));
            }
            config = config.with_distance(distance);
        }

        if let Some(value) = options::bool_opt(options_dict, "lossless")? {
            config.lossless = value;
        }
        if let Some(value) = options::u16_opt(options_dict, "near_lossless")? {
            config.near_lossless = value;
        }
        if let Some(speed) = options::str_choice_opt(options_dict, "speed", SPEED_CHOICES)? {
            config = config.with_speed(speed);
        }

        // `progressive` is the cjxl `-p` shortcut: shift-split AC passes, a progressive DC frame, center-first
        // groups and no patches. Each piece yields to an explicit option of its own.
        let progressive_shortcut = options::bool_opt(options_dict, "progressive")?.unwrap_or(false);
        config.progressive =
            options::bool_opt(options_dict, "qprogressive_ac")?.unwrap_or(progressive_shortcut);
        if let Some(passes) = options::u32_opt(options_dict, "progressive_passes")? {
            if !(1..=4).contains(&passes) {
                return Err(PyValueError::new_err("progressive_passes must be in 1..=4"));
            }
            config.progressive_passes = Some(passes);
        }
        if let Some(shifts) = options::u32_list_opt(options_dict, "progressive_shifts")? {
            let valid = !shifts.is_empty()
                && shifts.len() <= 4
                && shifts.iter().all(|shift| *shift <= 3)
                && shifts.last() == Some(&0);
            if !valid {
                return Err(PyValueError::new_err(
                    "progressive_shifts must be 1 to 4 values in 0..=3 ending with 0",
                ));
            }
            config.progressive_shifts = Some(shifts);
        }
        if let Some(value) = options::bool_opt(options_dict, "progressive_dc")? {
            config.progressive_dc = value;
        } else if progressive_shortcut {
            config.progressive_dc = true;
        }
        if let Some(levels) = options::u32_opt(options_dict, "progressive_dc_levels")? {
            config.progressive_dc_levels = Some(levels);
        }

        if let Some(value) = options::bool_opt(options_dict, "patches")? {
            config.patches = value;
        } else if progressive_shortcut {
            config.patches = false;
        }
        if let Some(value) = options::bool_opt(options_dict, "patch_epf")? {
            config.patch_epf = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "glyph_templates")? {
            config.glyph_templates = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "splines")? {
            config.splines = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "edge_splines")? {
            config.edge_splines = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "dots")? {
            config.dots = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "ink_layer")? {
            config.ink_layer = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "vector_layers")? {
            config.vector_layers = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "crop_frames")? {
            config.crop_frames = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "upsampling")? {
            config.upsampling = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "function_fields")? {
            config.function_fields = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "function_fields_portable")? {
            config.function_fields_portable = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "learned_rate")? {
            config.learned_rate = value;
        }
        if let Some(value) =
            options::str_choice_opt(options_dict, "lossy_modular", LOSSY_MODULAR_CHOICES)?
        {
            config.lossy_modular = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "modular_vertical_first")? {
            config.modular_vertical_first = value;
        }
        if let Some(value) =
            options::str_choice_opt(options_dict, "group_order", GROUP_ORDER_CHOICES)?
        {
            config.group_order = value;
        } else if progressive_shortcut {
            config.group_order = GroupOrder::CenterFirst;
        }

        if let Some(value) = options::f32_opt(options_dict, "alpha_distance")? {
            if !value.is_finite() || !(0.0..=25.0).contains(&value) {
                return Err(PyValueError::new_err(
                    "alpha_distance must be finite and in 0.0..=25.0",
                ));
            }
            config.alpha_distance = Some(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "fill_invisible")? {
            config.fill_invisible = value;
        }
        if let Some(threads) = options::u32_opt(options_dict, "num_threads")? {
            if threads == 0 {
                return Err(PyValueError::new_err("num_threads must be at least 1"));
            }
            config.num_threads = threads as usize;
        }
        if let Some(value) = options::str_choice_opt(options_dict, "arbiter", ARBITER_CHOICES)? {
            config.arbiter = value;
        }
        if let Some(value) =
            options::str_choice_opt(options_dict, "decoding_speed", DECODING_SPEED_CHOICES)?
        {
            config.decoding_speed = value;
        }
        if let Some(value) =
            options::str_choice_opt(options_dict, "orientation", ORIENTATION_CHOICES)?
        {
            config.orientation = value;
        }

        let mut encoding =
            options::str_choice_opt(options_dict, "color_space", COLOR_ENCODING_CHOICES)?
                .unwrap_or_default();
        if let Some(value) =
            options::str_choice_opt(options_dict, "white_point", WHITE_POINT_CHOICES)?
        {
            encoding.white_point = value;
        }
        if let Some(value) = options::str_choice_opt(options_dict, "primaries", PRIMARIES_CHOICES)?
        {
            encoding.primaries = value;
        }
        if let Some(value) =
            options::str_choice_opt(options_dict, "transfer_function", TRANSFER_CHOICES)?
        {
            encoding.transfer = value;
        }
        if let Some(value) =
            options::str_choice_opt(options_dict, "rendering_intent", INTENT_CHOICES)?
        {
            encoding.rendering_intent = value;
        }
        config.color_encoding = encoding;

        if let Some(value) = options::bytes_opt(options_dict, "icc_profile")? {
            config.icc_profile = Some(value);
        }
        if let Some(value) = options::bytes_opt(options_dict, "exif")? {
            config.exif = Some(value);
        }
        if let Some(value) = options::bytes_opt(options_dict, "xmp")? {
            config.xmp = Some(value);
        }

        if let Some(nits) = options::f32_opt(options_dict, "intensity_target")? {
            if !nits.is_finite() || nits <= 0.0 {
                return Err(PyValueError::new_err(
                    "intensity_target must be a finite positive number",
                ));
            }
            config.intensity_target = Some(nits);
        }
        if let Some(value) = options::f32_opt(options_dict, "min_nits")? {
            config.min_nits = value;
        }
        if let Some(value) = options::bool_opt(options_dict, "relative_to_max_display")? {
            config.relative_to_max_display = value;
        }
        if let Some(value) = options::f32_opt(options_dict, "linear_below")? {
            config.linear_below = value;
        }

        if let Some(value) =
            options::str_choice_opt(options_dict, "coding_transform", CODING_TRANSFORM_CHOICES)?
        {
            config.coding_transform = value;
        }

        let grain_lut = options::f32_list_opt(options_dict, "grain_lut")?;
        let photon_noise_iso = options::f32_opt(options_dict, "photon_noise_iso")?;
        let grain_multiplier = options::f32_opt(options_dict, "grain_multiplier")?.unwrap_or(1.0);
        if let Some(lut) = grain_lut {
            if lut.len() != 8 {
                return Err(PyValueError::new_err(
                    "grain_lut must contain exactly 8 values",
                ));
            }
            if lut
                .iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
            {
                return Err(PyValueError::new_err(
                    "grain_lut values must be finite and in 0.0..=1.0",
                ));
            }
            let mut array = [0.0f32; 8];
            array.copy_from_slice(&lut);
            config.grain = Grain::Lut(array);
        } else if let Some(iso) = photon_noise_iso {
            if !iso.is_finite() || iso <= 0.0 {
                return Err(PyValueError::new_err(
                    "photon_noise_iso must be a finite positive number",
                ));
            }
            config.grain = Grain::PhotonIso(iso);
        } else if let Some(name) = options::str_opt(options_dict, "grain")? {
            let normalized = options::normalize(&name);
            config.grain = match normalized.as_str() {
                "off" => Grain::Off,
                "auto" => Grain::Auto,
                "measured" => {
                    if !grain_multiplier.is_finite() || grain_multiplier < 0.0 {
                        return Err(PyValueError::new_err(
                            "grain_multiplier must be a finite non-negative number",
                        ));
                    }
                    Grain::Measured(grain_multiplier)
                }
                other => {
                    return Err(PyValueError::new_err(format!(
                        "invalid value '{other}' for option 'grain'; expected one of: off, auto, measured"
                    )));
                }
            };
        }

        let ink_convention =
            options::str_choice_opt(options_dict, "ink_convention", INK_CONVENTION_CHOICES)?
                .unwrap_or(InkConvention::Amount);

        if format.is_cmyk()
            && config
                .icc_profile
                .as_ref()
                .is_none_or(|profile| profile.is_empty())
        {
            return Err(PyValueError::new_err(
                "cmyk formats require a non-empty icc_profile",
            ));
        }

        let brotli_metadata = options::bool_opt(options_dict, "brotli_metadata")?.unwrap_or(false);
        if brotli_metadata {
            let quality = options::u8_opt(options_dict, "brotli_quality")?.unwrap_or(9);
            let lgwin = options::u8_opt(options_dict, "brotli_lgwin")?.unwrap_or(22);
            if quality > 11 {
                return Err(PyValueError::new_err("brotli_quality must be in 0..=11"));
            }
            if !(10..=24).contains(&lgwin) {
                return Err(PyValueError::new_err("brotli_lgwin must be in 10..=24"));
            }
            config = config.with_brotli_compression(Box::new(BrotliCodec {
                quality: i32::from(quality),
                lgwin: i32::from(lgwin),
            }));
        }

        if let Some(object) = options::get(options_dict, "gain_map")? {
            config.gain_map = Some(parse_gain_map(&object)?);
        }

        Ok(Self {
            format,
            config,
            ink_convention,
        })
    }

    pub(crate) fn encode_u8(
        &self,
        pixels: &[u8],
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>, jixel::EncodeError> {
        match self.format {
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
        }
    }

    pub(crate) fn encode_u16(
        &self,
        pixels: &[u16],
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>, jixel::EncodeError> {
        match self.format {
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
        }
    }

    pub(crate) fn encode_f32(
        &self,
        pixels: &[f32],
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>, jixel::EncodeError> {
        match self.format {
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
        }
    }

    fn icc(&self) -> Result<&[u8], jixel::EncodeError> {
        match self.config.icc_profile.as_deref() {
            Some(profile) if !profile.is_empty() => Ok(profile),
            _ => Err(jixel::EncodeError::Unsupported(
                "cmyk formats require an ICC profile",
            )),
        }
    }
}
