//! Safe bridge to libwebp for still images.
//!
//! libwebp-sys compiles the library; every `unsafe` call to it lives here.

mod estimate;

use std::ffi::{CStr, c_int};

use libwebp_sys as ffi;
pub use libwebp_sys::{WebPImageHint as ImageHint, WebPPreset as Preset};
use thiserror::Error;

pub use estimate::{WebpEstimate, estimate_webp, estimate_webp_file};

/// Largest width or height a WebP image can hold.
pub const MAX_DIMENSION: usize = 16_383;

/// Interleaved 8-bit layouts. WebP stores no gray, so gray is expanded to RGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

impl Layout {
    /// Samples per pixel of the input buffer.
    pub fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

/// Encoder settings; `None` keeps what the preset or libwebp chooses.
///
/// The fields are `WebPConfig`'s own, except `passes` (`pass` there).
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub preset: Option<Preset>,
    pub lossless: Option<bool>,
    pub lossless_level: Option<u8>,
    pub quality: Option<f32>,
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
    pub filter_type: Option<u8>,
    pub autofilter: Option<bool>,
    pub sharp_yuv: Option<bool>,
    pub preprocessing: Option<u8>,
    pub partitions: Option<u8>,
    pub partition_limit: Option<u8>,
    pub emulate_jpeg_size: Option<bool>,
    pub low_memory: Option<bool>,
    pub alpha_quality: Option<u8>,
    pub alpha_compression: Option<bool>,
    pub alpha_filtering: Option<u8>,
}

impl Config {
    /// Builds the libwebp configuration: preset first, then the lossless
    /// level, then every explicit field.
    fn build(&self) -> Result<ffi::WebPConfig, WebpError> {
        let mut settings = ffi::WebPConfig::new_with_preset(
            self.preset.unwrap_or(Preset::WEBP_PRESET_DEFAULT),
            75.0,
        )
        .map_err(|()| WebpError::Invalid("libwebp version mismatch"))?;
        if let Some(level) = self.lossless_level {
            // SAFETY: settings is a fully initialised config.
            if unsafe { ffi::WebPConfigLosslessPreset(&mut settings, c_int::from(level)) } == 0 {
                return Err(WebpError::Invalid("lossless_level must be in 0..=9"));
            }
        }
        macro_rules! apply {
            ($($field:ident => $target:ident),* $(,)?) => {$(
                if let Some(value) = self.$field {
                    settings.$target = value.into();
                }
            )*};
        }
        apply!(
            lossless => lossless,
            method => method,
            near_lossless => near_lossless,
            exact => exact,
            threads => thread_level,
            passes => pass,
            qmin => qmin,
            qmax => qmax,
            segments => segments,
            sns_strength => sns_strength,
            filter_strength => filter_strength,
            filter_sharpness => filter_sharpness,
            filter_type => filter_type,
            autofilter => autofilter,
            sharp_yuv => use_sharp_yuv,
            preprocessing => preprocessing,
            partitions => partitions,
            partition_limit => partition_limit,
            emulate_jpeg_size => emulate_jpeg_size,
            low_memory => low_memory,
            alpha_quality => alpha_quality,
            alpha_compression => alpha_compression,
            alpha_filtering => alpha_filtering,
        );
        if let Some(quality) = self.quality {
            settings.quality = quality;
        }
        if let Some(hint) = self.image_hint {
            settings.image_hint = hint;
        }
        if let Some(size) = self.target_size {
            settings.target_size = c_int::try_from(size)
                .map_err(|_| WebpError::Invalid("target_size is too large"))?;
        }
        if let Some(psnr) = self.target_psnr {
            settings.target_PSNR = psnr;
        }
        // One pass cannot search for a target; cwebp uses six in that case.
        if self.passes.is_none() && (self.target_size.is_some() || self.target_psnr.is_some()) {
            settings.pass = 6;
        }
        // SAFETY: settings is a fully initialised config.
        if unsafe { ffi::WebPValidateConfig(&settings) } == 0 {
            return Err(WebpError::Invalid("libwebp rejected the configuration"));
        }
        Ok(settings)
    }
}

/// Container metadata; any of these switches the file to the extended format.
#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
}

