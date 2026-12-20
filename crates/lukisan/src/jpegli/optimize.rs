//! Lossless JPEG optimization (with optional lossy RGB/grayscale conversion).

use jpegli_bridge::{OptimizeConfig, Scan, validate_scan_script};

use crate::jpegli::config::map_jpeg_error;
use crate::{Error, Result};

/// Options for optimizing an existing JPEG file.
#[derive(Debug, Clone)]
pub struct JpegOptimizeOptions {
    pub progressive_search: bool,
    pub progressive_level: u8,
    pub scan_script: Option<Vec<Scan>>,
    pub optimize_huffman: bool,
    pub restart_interval: u16,
    pub keep_icc: bool,
    pub keep_exif: bool,
    pub keep_xmp: bool,
    pub keep_comments: bool,
    pub threads: usize,
    pub grayscale: bool,
    pub convert_rgb: bool,
}

impl Default for JpegOptimizeOptions {
    fn default() -> Self {
        let defaults = OptimizeConfig::default();
        Self {
            progressive_search: defaults.progressive_search,
            progressive_level: defaults.progressive_level,
            scan_script: defaults.scans,
            optimize_huffman: defaults.optimize_huffman,
            restart_interval: defaults.restart_interval,
            keep_icc: defaults.keep_icc,
            keep_exif: defaults.keep_exif,
            keep_xmp: defaults.keep_xmp,
            keep_comments: defaults.keep_comments,
            threads: defaults.threads,
            grayscale: defaults.grayscale,
            convert_rgb: defaults.convert_rgb,
        }
    }
}

impl JpegOptimizeOptions {
    fn build(&self) -> Result<OptimizeConfig> {
        if self.progressive_level > 2 {
            return Err(Error::invalid(
                "option 'progressive_level' must be 0, 1 or 2",
            ));
        }
        if self.grayscale && self.convert_rgb {
            return Err(Error::invalid(
                "options 'grayscale' and 'convert_rgb' cannot be combined",
            ));
        }
        let mut config = OptimizeConfig {
            progressive_search: self.progressive_search,
            progressive_level: self.progressive_level,
            scans: self.scan_script.clone(),
            optimize_huffman: self.optimize_huffman,
            restart_interval: self.restart_interval,
            keep_icc: self.keep_icc,
            keep_exif: self.keep_exif,
            keep_xmp: self.keep_xmp,
            keep_comments: self.keep_comments,
            threads: self.threads,
            grayscale: self.grayscale,
            convert_rgb: self.convert_rgb,
        };
        if let Some(scans) = &config.scans {
            // A custom script replaces the search: there is nothing to choose.
            config.progressive_search = false;
            let channels = if config.grayscale { 1 } else { 3 };
            validate_scan_script(scans, channels)
                .map_err(|error| Error::invalid(error.to_string()))?;
        }
        Ok(config)
    }
}

/// Optimizes an existing JPEG, returning the original bytes when lossless
/// optimization cannot shrink the file.
pub fn optimize(data: &[u8], options: &JpegOptimizeOptions) -> Result<Vec<u8>> {
    let config = options.build()?;
    let output = jpegli_bridge::optimize_jpeg(data, &config).map_err(map_jpeg_error)?;
    if config.grayscale || config.convert_rgb || output.len() < data.len() {
        Ok(output)
    } else {
        Ok(data.to_vec())
    }
}
