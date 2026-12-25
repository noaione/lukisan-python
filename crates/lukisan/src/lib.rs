//! Unified pure-Rust image encoding library covering JPEG XL (`jixel`),
//! JPEG (`jpegli`, `jhm17`), AVIF (`maroontree`, `libaom`), PNG (`image-png`),
//! TIFF (in-tree), and WebP (`libwebp`), plus lossless optimizers and
//! perceptual quality metrics.
//!
//! # Example
//!
//! ```no_run
//! use lukisan::{jxl, png};
//!
//! let rgb = vec![128u8; 16 * 16 * 3];
//! let encoded_png = png::encode(&rgb, 16, 16, &png::PngOptions::default())?;
//! let encoded_jxl = jxl::encode(&rgb, 16, 16, &jxl::JxlOptions::default().with_distance(1.5))?;
//! # Ok::<(), lukisan::Error>(())
//! ```

#![forbid(unsafe_code)]

pub mod error;
#[cfg(feature = "gambaran")]
pub mod gambaran;
pub mod jhm17;
pub mod jpegli;
pub mod jxl;
pub mod libaom;
pub mod maroontree;
pub mod metrics;
pub mod optimize;
pub mod pixels;
pub mod png;
pub mod tiff;
pub mod webp;
pub mod yuv;

/// Crate version string.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use error::{Error, Result};
pub use jhm17::encode as encode_jhm17;
pub use jpegli::{
    encode as encode_jpeg, estimate_quality as estimate_jpeg_quality,
    estimate_quality_file as estimate_jpeg_quality_file, optimize as optimize_jpeg,
};
pub use jxl::{encode as encode_jxl, encode_fast_lossless, transcode_jpeg_lossless};
pub use libaom::{
    encode as encode_libaom, estimate_quality as estimate_avif_quality,
    estimate_quality_file as estimate_avif_quality_file,
};
pub use maroontree::encode as encode_maroontree;
pub use metrics::{MetricFormat, ssimulacra2, ssimulacra2_gray};
pub use optimize::{
    JpegOptimizeOptions, PngDeflate, PngFilterStrategy, PngOptimizeOptions, PngStripChunks,
    optimize_png,
};
pub use pixels::{Pixels, SampleType};
pub use png::encode as encode_png;
pub use tiff::encode as encode_tiff;
pub use webp::{
    encode as encode_webp, estimate_quantizers as estimate_webp_quantizers,
    estimate_quantizers_file as estimate_webp_quantizers_file,
};
pub use yuv::{YuvChroma, YuvColor, YuvDescriptor, YuvSamples, YuvSubsampling};
