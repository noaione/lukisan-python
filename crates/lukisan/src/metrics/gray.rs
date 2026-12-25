//! Single-channel SSIMULACRA2.
//!
//! Every row of the opsin matrix sums to 1, so for R = G = B the X and B - Y
//! planes are constant and cannot contribute to the score. That leaves the Y
//! plane, `cbrt(linear + bias)`, which is all this module evaluates. Rows are
//! streamed through a small ring, so no full-size XYB or moment plane exists.
//!
//! The weights, kernel and score mapping are from libjxl `tools/ssimulacra2.cc`,
//! Copyright (c) the JPEG XL Project Authors, BSD-3-Clause.

use std::array::from_fn;
use std::sync::OnceLock;

/// Smallest accepted dimension; a scale below it is the last one.
pub(super) const MIN_SIZE: usize = 8;
const MAX_SCALES: usize = 6;
const LANES: usize = 16;
const C2: f32 = 0.0009;
const OPSIN_BIAS: f32 = 0.003_793_073_4;
/// `-cbrt(OPSIN_BIAS)` plus the 0.01 offset of "positive XYB".
const LUMA_OFFSET: f32 = 0.01 - 0.155_954_2;

/// Center tap, then outwards. libjxl's recursive Gaussian (sigma 1.5) has radius
/// 5, but its outermost tap is zero.
const KERNEL: [f32; RADIUS + 1] = [
    0.264_621_1,
    0.212_928_6,
    0.109_335_37,
    0.036_011_115,
    0.009_414_368,
];
const RADIUS: usize = 4;
const WINDOW: usize = 2 * RADIUS + 1;

/// Y-plane weights, `[ssim, artifact, detail]` 1-norms then 4-norms per scale.
/// libjxl packs its table by the number of evaluated scales, so small images
/// read a different offset: `(scales + scale)` blocks into this one.
#[rustfmt::skip]
const WEIGHTS: [[f64; 6]; 2 * MAX_SCALES] = [
    [0.0, 0.0007376606707406586, 0.0, 0.0, 0.0007793481682867309, 0.0],
    [0.0, 0.0004371155730107379, 0.0, 1.1041726426657346, 0.00066284834129271, 0.00015231632783718752],
    [0.0, 0.0016406437456599754, 0.0, 1.8422455520539298, 11.441172603757666, 0.0],
    [0.0007989109436015163, 0.000176816438078653, 0.0, 1.8787594979546387, 10.94906990605142, 0.0],
    [0.0007289346991508072, 0.9677937080626833, 0.0, 0.00014003424285435884, 0.9981766977854967, 0.00031949755934435053],
    [0.0004550992113792063, 0.0, 0.0, 0.0013648766163243398, 0.0, 0.0],
    [0.0, 0.0, 0.0, 7.466890328078848, 0.0, 17.445833984131262],
    [0.0006235601634041466, 0.0, 0.0, 6.683678146179332, 0.00037724407979611296, 1.027889937768264],
    [225.20515300849274, 0.0, 0.0, 19.213238186143016, 0.0011401524586618361, 0.001237755635509985],
    [176.39317598450694, 0.0, 0.0, 24.43300999870476, 0.28520802612117757, 0.0004485436923833408],
    [0.0, 0.0, 0.0, 34.77906344483772, 44.835625328877896, 0.0],
    [0.0; 6],
];

type Lane = [f32; LANES];
/// One block of a filtered row: blurred `a`, `b`, `a² + b²` and `(a - b)²`,
/// then the unfiltered `a` and `b`.
type Block = [Lane; 6];

/// Linear light and Y for every code value of an integer format. The length is in
/// the type so that indexing by a full-range sample needs no bounds check.
pub(super) struct Tables<const N: usize> {
    linear: Box<[f32; N]>,
    luma: Box<[f32; N]>,
}

