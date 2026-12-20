//! AVIF (maroontree) encoder API.

mod config;
mod encode;
mod estimate;

pub use config::{
    MaroontreeCodec, MaroontreeColor, MaroontreeEncoder, MaroontreeFormat, MaroontreeOptions,
};
pub use encode::{encode, encode_yuv};
pub use estimate::quality_from_q_idx;

pub use maroontree::{BitDepth, ChromaFormat, Orientation, Speed};