/// Failures from libwebp or from the input checks.
#[derive(Debug, Error)]
pub enum WebpError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("libwebp failed: {0}")]
    Encoder(String),
    /// Reading a WebP file failed.
    #[error("{message}")]
    Io {
        /// The kind of the underlying `std::io::Error`.
        kind: std::io::ErrorKind,
        /// The operating system's message.
        message: String,
    },
}

impl From<std::io::Error> for WebpError {
    fn from(error: std::io::Error) -> Self {
        Self::Io {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

/// Version of the compiled libwebp encoder.
pub fn version() -> String {
    // SAFETY: takes no arguments and reads a compile-time constant.
    let packed = unsafe { ffi::WebPGetEncoderVersion() };
    format!(
        "{}.{}.{}",
        packed >> 16,
        (packed >> 8) & 0xFF,
        packed & 0xFF
    )
}

/// Frees the planes libwebp allocated for a picture.
struct Picture(ffi::WebPPicture);

impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: the picture was initialised by libwebp; freeing is idempotent.
        unsafe { ffi::WebPPictureFree(&mut self.0) }
    }
}

/// Owns the growing output buffer of an encode.
struct Writer(ffi::WebPMemoryWriter);

impl Drop for Writer {
    fn drop(&mut self) {
        // SAFETY: initialised by WebPMemoryWriterInit before this is built.
        unsafe { ffi::WebPMemoryWriterClear(&mut self.0) }
    }
}

/// Encodes one interleaved 8-bit image into a WebP file.
pub fn encode(
    pixels: &[u8],
    width: usize,
    height: usize,
    layout: Layout,
    config: &Config,
    metadata: &Metadata,
) -> Result<Vec<u8>, WebpError> {
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(WebpError::Invalid("width and height must be in 1..=16383"));
    }
    if pixels.len() != width * height * layout.channels() {
        return Err(WebpError::Invalid(
            "the pixel buffer does not match the size",
        ));
    }

    let settings = config.build()?;

    let expanded;
    let (data, channels) = match layout {
        Layout::Rgb => (pixels, 3),
        Layout::Rgba => (pixels, 4),
        Layout::Gray => {
            expanded = pixels.iter().flat_map(|&y| [y, y, y]).collect::<Vec<_>>();
            (expanded.as_slice(), 3)
        }
        Layout::GrayAlpha => {
            expanded = pixels
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|&[y, a]| [y, y, y, a])
                .collect::<Vec<_>>();
            (expanded.as_slice(), 4)
        }
    };

    let mut picture = Picture(
        ffi::WebPPicture::new().map_err(|()| WebpError::Invalid("libwebp version mismatch"))?,
    );
    // Import as ARGB; WebPEncode converts to YUV itself, honouring sharp_yuv.
    picture.0.use_argb = 1;
    picture.0.width = width as c_int;
    picture.0.height = height as c_int;
    let stride = (width * channels) as c_int;
    // SAFETY: data holds height rows of stride bytes, checked above.
    let imported = unsafe {
        if channels == 3 {
            ffi::WebPPictureImportRGB(&mut picture.0, data.as_ptr(), stride)
        } else {
            ffi::WebPPictureImportRGBA(&mut picture.0, data.as_ptr(), stride)
        }
    };
    if imported == 0 {
        return Err(failure(&picture.0));
    }

    finish(picture, &settings, metadata)
}

/// Encodes ready 4:2:0 planes into a lossy WebP file without converting them.
///
/// The planes are BT.601 limited range with centred chroma, which is what WebP
/// stores. libwebp may rewrite the colour of fully transparent pixels in place.
pub fn encode_yuv420(
    [y, u, v, alpha]: &mut [Vec<u8>; 4],
    width: usize,
    height: usize,
    config: &Config,
    metadata: &Metadata,
) -> Result<Vec<u8>, WebpError> {
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(WebpError::Invalid("width and height must be in 1..=16383"));
    }
    let luma = width * height;
    let chroma = width.div_ceil(2) * height.div_ceil(2);
    if y.len() != luma
        || u.len() != chroma
        || v.len() != chroma
        || !(alpha.is_empty() || alpha.len() == luma)
    {
        return Err(WebpError::Invalid("a plane does not match the size"));
    }
    let settings = config.build()?;
    if settings.lossless != 0 {
        return Err(WebpError::Invalid("lossless WebP takes RGB, not planes"));
    }

    let mut picture = Picture(
        ffi::WebPPicture::new().map_err(|()| WebpError::Invalid("libwebp version mismatch"))?,
    );
    picture.0.use_argb = 0;
    picture.0.width = width as c_int;
    picture.0.height = height as c_int;
    picture.0.y = y.as_mut_ptr();
    picture.0.u = u.as_mut_ptr();
    picture.0.v = v.as_mut_ptr();
    picture.0.y_stride = width as c_int;
    picture.0.uv_stride = width.div_ceil(2) as c_int;
    if alpha.is_empty() {
        picture.0.colorspace = ffi::WebPEncCSP::WEBP_YUV420;
    } else {
        picture.0.colorspace = ffi::WebPEncCSP::WEBP_YUV420A;
        picture.0.a = alpha.as_mut_ptr();
        picture.0.a_stride = width as c_int;
    }
    // The planes stay borrowed until finish has dropped the picture.
    finish(picture, &settings, metadata)
}

