//! PNG (image-png) encoder API.

mod config;
mod encode;

pub use config::{
    PngColor, PngEncoder, PngFilter, PngFormat, PngIntent, PngOptions, TransparentColor,
};
pub use encode::encode;
