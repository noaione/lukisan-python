//! TIFF encoder API, written in-tree over `weezl` and `flate2`.

mod config;
mod encode;
mod sample;
mod writer;

pub use config::{TiffCompression, TiffEncoder, TiffFormat, TiffLevel, TiffOptions};
pub use encode::encode;
