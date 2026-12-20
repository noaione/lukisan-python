//! Lossless JPEG to JPEG XL transcoding.

use jixel::Speed;

use crate::jxl::brotli::BrotliCodec;
use crate::{Error, Result};

/// Options for lossless JPEG to JPEG XL transcoding.
#[derive(Debug, Clone, Default)]
pub struct TranscodeOptions {
    pub jpeg_reconstruction: Option<bool>,
    pub num_threads: Option<usize>,
    pub speed: Option<Speed>,
    pub brotli_metadata: bool,
    pub brotli_quality: Option<u8>,
    pub brotli_lgwin: Option<u8>,
}

/// Losslessly transcodes a JPEG file into JPEG XL.
pub fn transcode_jpeg_lossless(jpeg: &[u8], options: &TranscodeOptions) -> Result<Vec<u8>> {
    let mut config = jixel::JpegTranscodeConfig {
        num_threads: options.num_threads.unwrap_or(1).max(1),
        ..Default::default()
    };
    if let Some(value) = options.jpeg_reconstruction {
        config.jpeg_reconstruction = value;
    }
    if let Some(speed) = options.speed {
        config.speed = speed;
    }
    if options.brotli_metadata {
        let quality = options.brotli_quality.unwrap_or(9);
        let lgwin = options.brotli_lgwin.unwrap_or(22);
        if quality > 11 {
            return Err(Error::invalid("brotli_quality must be in 0..=11"));
        }
        if !(10..=24).contains(&lgwin) {
            return Err(Error::invalid("brotli_lgwin must be in 10..=24"));
        }
        config.brotli_compression = Some(Box::new(BrotliCodec {
            quality: i32::from(quality),
            lgwin: i32::from(lgwin),
        }));
    }
    jixel::encode_jpeg_lossless_with_config(jpeg, &config)
        .map_err(|error| Error::Jxl(error.to_string()))
}
