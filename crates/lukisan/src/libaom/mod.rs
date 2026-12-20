//! AVIF (libaom) encoder and quality estimator API.

mod config;
mod encode;
mod estimate;

pub use config::{DEFAULT_QUALITY, DEFAULT_SPEED, LibaomEncoder, LibaomOptions, LibaomTiling};
pub use encode::{encode, encode_yuv};
pub use estimate::{AvifEncoder, AvifQualityEstimate, estimate_quality, estimate_quality_file};

pub use libaom_bridge::{AvifEstimate, Color, Matrix, SourceFormat, Subsampling, Tune, version};
