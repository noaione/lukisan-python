//! Parsed options for one WebP encode.

use gambaran_dasar::python::YuvLayout;
use libwebp_bridge::{Config, ImageHint, Layout, MAX_DIMENSION, Metadata, Preset};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;

pub(crate) const WEBP_KEYS: &[&str] = &[
    "format",
    "preset",
    "quality",
    "lossless",
    "lossless_level",
    "method",
    "near_lossless",
    "image_hint",
    "exact",
    "threads",
    "target_size",
    "target_psnr",
    "passes",
    "qmin",
    "qmax",
    "segments",
    "sns_strength",
    "filter_strength",
    "filter_sharpness",
    "filter_type",
    "autofilter",
    "sharp_yuv",
    "preprocessing",
    "partitions",
    "partition_limit",
    "emulate_jpeg_size",
    "low_memory",
    "alpha_quality",
    "alpha_compression",
    "alpha_filtering",
    "icc_profile",
    "exif",
    "xmp",
];

/// Options libwebp only reads for lossy images.
const LOSSY_KEYS: &[&str] = &[
    "preset",
    "target_size",
    "target_psnr",
    "passes",
    "qmin",
    "qmax",
    "segments",
    "sns_strength",
    "filter_strength",
    "filter_sharpness",
    "filter_type",
    "autofilter",
    "sharp_yuv",
    "preprocessing",
    "partitions",
    "partition_limit",
    "emulate_jpeg_size",
    "low_memory",
    "alpha_quality",
    "alpha_compression",
    "alpha_filtering",
];

/// Options libwebp only reads for lossless images.
const LOSSLESS_KEYS: &[&str] = &["near_lossless", "image_hint"];

const PRESET_CHOICES: &[(&str, Preset)] = &[
    ("default", Preset::WEBP_PRESET_DEFAULT),
    ("picture", Preset::WEBP_PRESET_PICTURE),
    ("photo", Preset::WEBP_PRESET_PHOTO),
    ("drawing", Preset::WEBP_PRESET_DRAWING),
    ("icon", Preset::WEBP_PRESET_ICON),
    ("text", Preset::WEBP_PRESET_TEXT),
];

const HINT_CHOICES: &[(&str, ImageHint)] = &[
    ("default", ImageHint::WEBP_HINT_DEFAULT),
    ("picture", ImageHint::WEBP_HINT_PICTURE),
    ("photo", ImageHint::WEBP_HINT_PHOTO),
    ("graph", ImageHint::WEBP_HINT_GRAPH),
];

const FILTER_TYPE_CHOICES: &[(&str, u8)] = &[("simple", 0), ("strong", 1)];

const ALPHA_FILTERING_CHOICES: &[(&str, u8)] = &[("none", 0), ("fast", 1), ("best", 2)];

/// Parses an optional integer option and checks its range.
fn ranged(options_dict: &Bound<'_, PyDict>, key: &str, min: u8, max: u8) -> PyResult<Option<u8>> {
    let value = options::u8_opt(options_dict, key)?;
    if value.is_some_and(|value| !(min..=max).contains(&value)) {
        return Err(PyValueError::new_err(format!(
            "option '{key}' must be in {min}..={max}"
        )));
    }
    Ok(value)
}

const FORMAT_CHOICES: &[(&str, Layout)] = &[
    ("gray", Layout::Gray),
    ("graya", Layout::GrayAlpha),
    ("rgb", Layout::Rgb),
    ("rgba", Layout::Rgba),
];

pub(crate) struct WebpSettings {
    pub(crate) layout: Layout,
    pub(crate) config: Config,
    pub(crate) metadata: Metadata,
}

