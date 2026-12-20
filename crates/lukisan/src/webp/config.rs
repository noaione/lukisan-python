//! Options and validated encoder for WebP (libwebp) encoding.

use libwebp_bridge::{Config, ImageHint, Layout, MAX_DIMENSION, Metadata, Preset, WebpError};

use crate::pixels::{SampleType, check_sample_count};
use crate::yuv::{YuvChroma, YuvDescriptor, YuvSubsampling, check_plane_lengths};
use crate::{Error, Result};

/// Lossy deblocking filter type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebpFilterType {
    Simple = 0,
    Strong = 1,
}

/// Lossy alpha plane filtering mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebpAlphaFiltering {
    None = 0,
    Fast = 1,
    Best = 2,
}

/// Options for one WebP encode.
#[derive(Debug, Clone)]
pub struct WebpOptions {
    pub format: Layout,
    pub preset: Option<Preset>,
    pub quality: Option<f32>,
    pub lossless: Option<bool>,
    pub lossless_level: Option<u8>,
    pub method: Option<u8>,
    pub near_lossless: Option<u8>,
    pub image_hint: Option<ImageHint>,
    pub exact: Option<bool>,
    pub threads: Option<bool>,
    pub target_size: Option<u32>,
    pub target_psnr: Option<f32>,
    pub passes: Option<u8>,
    pub qmin: Option<u8>,
    pub qmax: Option<u8>,
    pub segments: Option<u8>,
    pub sns_strength: Option<u8>,
    pub filter_strength: Option<u8>,
    pub filter_sharpness: Option<u8>,
    pub filter_type: Option<WebpFilterType>,
    pub autofilter: Option<bool>,
    pub sharp_yuv: Option<bool>,
    pub preprocessing: Option<u8>,
    pub partitions: Option<u8>,
    pub partition_limit: Option<u8>,
    pub emulate_jpeg_size: Option<bool>,
    pub low_memory: Option<bool>,
    pub alpha_quality: Option<u8>,
    pub alpha_compression: Option<bool>,
    pub alpha_filtering: Option<WebpAlphaFiltering>,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
}

impl Default for WebpOptions {
    fn default() -> Self {
        Self {
            format: Layout::Rgb,
            preset: None,
            quality: None,
            lossless: None,
            lossless_level: None,
            method: None,
            near_lossless: None,
            image_hint: None,
            exact: None,
            threads: None,
            target_size: None,
            target_psnr: None,
            passes: None,
            qmin: None,
            qmax: None,
            segments: None,
            sns_strength: None,
            filter_strength: None,
            filter_sharpness: None,
            filter_type: None,
            autofilter: None,
            sharp_yuv: None,
            preprocessing: None,
            partitions: None,
            partition_limit: None,
            emulate_jpeg_size: None,
            low_memory: None,
            alpha_quality: None,
            alpha_compression: None,
            alpha_filtering: None,
            icc_profile: None,
            exif: None,
            xmp: None,
        }
    }
}

impl WebpOptions {
    /// Creates default options for the given pixel format.
    #[must_use]
    pub fn new(format: Layout) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_format(mut self, format: Layout) -> Self {
        self.format = format;
        self
    }

    #[must_use]
    pub fn with_quality(mut self, quality: f32) -> Self {
        self.quality = Some(quality);
        self
    }

    #[must_use]
    pub fn with_lossless(mut self, lossless: bool) -> Self {
        self.lossless = Some(lossless);
        self
    }

    #[must_use]
    pub fn with_icc_profile(mut self, icc_profile: Vec<u8>) -> Self {
        self.icc_profile = Some(icc_profile);
        self
    }

    #[must_use]
    pub fn with_exif(mut self, exif: Vec<u8>) -> Self {
        self.exif = Some(exif);
        self
    }

    #[must_use]
    pub fn with_xmp(mut self, xmp: Vec<u8>) -> Self {
        self.xmp = Some(xmp);
        self
    }
}

fn check_range(key: &str, value: Option<u8>, min: u8, max: u8) -> Result<()> {
    if let Some(v) = value
        && !(min..=max).contains(&v)
    {
        return Err(Error::invalid(format!(
            "option '{key}' must be in {min}..={max}"
        )));
    }
    Ok(())
}

pub(crate) fn map_webp_error(error: WebpError) -> Error {
    match error {
        WebpError::Io { kind, message } => Error::Io { kind, message },
        other => Error::Webp(other.to_string()),
    }
}

