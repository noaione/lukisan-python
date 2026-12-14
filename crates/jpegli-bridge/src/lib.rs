//! Safe Rust bindings to the jpegli-redux encoder.
//!
//! The crate builds the vendored JPEG encoder from third_party/jpegli-redux
//! through CMake and exposes it through a small C bridge (ffi/bridge.cc) that
//! mirrors the libjpeg compressor API. Everything on this crate's public
//! surface is safe Rust: see crate::JpegConfig.
//!
//! # Example
//!
//!     use jpegli_bridge::{ColorSpace, JpegConfig, Subsampling};
//!
//!     let pixels = vec![128u8; 64 * 64 * 3];
//!     let config = JpegConfig::new(64, 64)
//!         .with_color_space(ColorSpace::Rgb)
//!         .with_quality(90)
//!         .with_subsampling(Subsampling::S420);
//!     let output = config.encode_u8(&pixels).expect("encode");
//!     assert!(!output.data.is_empty());

mod config;
mod error;
mod ffi;
mod jpegli_tables;
mod quality;
mod quant_tables;

pub use config::{
    ColorSpace, DataType, EncodeOutput, JpegConfig, OptimizeConfig, Scan, Subsampling,
    optimize_jpeg, quality_to_distance, validate_scan_script,
};
pub use error::JpegError;
pub use quality::{QualityEstimate, estimate_quality, estimate_quality_file};
pub use quant_tables::{QuantPreset, quant_preset, quant_presets};

/// Version information for the compiled jpegli library.
#[derive(Debug, Clone, Copy)]
pub struct VersionInfo {
    /// jpegli version from lib/CMakeLists.txt.
    pub version: (u32, u32, u32),
    /// libjpeg ABI version the headers were generated for (JPEG_LIB_VERSION).
    pub libjpeg_version: u32,
    /// Commit SHA of the vendored jpegli-redux checkout, when available.
    pub git_sha: Option<&'static str>,
}

impl VersionInfo {
    /// Formats the jpegli version as major.minor.patch.
    pub fn version_string(&self) -> String {
        format!("{}.{}.{}", self.version.0, self.version.1, self.version.2)
    }
}

/// Returns the version of the underlying jpegli library.
pub fn get_version() -> VersionInfo {
    let raw = ffi::get_version();
    VersionInfo {
        version: (raw.major, raw.minor, raw.patch),
        libjpeg_version: raw.libjpeg_version,
        git_sha: option_env!("LUKISAN_JPEGLI_GIT_SHA"),
    }
}
