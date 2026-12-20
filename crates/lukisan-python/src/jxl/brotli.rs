//! Brotli backend for jixel's metadata boxes.

use jixel::{BrotliCompression, EncodeError};

/// Metadata compressor backed by the pure-Rust brotli crate.
pub(crate) struct BrotliCodec {
    pub quality: i32,
    pub lgwin: i32,
}

impl BrotliCompression for BrotliCodec {
    fn compress(&self, data: &[u8]) -> Result<Vec<u8>, EncodeError> {
        let mut input = std::io::Cursor::new(data);
        let mut output = Vec::new();
        let params = brotli::enc::BrotliEncoderParams {
            quality: self.quality,
            lgwin: self.lgwin,
            size_hint: data.len(),
            ..Default::default()
        };
        brotli::BrotliCompress(&mut input, &mut output, &params)
            .map_err(|error| EncodeError::Brotli(error.to_string()))?;
        Ok(output)
    }
}