/// Validated WebP encoder.
pub struct WebpEncoder {
    layout: Layout,
    config: Config,
    metadata: Metadata,
}

impl WebpEncoder {
    /// Validates `options` and constructs a reusable WebP encoder.
    pub fn new(options: WebpOptions) -> Result<Self> {
        if options
            .quality
            .is_some_and(|quality| !(0.0..=100.0).contains(&quality))
        {
            return Err(Error::invalid("option 'quality' must be in 0..=100"));
        }
        check_range("lossless_level", options.lossless_level, 0, 9)?;
        if options.lossless_level.is_some() && options.lossless == Some(false) {
            return Err(Error::invalid(
                "option 'lossless_level' contradicts lossless=False",
            ));
        }
        let lossless = options.lossless == Some(true) || options.lossless_level.is_some();
        // libwebp ignores these silently, which would look like they worked.
        if lossless {
            let lossy_only: [(&str, bool); 21] = [
                ("preset", options.preset.is_some()),
                ("target_size", options.target_size.is_some()),
                ("target_psnr", options.target_psnr.is_some()),
                ("passes", options.passes.is_some()),
                ("qmin", options.qmin.is_some()),
                ("qmax", options.qmax.is_some()),
                ("segments", options.segments.is_some()),
                ("sns_strength", options.sns_strength.is_some()),
                ("filter_strength", options.filter_strength.is_some()),
                ("filter_sharpness", options.filter_sharpness.is_some()),
                ("filter_type", options.filter_type.is_some()),
                ("autofilter", options.autofilter.is_some()),
                ("sharp_yuv", options.sharp_yuv.is_some()),
                ("preprocessing", options.preprocessing.is_some()),
                ("partitions", options.partitions.is_some()),
                ("partition_limit", options.partition_limit.is_some()),
                ("emulate_jpeg_size", options.emulate_jpeg_size.is_some()),
                ("low_memory", options.low_memory.is_some()),
                ("alpha_quality", options.alpha_quality.is_some()),
                ("alpha_compression", options.alpha_compression.is_some()),
                ("alpha_filtering", options.alpha_filtering.is_some()),
            ];
            for (name, present) in lossy_only {
                if present {
                    return Err(Error::invalid(format!(
                        "option '{name}' only applies to lossy images"
                    )));
                }
            }
        } else {
            let lossless_only: [(&str, bool); 2] = [
                ("near_lossless", options.near_lossless.is_some()),
                ("image_hint", options.image_hint.is_some()),
            ];
            for (name, present) in lossless_only {
                if present {
                    return Err(Error::invalid(format!(
                        "option '{name}' only applies to lossless images"
                    )));
                }
            }
        }

        if options
            .target_size
            .is_some_and(|size| size == 0 || i32::try_from(size).is_err())
        {
            return Err(Error::invalid(
                "option 'target_size' must be in 1..=2147483647",
            ));
        }
        if options
            .target_psnr
            .is_some_and(|psnr| !(psnr > 0.0 && psnr <= 100.0))
        {
            return Err(Error::invalid(
                "option 'target_psnr' must be above 0 and at most 100",
            ));
        }
        if options.target_size.is_some() && options.target_psnr.is_some() {
            return Err(Error::invalid(
                "pass either 'target_size' or 'target_psnr', not both",
            ));
        }
        check_range("method", options.method, 0, 6)?;
        check_range("near_lossless", options.near_lossless, 0, 100)?;
        check_range("passes", options.passes, 1, 10)?;
        check_range("qmin", options.qmin, 0, 100)?;
        check_range("qmax", options.qmax, 0, 100)?;
        if options.qmin.unwrap_or(0) > options.qmax.unwrap_or(100) {
            return Err(Error::invalid("option 'qmin' must not exceed 'qmax'"));
        }
        check_range("segments", options.segments, 1, 4)?;
        check_range("sns_strength", options.sns_strength, 0, 100)?;
        check_range("filter_strength", options.filter_strength, 0, 100)?;
        check_range("filter_sharpness", options.filter_sharpness, 0, 7)?;
        check_range("preprocessing", options.preprocessing, 0, 7)?;
        check_range("partitions", options.partitions, 0, 3)?;
        check_range("partition_limit", options.partition_limit, 0, 100)?;
        check_range("alpha_quality", options.alpha_quality, 0, 100)?;

        Ok(Self {
            layout: options.format,
            config: Config {
                preset: options.preset,
                lossless: options.lossless,
                lossless_level: options.lossless_level,
                quality: options.quality,
                method: options.method,
                near_lossless: options.near_lossless,
                image_hint: options.image_hint,
                exact: options.exact,
                threads: options.threads,
                target_size: options.target_size,
                target_psnr: options.target_psnr,
                passes: options.passes,
                qmin: options.qmin,
                qmax: options.qmax,
                segments: options.segments,
                sns_strength: options.sns_strength,
                filter_strength: options.filter_strength,
                filter_sharpness: options.filter_sharpness,
                filter_type: options.filter_type.map(|value| value as u8),
                autofilter: options.autofilter,
                sharp_yuv: options.sharp_yuv,
                preprocessing: options.preprocessing,
                partitions: options.partitions,
                partition_limit: options.partition_limit,
                emulate_jpeg_size: options.emulate_jpeg_size,
                low_memory: options.low_memory,
                alpha_quality: options.alpha_quality,
                alpha_compression: options.alpha_compression,
                alpha_filtering: options.alpha_filtering.map(|value| value as u8),
            },
            metadata: Metadata {
                icc_profile: options.icc_profile,
                exif: options.exif,
                xmp: options.xmp,
            },
        })
    }

