//! TIFF (image-tiff) encoder API.

mod colortype;
mod config;
mod encode;

pub use config::{TiffCompression, TiffEncoder, TiffFormat, TiffLevel, TiffOptions};
pub use encode::encode;