impl<const N: usize> Tables<N> {
    fn new() -> Self {
        let linear: Vec<f32> = (0..N)
            .map(|v| srgb_to_linear(v as f32 / (N - 1) as f32))
            .collect();
        let luma = linear.iter().map(|&v| luma(v)).collect();
        let fixed = |table: Vec<f32>| table.try_into().expect("one entry per code value");
        Self {
            linear: fixed(linear),
            luma: fixed(luma),
        }
    }
}

impl Tables<256> {
    pub(super) fn u8() -> &'static Self {
        static TABLES: OnceLock<Tables<256>> = OnceLock::new();
        TABLES.get_or_init(Self::new)
    }
}

impl Tables<65536> {
    pub(super) fn u16() -> &'static Self {
        static TABLES: OnceLock<Tables<65536>> = OnceLock::new();
        TABLES.get_or_init(Self::new)
    }
}

/// Scores integer samples. The finest scale reads Y straight from the table, so
/// linear planes only exist from half resolution down.
pub(super) fn score_integer<T: Copy + Into<usize>, const N: usize>(
    images: [&[T]; 2],
    width: usize,
    height: usize,
    tables: &Tables<N>,
) -> f64 {
    let map_row = |table: &[f32; N], image: &[T], y: usize, out: &mut [f32]| {
        for (out, &v) in out.iter_mut().zip(&image[y * width..][..width]) {
            *out = table[v.into()];
        }
    };
    let scales = scale_count(width, height);
    let finest = scale_loss(width, height, &WEIGHTS[scales], |i, y, out| {
        map_row(&tables.luma, images[i], y, out);
    });
    let planes = images.map(|image| {
        downsample(width, height, |y, out| {
            map_row(&tables.linear, image, y, out);
        })
    });
    let rest = pyramid_loss(planes, width.div_ceil(2), height.div_ceil(2), 1, scales);
    score_from_loss(finest + rest)
}

/// Scores gamma-encoded float samples, which must be finite.
pub(super) fn score_f32(images: [&[f32]; 2], width: usize, height: usize) -> f64 {
    let planes = images.map(|image| image.iter().map(|&v| srgb_to_linear(v)).collect());
    score_from_loss(pyramid_loss(
        planes,
        width,
        height,
        0,
        scale_count(width, height),
    ))
}

fn scale_count(mut width: usize, mut height: usize) -> usize {
    let mut scales = 1;
    while scales < MAX_SCALES && width >= MIN_SIZE && height >= MIN_SIZE {
        (width, height) = (width.div_ceil(2), height.div_ceil(2));
        scales += 1;
    }
    scales
}

/// Weighted loss of the scales from `first` on, given that scale's linear planes.
fn pyramid_loss(
    mut planes: [Vec<f32>; 2],
    mut width: usize,
    mut height: usize,
    first: usize,
    scales: usize,
) -> f64 {
    let mut loss = 0.0;
    for scale in first..scales {
        let weights = &WEIGHTS[scales + scale];
        // Only the last of six scales is unweighted, so nothing follows it.
        if weights.iter().all(|&w| w == 0.0) {
            break;
        }
        if scale > first {
            planes = planes.map(|plane| {
                downsample(width, height, |y, out| {
                    out.copy_from_slice(&plane[y * width..][..width]);
                })
            });
            (width, height) = (width.div_ceil(2), height.div_ceil(2));
        }
        loss += scale_loss(width, height, weights, |i, y, out| {
            for (out, &v) in out.iter_mut().zip(&planes[i][y * width..][..width]) {
                *out = luma(v);
            }
        });
    }
    loss
}

/// 2x2 box downsample to ceil dimensions, replicating the last row and column.
fn downsample(width: usize, height: usize, load: impl Fn(usize, &mut [f32])) -> Vec<f32> {
    let (half_width, half_height) = (width.div_ceil(2), height.div_ceil(2));
    let mut out = vec![0.0; half_width * half_height];
    let mut rows = [vec![0.0; 2 * half_width], vec![0.0; 2 * half_width]];
    for (y, out) in out.chunks_exact_mut(half_width).enumerate() {
        for (i, row) in rows.iter_mut().enumerate() {
            load((2 * y + i).min(height - 1), &mut row[..width]);
            row[2 * half_width - 1] = row[width - 1];
        }
        let [top, bottom] = rows.each_ref().map(|row| row.as_chunks::<2>().0);
        for ((out, t), b) in out.iter_mut().zip(top).zip(bottom) {
            *out = 0.25 * (t[0] + t[1] + b[0] + b[1]);
        }
    }
    out
}