    /// Configured pixel format.
    #[must_use]
    pub const fn format(&self) -> Layout {
        self.layout
    }

    /// Accepts only the planes lossy WebP stores, since nothing is converted.
    pub fn check_yuv_planes(&self, descriptor: &YuvDescriptor) -> Result<()> {
        let refuse = |why: &str| {
            Err(Error::invalid(format!(
                "{why}; call image.convert(\"RGB\") first"
            )))
        };
        if self.config.lossless == Some(true) || self.config.lossless_level.is_some() {
            return refuse("lossless WebP cannot take YUV planes");
        }
        // These tune the RGB to YUV conversion, which does not happen here.
        if self.config.sharp_yuv.is_some() || self.config.preprocessing.is_some_and(|v| v & 4 != 0)
        {
            return Err(Error::invalid("sharp conversion only applies to RGB input"));
        }
        // A file that states nothing is full range, which WebP cannot say.
        let bt601_limited = matches!(descriptor.cicp, Some((_, _, 2 | 5 | 6, false)));
        if descriptor.bit_depth != 8
            || descriptor.subsampling != YuvSubsampling::S420
            || descriptor.chroma_site != Some((0.5, 0.5))
            || !bt601_limited
        {
            return refuse(
                "WebP only takes 8-bit 4:2:0 BT.601 limited range planes with centred chroma",
            );
        }
        Ok(())
    }

    /// Validates dimensions and returns the expected sample count.
    pub fn expected_samples(&self, width: usize, height: usize) -> Result<usize> {
        if width == 0 || height == 0 {
            return Err(Error::invalid("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(Error::invalid(format!(
                "image dimensions must not exceed {MAX_DIMENSION}"
            )));
        }
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(self.layout.channels()))
            .ok_or_else(|| Error::invalid("width * height * channels overflows"))
    }

    /// Encodes an interleaved 8-bit buffer into a WebP file.
    pub fn encode(&self, pixels: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
        let expected = self.expected_samples(width, height)?;
        check_sample_count(pixels.len(), expected, SampleType::U8.label())?;
        libwebp_bridge::encode(
            pixels,
            width,
            height,
            self.layout,
            &self.config,
            &self.metadata,
        )
        .map_err(map_webp_error)
    }

    /// Encodes ready 8-bit 4:2:0 BT.601 limited-range planes into a lossy WebP file.
    ///
    /// libwebp may rewrite fully transparent pixel colours in place.
    pub fn encode_yuv(
        &self,
        descriptor: &YuvDescriptor,
        mut planes: [Vec<u8>; 4],
    ) -> Result<Vec<u8>> {
        self.check_yuv_planes(descriptor)?;
        self.expected_samples(descriptor.width, descriptor.height)?;
        check_plane_lengths(&planes, descriptor, YuvChroma::S420)?;
        libwebp_bridge::encode_yuv420(
            &mut planes,
            descriptor.width,
            descriptor.height,
            &self.config,
            &self.metadata,
        )
        .map_err(map_webp_error)
    }
}
