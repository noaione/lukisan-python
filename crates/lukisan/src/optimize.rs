//! Lossless PNG optimization (oxipng) and re-exports for JPEG optimization.

use std::num::NonZeroU64;
use std::time::Duration;

pub use crate::jpegli::{JpegOptimizeOptions, optimize as optimize_jpeg};
use crate::{Error, Result};

/// Row filter strategy for PNG optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngFilterStrategy {
    None,
    Sub,
    Up,
    Average,
    Paeth,
    MinSum,
    Entropy,
    Bigrams,
    BigEntropy,
    BruteForce,
}

impl PngFilterStrategy {
    /// Parses a filter strategy name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "sub" => Some(Self::Sub),
            "up" => Some(Self::Up),
            "average" => Some(Self::Average),
            "paeth" => Some(Self::Paeth),
            "min_sum" => Some(Self::MinSum),
            "entropy" => Some(Self::Entropy),
            "bigrams" => Some(Self::Bigrams),
            "big_entropy" => Some(Self::BigEntropy),
            "brute_force" => Some(Self::BruteForce),
            _ => None,
        }
    }

    fn to_oxipng(self) -> oxipng::FilterStrategy {
        match self {
            Self::None => oxipng::FilterStrategy::Basic(oxipng::RowFilter::None),
            Self::Sub => oxipng::FilterStrategy::Basic(oxipng::RowFilter::Sub),
            Self::Up => oxipng::FilterStrategy::Basic(oxipng::RowFilter::Up),
            Self::Average => oxipng::FilterStrategy::Basic(oxipng::RowFilter::Average),
            Self::Paeth => oxipng::FilterStrategy::Basic(oxipng::RowFilter::Paeth),
            Self::MinSum => oxipng::FilterStrategy::MinSum,
            Self::Entropy => oxipng::FilterStrategy::Entropy,
            Self::Bigrams => oxipng::FilterStrategy::Bigrams,
            Self::BigEntropy => oxipng::FilterStrategy::BigEnt,
            Self::BruteForce => oxipng::FilterStrategy::Brute {
                num_lines: 4,
                level: 1,
            },
        }
    }
}

/// Ancillary chunk stripping policy for PNG optimization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PngStripChunks {
    None,
    Safe,
    All,
    Strip(Vec<[u8; 4]>),
}

/// Deflater backend for PNG optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngDeflate {
    Libdeflater { compression: u8 },
    Zopfli { iterations: u32 },
}

/// Options for lossless PNG optimization through oxipng.
#[derive(Debug, Clone)]
pub struct PngOptimizeOptions {
    pub level: u8,
    pub filters: Option<Vec<PngFilterStrategy>>,
    pub interlace: Option<bool>,
    pub optimize_alpha: Option<bool>,
    pub bit_depth_reduction: Option<bool>,
    pub color_type_reduction: Option<bool>,
    pub palette_reduction: Option<bool>,
    pub grayscale_reduction: Option<bool>,
    pub idat_recoding: Option<bool>,
    pub scale_16: Option<bool>,
    pub strip: Option<PngStripChunks>,
    pub deflate: Option<PngDeflate>,
    pub fast_evaluation: Option<bool>,
    pub timeout: Option<Duration>,
    pub max_decompressed_size: Option<usize>,
    pub fix_errors: Option<bool>,
}

impl Default for PngOptimizeOptions {
    fn default() -> Self {
        Self {
            level: 2,
            filters: None,
            interlace: None,
            optimize_alpha: None,
            bit_depth_reduction: None,
            color_type_reduction: None,
            palette_reduction: None,
            grayscale_reduction: None,
            idat_recoding: None,
            scale_16: None,
            strip: None,
            deflate: None,
            fast_evaluation: None,
            timeout: None,
            max_decompressed_size: None,
            fix_errors: None,
        }
    }
}

impl PngOptimizeOptions {
    /// Creates options starting from an oxipng preset level (`0..=6`).
    #[must_use]
    pub fn with_level(mut self, level: u8) -> Self {
        self.level = level;
        self
    }

    fn build(&self) -> Result<oxipng::Options> {
        if self.level > 6 {
            return Err(Error::invalid("option 'level' must be in 0..=6"));
        }
        let mut opts = oxipng::Options::from_preset(self.level);

        if let Some(filters) = &self.filters {
            if filters.is_empty() {
                return Err(Error::invalid("option 'filters' must not be empty"));
            }
            let mut set = oxipng::IndexSet::new();
            for filter in filters {
                set.insert(filter.to_oxipng());
            }
            opts.filters = set;
        }
        if let Some(value) = self.interlace {
            opts.interlace = Some(value);
        }
        if let Some(value) = self.optimize_alpha {
            opts.optimize_alpha = value;
        }
        if let Some(value) = self.bit_depth_reduction {
            opts.bit_depth_reduction = value;
        }
        if let Some(value) = self.color_type_reduction {
            opts.color_type_reduction = value;
        }
        if let Some(value) = self.palette_reduction {
            opts.palette_reduction = value;
        }
        if let Some(value) = self.grayscale_reduction {
            opts.grayscale_reduction = value;
        }
        if let Some(value) = self.idat_recoding {
            opts.idat_recoding = value;
        }
        if let Some(value) = self.scale_16 {
            opts.scale_16 = value;
        }
        if let Some(value) = self.fast_evaluation {
            opts.fast_evaluation = value;
        }
        if let Some(value) = self.fix_errors {
            opts.fix_errors = value;
        }
        if let Some(strip) = &self.strip {
            opts.strip = match strip {
                PngStripChunks::None => oxipng::StripChunks::None,
                PngStripChunks::Safe => oxipng::StripChunks::Safe,
                PngStripChunks::All => oxipng::StripChunks::All,
                PngStripChunks::Strip(names) => {
                    oxipng::StripChunks::Strip(names.iter().copied().collect())
                }
            };
        }
        if let Some(deflate) = self.deflate {
            opts.deflater = match deflate {
                PngDeflate::Libdeflater { compression } => {
                    if compression > 12 {
                        return Err(Error::invalid("option 'compression' must be in 0..=12"));
                    }
                    oxipng::Deflater::Libdeflater { compression }
                }
                PngDeflate::Zopfli { iterations } => {
                    let iteration_count =
                        NonZeroU64::new(u64::from(iterations)).ok_or_else(|| {
                            Error::invalid("option 'zopfli_iterations' must be at least 1")
                        })?;
                    oxipng::Deflater::Zopfli(oxipng::ZopfliOptions {
                        iteration_count,
                        ..Default::default()
                    })
                }
            };
        }
        if let Some(timeout) = self.timeout {
            if timeout.is_zero() {
                return Err(Error::invalid("option 'timeout' must be positive"));
            }
            opts.timeout = Some(timeout);
        }
        if let Some(max_size) = self.max_decompressed_size {
            opts.max_decompressed_size = Some(max_size);
        }
        Ok(opts)
    }
}

/// Re-compresses an existing PNG losslessly, returning the original bytes when
/// oxipng cannot shrink the file.
pub fn optimize_png(data: &[u8], options: &PngOptimizeOptions) -> Result<Vec<u8>> {
    let parsed = options.build()?;
    match oxipng::optimize_from_memory(data, &parsed) {
        Ok(output) if output.len() < data.len() => Ok(output),
        Ok(_) => Ok(data.to_vec()),
        Err(error) => Err(Error::invalid(format!("invalid PNG: {error}"))),
    }
}