/// Encodes a filled picture and adds the metadata.
fn finish(
    mut picture: Picture,
    settings: &ffi::WebPConfig,
    metadata: &Metadata,
) -> Result<Vec<u8>, WebpError> {
    // SAFETY: WebPMemoryWriterInit initialises every field of the zeroed struct.
    let mut writer = Writer(unsafe {
        let mut writer = std::mem::zeroed();
        ffi::WebPMemoryWriterInit(&mut writer);
        writer
    });
    picture.0.writer = Some(ffi::WebPMemoryWrite);
    picture.0.custom_ptr = (&raw mut writer.0).cast();
    // SAFETY: config and picture are initialised, and the writer outlives the call.
    if unsafe { ffi::WebPEncode(settings, &mut picture.0) } == 0 {
        return Err(failure(&picture.0));
    }
    // SAFETY: after a successful encode mem points at size written bytes.
    let image = unsafe { std::slice::from_raw_parts(writer.0.mem, writer.0.size) };

    attach(image, metadata)
}

fn failure(picture: &ffi::WebPPicture) -> WebpError {
    WebpError::Encoder(format!("{:?}", picture.error_code))
}

/// Frees a mux object.
struct Mux(*mut ffi::WebPMux);

impl Drop for Mux {
    fn drop(&mut self) {
        // SAFETY: the pointer came from WebPMuxNew; null is accepted.
        unsafe { ffi::WebPMuxDelete(self.0) }
    }
}

/// Rewraps the encoded image with the requested metadata chunks.
fn attach(image: &[u8], metadata: &Metadata) -> Result<Vec<u8>, WebpError> {
    let chunks: [(&CStr, &Option<Vec<u8>>); 3] = [
        (c"ICCP", &metadata.icc_profile),
        (c"EXIF", &metadata.exif),
        (c"XMP ", &metadata.xmp),
    ];
    if chunks.iter().all(|(_, chunk)| chunk.is_none()) {
        return Ok(image.to_vec());
    }
    let borrow = |bytes: &[u8]| ffi::WebPData {
        bytes: bytes.as_ptr(),
        size: bytes.len(),
    };
    let check = |status: ffi::WebPMuxError| match status {
        ffi::WebPMuxError::WEBP_MUX_OK => Ok(()),
        error => Err(WebpError::Encoder(format!("{error:?}"))),
    };

    let mux = Mux(ffi::WebPMuxNew());
    if mux.0.is_null() {
        return Err(WebpError::Encoder("WEBP_MUX_MEMORY_ERROR".into()));
    }
    let mut assembled = ffi::WebPData::default();
    // SAFETY: the mux is live, and with copy_data = 0 every borrowed slice
    // outlives it: image and metadata are borrowed for this whole function.
    unsafe {
        check(ffi::WebPMuxSetImage(mux.0, &borrow(image), 0))?;
        for (name, chunk) in chunks {
            if let Some(bytes) = chunk {
                check(ffi::WebPMuxSetChunk(
                    mux.0,
                    name.as_ptr(),
                    &borrow(bytes),
                    0,
                ))?;
            }
        }
        check(ffi::WebPMuxAssemble(mux.0, &mut assembled))?;
        let output = std::slice::from_raw_parts(assembled.bytes, assembled.size).to_vec();
        ffi::WebPDataClear(&mut assembled);
        Ok(output)
    }
}
