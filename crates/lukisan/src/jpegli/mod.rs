//! JPEG (jpegli) encoder, optimizer, and quality estimator API.

mod config;
mod encode;
mod estimate;
mod formats;
mod optimize;

pub use config::{DensityUnit, JpegEncoder, JpegOptions, QuantTable};
pub use encode::encode;
pub use estimate::{estimate_quality, estimate_quality_file};
pub use formats::{JPEG_FORMAT_NAMES, JpegFormat};
pub use optimize::{JpegOptimizeOptions, optimize};

pub use jpegli_bridge::{
    ColorSpace, QualityEstimate, QuantPreset, Scan, Subsampling, VersionInfo,
    get_version as version, quality_to_distance, quant_preset, quant_presets, validate_scan_script,
};
