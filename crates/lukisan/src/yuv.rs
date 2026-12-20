//! Planar YUV descriptors and validation shared by the AVIF and WebP encoders.

use crate::{Error, Result};

/// Chroma subsampling scheme of planar YUV input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YuvSubsampling {
    S420,
    S422,
    S440,
    S444,
}

impl YuvSubsampling {
    /// Parses a colon-separated subsampling label (`"4:2:0"`, `"4:2:2"`, `"4:4:0"`, `"4:4:4"`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "4:2:0" => Some(Self::S420),
            "4:2:2" => Some(Self::S422),
            "4:4:0" => Some(Self::S440),
            "4:4:4" => Some(Self::S444),
            _ => None,
        }
    }

    /// Returns the canonical label used in diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::S420 => "4:2:0",
            Self::S422 => "4:2:2",
            Self::S440 => "4:4:0",
            Self::S444 => "4:4:4",
        }
    }
}

/// Chroma subsampling schemes supported by AV1/AVIF encoders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YuvChroma {
    S420,
    S422,
    S444,
}

impl YuvChroma {
    /// Expected number of samples in each chroma plane for an image of `width` x `height`.
    #[must_use]
    pub const fn plane_samples(self, width: usize, height: usize) -> usize {
        match self {
            Self::S420 => width.div_ceil(2) * height.div_ceil(2),
            Self::S422 => width.div_ceil(2) * height,
            Self::S444 => width * height,
        }
    }
}

/// Metadata describing a set of planar Y, U, V (and optional alpha) planes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YuvDescriptor {
    pub width: usize,
    pub height: usize,
    pub bit_depth: u8,
    pub alpha: bool,
    pub subsampling: YuvSubsampling,
    pub chroma_site: Option<(f64, f64)>,
    /// H.273 `(primaries, transfer, matrix, full_range)` if stated.
    pub cicp: Option<(u8, u8, u8, bool)>,
}

/// Validated colour description for AVIF encoders coding YUV planes as-is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YuvColor {
    pub chroma: YuvChroma,
    /// AV1 `chroma_sample_position`: 0 unknown, 1 left, 2 top left.
    pub position: u8,
    pub primaries: u8,
    pub transfer: u8,
    pub matrix: u8,
    pub full_range: bool,
}

impl YuvColor {
    /// Validates a [`YuvDescriptor`] against AV1/AVIF planar coding rules.
    pub fn from_descriptor(descriptor: &YuvDescriptor) -> Result<Self> {
        if !matches!(descriptor.bit_depth, 8 | 10 | 12) {
            return Err(Error::invalid(format!(
                "AV1 cannot take {}-bit YUV images",
                descriptor.bit_depth
            )));
        }
        let chroma = match descriptor.subsampling {
            YuvSubsampling::S420 => YuvChroma::S420,
            YuvSubsampling::S422 => YuvChroma::S422,
            YuvSubsampling::S444 => YuvChroma::S444,
            YuvSubsampling::S440 => {
                return Err(Error::invalid(
                    "AV1 has no 4:4:0 chroma; call image.convert() first",
                ));
            }
        };
        let site = descriptor.chroma_site.unwrap_or_default();
        // AV1 cannot say chroma sits right of or below its luma, as flips leave it.
        if site.0 > 0.5 || site.1 > 0.5 {
            return Err(Error::invalid(
                "AV1 cannot describe this chroma position; call image.convert(\"RGB\") first",
            ));
        }
        // Only 4:2:0 has a field. Centred chroma has no code and stays unknown, as libavif does.
        let position = match site {
            (0.0, 0.5) if chroma == YuvChroma::S420 => 1,
            (0.0, 0.0) if chroma == YuvChroma::S420 => 2,
            _ => 0,
        };
        // Unstated colour is what the interleaved paths write: sRGB with bt.601.
        let (primaries, transfer, matrix, full_range) = descriptor.cicp.unwrap_or((1, 13, 6, true));
        if matrix == 0 && chroma != YuvChroma::S444 {
            return Err(Error::invalid("the identity matrix needs 4:4:4"));
        }
        Ok(Self {
            chroma,
            position,
            primaries,
            transfer,
            // 2 is "unspecified", which is read as bt.601; say so.
            matrix: if matrix == 2 { 6 } else { matrix },
            full_range,
        })
    }
}

/// Owned `[Y, U, V, A]` planes (alpha is empty when absent).
#[derive(Debug, Clone)]
pub enum YuvSamples {
    U8([Vec<u8>; 4]),
    U16([Vec<u16>; 4]),
}

/// Checks that Y, U, V (and optional alpha) planes have the expected lengths.
pub(crate) fn check_plane_lengths<T>(
    planes: &[Vec<T>; 4],
    descriptor: &YuvDescriptor,
    chroma: YuvChroma,
) -> Result<()> {
    let luma = descriptor
        .width
        .checked_mul(descriptor.height)
        .ok_or_else(|| Error::invalid("width * height overflows"))?;
    let chroma_len = chroma.plane_samples(descriptor.width, descriptor.height);
    let alpha_len = if descriptor.alpha { luma } else { 0 };
    for (plane, expected) in planes.iter().zip([luma, chroma_len, chroma_len, alpha_len]) {
        if plane.len() != expected {
            return Err(Error::invalid(format!(
                "a YUV plane holds {} samples, expected {expected}",
                plane.len()
            )));
        }
    }
    Ok(())
}
