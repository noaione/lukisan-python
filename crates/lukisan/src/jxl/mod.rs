//! JPEG XL (jixel) encoder API.

mod brotli;
mod config;
mod encode;
mod fast_lossless;
mod formats;
mod gain_map;
mod transcode;

pub use config::{JxlEncoder, JxlOptions};
pub use encode::encode;
pub use fast_lossless::{
    FAST_LOSSLESS_FORMAT_NAMES, FastLosslessEncoder, FastLosslessFormat, FastLosslessOptions,
    encode_fast_lossless,
};
pub use formats::{JXL_FORMAT_NAMES, JxlFormat};
pub use gain_map::{GainMapFormat, GainMapMetadataOptions, GainMapOptions, GainMapPixels};
pub use transcode::{TranscodeOptions, transcode_jpeg_lossless};

pub use jixel::{
    Arbiter, CodingTransform, ColorEncoding, DecodingSpeed, GainMap, GainMapFloats, Grain,
    GroupOrder, InkConvention, IsoGainMap, LossyModular, Orientation, Primaries, RenderingIntent,
    Speed, TransferFunction, WhitePoint,
};
