//! WebP (libwebp) encoder and quantizer estimator API.

mod config;
mod encode;
mod estimate;

pub use config::{WebpAlphaFiltering, WebpEncoder, WebpFilterType, WebpOptions};
pub use encode::{encode, encode_yuv};
pub use estimate::{estimate_quantizers, estimate_quantizers_file};

pub use libwebp_bridge::{
    ImageHint, Layout as WebpFormat, MAX_DIMENSION, Preset as WebpPreset, WebpEstimate, version,
};
