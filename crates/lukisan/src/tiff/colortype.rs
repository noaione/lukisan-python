//! Colour types the image-tiff crate has no built-in for: gray with alpha, and
//! signed or 32-bit integer channels. Its `extra_samples` helper is not a
//! substitute for the first: the predictor would still step one sample at a
//! time and corrupt the image.

use tiff::encoder::colortype::ColorType;
use tiff::tags::{PhotometricInterpretation, SampleFormat};

macro_rules! gray_alpha {
    ($name:ident, $sample:ty, $bits:literal, $format:ident, $predict:item) => {
        pub(super) struct $name;

        impl ColorType for $name {
            type Inner = $sample;
            const TIFF_VALUE: PhotometricInterpretation = PhotometricInterpretation::BlackIsZero;
            const BITS_PER_SAMPLE: &'static [u16] = &[$bits, $bits];
            const SAMPLE_FORMAT: &'static [SampleFormat] = &[SampleFormat::$format; 2];

            $predict
        }
    };
}

macro_rules! gray_alpha_integer {
    ($name:ident, $sample:ty, $bits:literal, $format:ident) => {
        gray_alpha!(
            $name,
            $sample,
            $bits,
            $format,
            fn horizontal_predict(row: &[$sample], result: &mut Vec<$sample>) {
                result.extend_from_slice(&row[..2]);
                result.extend(
                    row.iter()
                        .zip(&row[2..])
                        .map(|(previous, current)| current.wrapping_sub(*previous)),
                );
            }
        );
    };
}

gray_alpha_integer!(GrayAlpha8, u8, 8, Uint);
gray_alpha_integer!(GrayAlpha16, u16, 16, Uint);
gray_alpha_integer!(GrayAlpha32, u32, 32, Uint);
gray_alpha_integer!(GrayAlphaI8, i8, 8, Int);
gray_alpha_integer!(GrayAlphaI16, i16, 16, Int);
gray_alpha_integer!(GrayAlphaI32, i32, 32, Int);
gray_alpha!(
    GrayAlpha32Float,
    f32,
    32,
    IEEEFP,
    // image-tiff rejects the horizontal predictor for float before calling this.
    fn horizontal_predict(_: &[f32], _: &mut Vec<f32>) {
        unreachable!()
    }
);

macro_rules! signed_channels {
    ($name:ident, $sample:ty, $bits:literal, $channels:literal, $photometric:ident) => {
        pub(super) struct $name;

        impl ColorType for $name {
            type Inner = $sample;
            const TIFF_VALUE: PhotometricInterpretation = PhotometricInterpretation::$photometric;
            const BITS_PER_SAMPLE: &'static [u16] = &[$bits; $channels];
            const SAMPLE_FORMAT: &'static [SampleFormat] = &[SampleFormat::Int; $channels];

            fn horizontal_predict(row: &[$sample], result: &mut Vec<$sample>) {
                result.extend_from_slice(&row[..$channels]);
                result.extend(
                    row.iter()
                        .zip(&row[$channels..])
                        .map(|(previous, current)| current.wrapping_sub(*previous)),
                );
            }
        }
    };
}

signed_channels!(RGBI8, i8, 8, 3, RGB);
signed_channels!(RGBI16, i16, 16, 3, RGB);
signed_channels!(RGBI32, i32, 32, 3, RGB);
signed_channels!(RGBAI8, i8, 8, 4, RGB);
signed_channels!(RGBAI16, i16, 16, 4, RGB);
signed_channels!(RGBAI32, i32, 32, 4, RGB);
signed_channels!(CMYKI8, i8, 8, 4, CMYK);
signed_channels!(CMYKI16, i16, 16, 4, CMYK);
signed_channels!(CMYKI32, i32, 32, 4, CMYK);