/// Weighted 1- and 4-norms of one scale's error maps. `load(i, y, out)` writes
/// row `y` of image `i` as Y samples.
fn scale_loss(
    width: usize,
    height: usize,
    weights: &[f64; 6],
    load: impl Fn(usize, usize, &mut [f32]),
) -> f64 {
    let blocks = width.div_ceil(LANES);
    let tail = width - (blocks - 1) * LANES;
    let mut ring = vec![[[0.0; LANES]; 6]; blocks * WINDOW];
    let zeros = vec![[[0.0; LANES]; 6]; blocks];
    // Outside the image is zero, as in the reference.
    let mut padded: [Vec<f32>; 4] = from_fn(|_| vec![0.0; blocks * LANES + 2 * RADIUS]);
    let mut sums = Sums::default();
    let mut next = 0;
    for y in 0..height {
        while next < height && next <= y + RADIUS {
            for (i, row) in padded[..2].iter_mut().enumerate() {
                load(i, next, &mut row[RADIUS..][..width]);
            }
            products(&mut padded);
            filter_row(&padded, &mut ring[next % WINDOW * blocks..][..blocks]);
            next += 1;
        }
        let rows: [&[Block]; WINDOW] = from_fn(|i| match (y + i).checked_sub(RADIUS) {
            Some(row) if row < height => &ring[row % WINDOW * blocks..][..blocks],
            _ => &zeros[..],
        });
        pool_row(&rows, tail, &mut sums);
    }
    let pixels = (width * height) as f64;
    (0..3)
        .map(|map| {
            weights[map] * sums.first[map] / pixels
                + weights[3 + map] * (sums.fourth[map] / pixels).sqrt().sqrt()
        })
        .sum()
}

fn products([a, b, squares, differences]: &mut [Vec<f32>; 4]) {
    for (((&a, &b), square), difference) in a.iter().zip(&*b).zip(squares).zip(differences) {
        *square = mul_add(a, a, b * b);
        *difference = (a - b) * (a - b);
    }
}

/// Horizontal pass of one row.
fn filter_row(padded: &[Vec<f32>; 4], out: &mut [Block]) {
    for (x, block) in out.iter_mut().enumerate() {
        for (plane, src) in padded.iter().enumerate() {
            let src: &[f32; LANES + 2 * RADIUS] = src[x * LANES..]
                .first_chunk()
                .expect("rows are padded to whole blocks");
            block[plane] = from_fn(|i| {
                let mut sum = src[i + RADIUS] * KERNEL[0];
                for k in 1..=RADIUS {
                    sum = mul_add(src[i + RADIUS - k] + src[i + RADIUS + k], KERNEL[k], sum);
                }
                sum
            });
            if plane < 2 {
                block[4 + plane] = from_fn(|i| src[i + RADIUS]);
            }
        }
    }
}

#[derive(Default)]
struct Sums {
    first: [f64; 3],
    fourth: [f64; 3],
}

