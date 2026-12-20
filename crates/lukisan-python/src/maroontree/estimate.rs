//! Quality estimation for maroontree AVIF files.

/// maroontree's `base_q_idx` for quality 1 to 100 (`quality_to_q` in maroontree's avif.rs, which is private). A test
/// encodes every quality and compares, so a maroontree update that moves the curve fails there.
#[rustfmt::skip]
const QUALITY_TO_Q_IDX: [u8; 100] = [
    215, 213, 210, 208, 205, 203, 200, 197, 195, 192,
    190, 187, 184, 182, 179, 177, 174, 172, 169, 166,
    164, 161, 159, 156, 153, 151, 148, 146, 143, 140,
    138, 136, 133, 131, 128, 126, 124, 121, 119, 116,
    114, 111, 109, 106, 104, 101,  99,  96,  94,  91,
     89,  87,  85,  83,  81,  79,  77,  75,  73,  70,
     69,  67,  65,  64,  62,  60,  59,  57,  55,  53,
     52,  50,  48,  46,  44,  43,  41,  39,  37,  35,
     34,  33,  31,  30,  28,  26,  24,  22,  20,  17,
     16,  14,  12,  11,   9,   7,   6,   5,   3,   1,
];

/// Maps an AV1 `base_q_idx` to the maroontree quality that writes it, or the nearest one when none does.
pub(crate) fn quality_from_q_idx(base_q_idx: u8) -> u8 {
    let nearest = (0..QUALITY_TO_Q_IDX.len())
        .min_by_key(|&at| QUALITY_TO_Q_IDX[at].abs_diff(base_q_idx))
        .unwrap_or(0);
    nearest as u8 + 1
}