impl WebpSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, WEBP_KEYS, "webp")?;
        let quality = options::f32_opt(options_dict, "quality")?;
        if quality.is_some_and(|quality| !(0.0..=100.0).contains(&quality)) {
            return Err(PyValueError::new_err("option 'quality' must be in 0..=100"));
        }

        let flag = options::bool_opt(options_dict, "lossless")?;
        let lossless_level = ranged(options_dict, "lossless_level", 0, 9)?;
        if lossless_level.is_some() && flag == Some(false) {
            return Err(PyValueError::new_err(
                "option 'lossless_level' contradicts lossless=False",
            ));
        }
        let lossless = flag == Some(true) || lossless_level.is_some();
        // libwebp ignores these silently, which would look like they worked.
        let (ignored, mode) = if lossless {
            (LOSSY_KEYS, "lossy")
        } else {
            (LOSSLESS_KEYS, "lossless")
        };
        for key in ignored {
            if options::get(options_dict, key)?.is_some() {
                return Err(PyValueError::new_err(format!(
                    "option '{key}' only applies to {mode} images"
                )));
            }
        }

        let target_size = options::u32_opt(options_dict, "target_size")?;
        if target_size.is_some_and(|size| size == 0 || i32::try_from(size).is_err()) {
            return Err(PyValueError::new_err(
                "option 'target_size' must be in 1..=2147483647",
            ));
        }
        let target_psnr = options::f32_opt(options_dict, "target_psnr")?;
        if target_psnr.is_some_and(|psnr| !(psnr > 0.0 && psnr <= 100.0)) {
            return Err(PyValueError::new_err(
                "option 'target_psnr' must be above 0 and at most 100",
            ));
        }
        if target_size.is_some() && target_psnr.is_some() {
            return Err(PyValueError::new_err(
                "pass either 'target_size' or 'target_psnr', not both",
            ));
        }
        let qmin = ranged(options_dict, "qmin", 0, 100)?;
        let qmax = ranged(options_dict, "qmax", 0, 100)?;
        if qmin.unwrap_or(0) > qmax.unwrap_or(100) {
            return Err(PyValueError::new_err(
                "option 'qmin' must not exceed 'qmax'",
            ));
        }

        Ok(Self {
            layout: options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
                .unwrap_or(Layout::Rgb),
            config: Config {
                preset: options::str_choice_opt(options_dict, "preset", PRESET_CHOICES)?,
                lossless: flag,
                lossless_level,
                quality,
                method: ranged(options_dict, "method", 0, 6)?,
                near_lossless: ranged(options_dict, "near_lossless", 0, 100)?,
                image_hint: options::str_choice_opt(options_dict, "image_hint", HINT_CHOICES)?,
                exact: options::bool_opt(options_dict, "exact")?,
                threads: options::bool_opt(options_dict, "threads")?,
                target_size,
                target_psnr,
                passes: ranged(options_dict, "passes", 1, 10)?,
                qmin,
                qmax,
                segments: ranged(options_dict, "segments", 1, 4)?,
                sns_strength: ranged(options_dict, "sns_strength", 0, 100)?,
                filter_strength: ranged(options_dict, "filter_strength", 0, 100)?,
                filter_sharpness: ranged(options_dict, "filter_sharpness", 0, 7)?,
                filter_type: options::str_choice_opt(
                    options_dict,
                    "filter_type",
                    FILTER_TYPE_CHOICES,
                )?,
                autofilter: options::bool_opt(options_dict, "autofilter")?,
                sharp_yuv: options::bool_opt(options_dict, "sharp_yuv")?,
                preprocessing: ranged(options_dict, "preprocessing", 0, 7)?,
                partitions: ranged(options_dict, "partitions", 0, 3)?,
                partition_limit: ranged(options_dict, "partition_limit", 0, 100)?,
                emulate_jpeg_size: options::bool_opt(options_dict, "emulate_jpeg_size")?,
                low_memory: options::bool_opt(options_dict, "low_memory")?,
                alpha_quality: ranged(options_dict, "alpha_quality", 0, 100)?,
                alpha_compression: options::bool_opt(options_dict, "alpha_compression")?,
                alpha_filtering: options::str_choice_opt(
                    options_dict,
                    "alpha_filtering",
                    ALPHA_FILTERING_CHOICES,
                )?,
            },
            metadata: Metadata {
                icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
                exif: options::bytes_opt(options_dict, "exif")?,
                xmp: options::bytes_opt(options_dict, "xmp")?,
            },
        })
    }

    /// Accepts only the planes lossy WebP stores, since nothing is converted.
    pub(crate) fn check_planes(&self, layout: &YuvLayout) -> PyResult<()> {
        let refuse = |why: &str| {
            Err(PyValueError::new_err(format!(
                "{why}; call image.convert(\"RGB\") first"
            )))
        };
        if self.config.lossless == Some(true) || self.config.lossless_level.is_some() {
            return refuse("lossless WebP cannot take YUV planes");
        }
        // These tune the RGB to YUV conversion, which does not happen here.
        if self.config.sharp_yuv.is_some() || self.config.preprocessing.is_some_and(|v| v & 4 != 0)
        {
            return Err(PyValueError::new_err(
                "sharp conversion only applies to RGB input",
            ));
        }
        // A file that states nothing is full range, which WebP cannot say.
        let bt601_limited = matches!(layout.cicp, Some((_, _, 2 | 5 | 6, false)));
        if layout.bit_depth != 8
            || layout.subsampling != "4:2:0"
            || layout.chroma_site != Some((0.5, 0.5))
            || !bt601_limited
        {
            return refuse(
                "WebP only takes 8-bit 4:2:0 BT.601 limited range planes with centred chroma",
            );
        }
        Ok(())
    }

    /// Validates the geometry and returns the sample count of the buffer.
    pub(crate) fn check_size(&self, width: usize, height: usize) -> PyResult<usize> {
        if width == 0 || height == 0 {
            return Err(PyValueError::new_err("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(PyValueError::new_err(format!(
                "image dimensions must not exceed {MAX_DIMENSION}"
            )));
        }
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(self.layout.channels()))
            .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))
    }
}