/// Vertical pass, error maps and pooling of one output row.
fn pool_row(rows: &[&[Block]; WINDOW], tail: usize, sums: &mut Sums) {
    let blocks = rows[0].len();
    // f32 within a row for full-width vectors, f64 across rows for precision.
    let mut first = [[0.0f32; LANES]; 3];
    let mut fourth = [[0.0f32; LANES]; 3];
    for (x, center) in rows[RADIUS].iter().enumerate() {
        let column: [&Block; WINDOW] = from_fn(|row| &rows[row][x]);
        let [mean_a, mean_b, squares, differences]: [Lane; 4] = from_fn(|plane| {
            let taps: [&Lane; WINDOW] = from_fn(|row| &column[row][plane]);
            from_fn(|i| {
                let mut sum = taps[RADIUS][i] * KERNEL[0];
                for k in 1..=RADIUS {
                    sum = mul_add(taps[RADIUS - k][i] + taps[RADIUS + k][i], KERNEL[k], sum);
                }
                sum
            })
        });
        let [.., a, b] = center;
        let mut maps = [[0.0; LANES]; 3];
        for i in 0..LANES {
            // The reference's 1 - (1 - d²)(2·cov + C2) / (var_a + var_b + C2), with
            // 2·cov = var_a + var_b - var(a - b): one blur less, no cancellation
            // against 1, and exactly 0 for identical images.
            let mean_delta = mean_a[i] - mean_b[i];
            let mean_error = mean_delta * mean_delta;
            let variances = mul_add(
                -mean_b[i],
                mean_b[i],
                mul_add(-mean_a[i], mean_a[i], squares[i]),
            ) + C2;
            let structure = (differences[i] - mean_error) / variances;
            maps[0][i] = mul_add(1.0 - mean_error, structure, mean_error).max(0.0);
            // (1 + edge_b) / (1 + edge_a) - 1: positive is an artifact, negative lost detail.
            let edge_a = (a[i] - mean_a[i]).abs();
            let edge_b = (b[i] - mean_b[i]).abs();
            let edge = (edge_b - edge_a) / (1.0 + edge_a);
            maps[1][i] = edge.max(0.0);
            maps[2][i] = (-edge).max(0.0);
        }
        if x + 1 == blocks {
            for map in &mut maps {
                map[tail..].fill(0.0);
            }
        }
        for ((map, first), fourth) in maps.iter().zip(&mut first).zip(&mut fourth) {
            for i in 0..LANES {
                let square = map[i] * map[i];
                first[i] += map[i];
                fourth[i] = mul_add(square, square, fourth[i]);
            }
        }
    }
    for m in 0..3 {
        sums.first[m] += first[m].iter().copied().map(f64::from).sum::<f64>();
        sums.fourth[m] += fourth[m].iter().copied().map(f64::from).sum::<f64>();
    }
}

fn score_from_loss(loss: f64) -> f64 {
    let s = loss * 0.9562382616834844;
    let s =
        2.326765642916932 * s - 0.020884521182843837 * s * s + 6.248496625763138e-05 * s * s * s;
    // NaN, from float input large enough to overflow, must not read as identical.
    if s <= 0.0 {
        100.0
    } else {
        100.0 - 10.0 * s.powf(0.6276336467831387)
    }
}

/// The sRGB transfer function, extended antisymmetrically below zero.
fn srgb_to_linear(v: f32) -> f32 {
    let a = f64::from(v).abs();
    let linear = if a <= 0.04045 {
        a / 12.92
    } else {
        ((a + 0.055) / 1.055).powf(2.4)
    };
    (linear as f32).copysign(v)
}

/// Linear light to positive Y: `cbrt(v + bias) - cbrt(bias) + 0.01`, with the cube
/// root as a bit-trick seed plus two Halley steps so that it vectorizes.
#[inline(always)]
fn luma(linear: f32) -> f32 {
    let v = (linear + OPSIN_BIAS).max(0.0);
    let halley = |x: f32| {
        let cube = x * x * x;
        x * ((2.0 * v + cube) / (2.0 * cube + v))
    };
    let seed = f32::from_bits(v.to_bits() / 3 + 709_958_130);
    halley(halley(seed)) + LUMA_OFFSET
}

/// Fused only where the target has it; elsewhere `f32::mul_add` is a libm call.
#[inline(always)]
fn mul_add(a: f32, b: f32, c: f32) -> f32 {
    if cfg!(any(target_arch = "aarch64", target_feature = "fma")) {
        a.mul_add(b, c)
    } else {
        a * b + c
    }
}
