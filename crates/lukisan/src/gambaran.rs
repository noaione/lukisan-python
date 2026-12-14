//! Reading the layout of a `gambaran.Image`; its pixels arrive through the
//! buffer protocol like any other input.

use gambaran_dasar::python::YuvLayout;
use pyo3::exceptions::{PyAttributeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

type Layout<'py> = (
    u32,
    u32,
    String,
    u8,
    bool,
    bool,
    Option<Bound<'py, PyBytes>>,
    Option<Bound<'py, PyBytes>>,
);

struct ImageLayout {
    width: u32,
    height: u32,
    mode: String,
    bit_depth: u8,
    float: bool,
    signed: bool,
    icc_profile: Option<Vec<u8>>,
    exif: Option<Vec<u8>>,
}

/// `(width, height, mode, bit_depth, float, signed, icc_profile, exif)`.
#[pyfunction]
pub(crate) fn gambaran_layout<'py>(image: &Bound<'py, PyAny>) -> PyResult<Layout<'py>> {
    let py = image.py();
    let layout = extract_layout(image).map_err(|error: PyErr| {
        if error.is_instance_of::<PyAttributeError>(py) {
            PyTypeError::new_err("expected a gambaran.Image")
        } else {
            error
        }
    })?;
    let bytes = |data: Option<Vec<u8>>| data.map(|data| PyBytes::new(py, &data));
    Ok((
        layout.width,
        layout.height,
        layout.mode,
        layout.bit_depth,
        layout.float,
        layout.signed,
        bytes(layout.icc_profile),
        bytes(layout.exif),
    ))
}

fn extract_layout(image: &Bound<'_, PyAny>) -> PyResult<ImageLayout> {
    let mode: String = image.getattr("mode")?.extract()?;
    if !matches!(
        mode.as_str(),
        "L" | "I;16"
            | "I;16S"
            | "I;32"
            | "I;32S"
            | "I"
            | "F"
            | "LA"
            | "RGB"
            | "RGBA"
            | "CMYK"
            | "CMYKA"
    ) {
        return Err(PyValueError::new_err(format!(
            "a {mode} image is not one interleaved buffer; call convert() first"
        )));
    }
    Ok(ImageLayout {
        width: image.getattr("width")?.extract()?,
        height: image.getattr("height")?.extract()?,
        bit_depth: image.getattr("bit_depth")?.extract()?,
        float: image.getattr("is_float")?.extract()?,
        signed: matches!(mode.as_str(), "I;16S" | "I;32S" | "I"),
        mode,
        icc_profile: image.getattr("icc_profile")?.extract()?,
        exif: image.getattr("exif")?.extract()?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Chroma {
    S420,
    S422,
    S444,
}

/// How the AVIF encoders have to describe YUV planes they code as they are.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Yuv {
    pub(crate) chroma: Chroma,
    /// AV1 chroma_sample_position: 0 unknown, 1 left, 2 top left.
    pub(crate) position: u8,
    pub(crate) primaries: u8,
    pub(crate) transfer: u8,
    pub(crate) matrix: u8,
    pub(crate) full_range: bool,
}

impl Yuv {
    pub(crate) fn of(layout: &YuvLayout) -> PyResult<Self> {
        if !matches!(layout.bit_depth, 8 | 10 | 12) {
            return Err(PyValueError::new_err(format!(
                "AV1 cannot take {}-bit YUV images",
                layout.bit_depth
            )));
        }
        let chroma = match layout.subsampling.as_str() {
            "4:2:0" => Chroma::S420,
            "4:2:2" => Chroma::S422,
            "4:4:4" => Chroma::S444,
            other => {
                return Err(PyValueError::new_err(format!(
                    "AV1 has no {other} chroma; call image.convert() first"
                )));
            }
        };
        let site = layout.chroma_site.unwrap_or_default();
        // AV1 cannot say chroma sits right of or below its luma, as flips leave it.
        if site.0 > 0.5 || site.1 > 0.5 {
            return Err(PyValueError::new_err(
                "AV1 cannot describe this chroma position; call image.convert(\"RGB\") first",
            ));
        }
        // Only 4:2:0 has a field. Centred chroma has no code and stays unknown, as libavif does.
        let position = match site {
            (0.0, 0.5) if chroma == Chroma::S420 => 1,
            (0.0, 0.0) if chroma == Chroma::S420 => 2,
            _ => 0,
        };
        // Unstated colour is what the interleaved paths write: sRGB with bt.601.
        let (primaries, transfer, matrix, full_range) = layout.cicp.unwrap_or((1, 13, 6, true));
        if matrix == 0 && chroma != Chroma::S444 {
            return Err(PyValueError::new_err("the identity matrix needs 4:4:4"));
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

/// Copies Y, U, V and alpha out of `image.planes`; alpha stays empty without one.
pub(crate) fn planes<T>(
    image: &Bound<'_, PyAny>,
    layout: &YuvLayout,
    chroma: Chroma,
    copy: fn(&Bound<'_, PyAny>, usize, &str) -> PyResult<Vec<T>>,
) -> PyResult<[Vec<T>; 4]> {
    let planes: Vec<Bound<'_, PyAny>> = image.getattr("planes")?.extract()?;
    if planes.len() != 3 + usize::from(layout.alpha) {
        return Err(PyValueError::new_err("the image has the wrong plane count"));
    }
    let (width, height) = (layout.width as usize, layout.height as usize);
    let luma = width * height;
    let chroma = match chroma {
        Chroma::S420 => width.div_ceil(2) * height.div_ceil(2),
        Chroma::S422 => width.div_ceil(2) * height,
        Chroma::S444 => luma,
    };
    let mut copied: [Vec<T>; 4] = Default::default();
    for ((target, plane), size) in copied
        .iter_mut()
        .zip(&planes)
        .zip([luma, chroma, chroma, luma])
    {
        *target = copy(plane, size, "a YUV plane")?;
    }
    Ok(copied)
}
