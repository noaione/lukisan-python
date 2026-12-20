//! Reading the layout of a `gambaran.Image`; its pixels arrive through the
//! buffer protocol like any other input.

use gambaran_dasar::python::YuvLayout;
use lukisan::{YuvChroma, YuvDescriptor, YuvSubsampling};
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

/// Converts a `gambaran_dasar::python::YuvLayout` into a [`YuvDescriptor`].
pub(crate) fn yuv_descriptor(layout: &YuvLayout) -> PyResult<YuvDescriptor> {
    let subsampling = YuvSubsampling::parse(&layout.subsampling).ok_or_else(|| {
        PyValueError::new_err(format!(
            "AV1 has no {} chroma; call image.convert() first",
            layout.subsampling
        ))
    })?;
    Ok(YuvDescriptor {
        width: layout.width as usize,
        height: layout.height as usize,
        bit_depth: layout.bit_depth,
        alpha: layout.alpha,
        subsampling,
        chroma_site: layout.chroma_site,
        cicp: layout.cicp,
    })
}

/// Copies Y, U, V and alpha out of `image.planes`; alpha stays empty without one.
pub(crate) fn copy_yuv_planes<T>(
    image: &Bound<'_, PyAny>,
    layout: &YuvLayout,
    chroma: YuvChroma,
    copy: fn(&Bound<'_, PyAny>, usize, &str) -> PyResult<Vec<T>>,
) -> PyResult<[Vec<T>; 4]> {
    let planes: Vec<Bound<'_, PyAny>> = image.getattr("planes")?.extract()?;
    if planes.len() != 3 + usize::from(layout.alpha) {
        return Err(PyValueError::new_err("the image has the wrong plane count"));
    }
    let (width, height) = (layout.width as usize, layout.height as usize);
    let luma = width * height;
    let chroma_len = chroma.plane_samples(width, height);
    let mut copied: [Vec<T>; 4] = Default::default();
    for ((target, plane), size) in copied
        .iter_mut()
        .zip(&planes)
        .zip([luma, chroma_len, chroma_len, luma])
    {
        *target = copy(plane, size, "a YUV plane")?;
    }
    Ok(copied)
}
