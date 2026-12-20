//! Quality estimation for AVIF files.

use std::path::Path;

use libaom_bridge::{AvifEstimate, Tune};

use crate::Result;
use crate::libaom::config::map_aom_error;
use crate::maroontree;

/// AVIF encoder whose quality curve maps `base_q_idx` back to a quality number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvifEncoder {
    #[default]
    Libaom,
    Maroontree,
}

/// Estimated AVIF quality values read from the first frame header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvifQualityEstimate {
    pub base_q_idx: u8,
    pub quantizer: u8,
    pub quality: (u8, u8),
}

fn finish(estimate: AvifEstimate, encoder: AvifEncoder) -> AvifQualityEstimate {
    let quality = match encoder {
        AvifEncoder::Libaom => estimate.quality,
        AvifEncoder::Maroontree => {
            let exact = maroontree::quality_from_q_idx(estimate.base_q_idx);
            (exact, exact)
        }
    };
    AvifQualityEstimate {
        base_q_idx: estimate.base_q_idx,
        quantizer: estimate.quantizer,
        quality,
    }
}

/// Reads quality information from an AVIF file's first frame header.
pub fn estimate_quality(
    data: &[u8],
    encoder: AvifEncoder,
    tune: Tune,
) -> Result<AvifQualityEstimate> {
    let estimate = libaom_bridge::estimate_avif(data, Some(tune)).map_err(map_aom_error)?;
    Ok(finish(estimate, encoder))
}

/// Reads quality information from an AVIF file on disk, reading only header OBUs.
pub fn estimate_quality_file(
    path: impl AsRef<Path>,
    encoder: AvifEncoder,
    tune: Tune,
) -> Result<AvifQualityEstimate> {
    let estimate =
        libaom_bridge::estimate_avif_file(path.as_ref(), Some(tune)).map_err(map_aom_error)?;
    Ok(finish(estimate, encoder))
}
