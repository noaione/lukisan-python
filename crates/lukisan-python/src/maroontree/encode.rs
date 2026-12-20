//! lukisan entry point for the maroontree AVIF encoder.

use gambaran_dasar::python::YuvLayout;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::gambaran::{Yuv, planes};
use crate::maroontree::config::{MaroontreeSettings, Samples};
use crate::options;

/// Encodes an interleaved pixel buffer into an AVIF file with maroontree.
///
/// 8-bit input is a buffer of bytes, 10 and 12-bit input is a buffer of
/// 16-bit samples holding values in 0..2^depth.
#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_maroontree(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the maroontree options")?;
    let settings = MaroontreeSettings::parse(options_dict)?;
    let expected = settings.check_size(width, height)?;

    let output = if settings.wide() {
        let limit = (1u32 << settings.bit_depth.bits()) - 1;
        buffer::with_u16(py, data, expected, |pixels| {
            // Samples above the depth would wrap inside the transform.
            if pixels.iter().any(|&sample| u32::from(sample) > limit) {
                return Err(PyValueError::new_err(format!(
                    "pixel values must be in 0..={limit} for a {}-bit encode",
                    settings.bit_depth.bits()
                )));
            }
            Ok(settings.encode(Samples::Wide(pixels), width, height))
        })??
    } else {
        buffer::with_u8(py, data, expected, |pixels| {
            settings.encode(Samples::Eight(pixels), width, height)
        })?
    };
    let output = output.map_err(|error| errors::maroontree(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}

/// Encodes the planes of a YUV `gambaran.Image` without converting them.
#[pyfunction]
#[pyo3(signature = (image, options))]
pub(crate) fn encode_maroontree_yuv(
    py: Python<'_>,
    image: &Bound<'_, PyAny>,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the maroontree options")?;
    let mut settings = MaroontreeSettings::parse(options_dict)?;
    let layout: YuvLayout = image.extract()?;
    let yuv = Yuv::of(&layout)?;
    settings.use_planes(&layout, yuv)?;
    let (width, height) = (layout.width as usize, layout.height as usize);
    settings.check_size(width, height)?;

    let output = if settings.wide() {
        let planes = planes(image, &layout, yuv.chroma, buffer::copy_u16)?;
        let limit = (1u32 << settings.bit_depth.bits()) - 1;
        // Samples above the depth would wrap inside the transform.
        if planes.iter().flatten().any(|&v| u32::from(v) > limit) {
            return Err(PyValueError::new_err(format!(
                "pixel values must be in 0..={limit} for a {}-bit encode",
                settings.bit_depth.bits()
            )));
        }
        let encoders = settings.encoders_u16();
        py.detach(|| settings.encode_planes(planes, width, height, encoders))
    } else {
        let planes = planes(image, &layout, yuv.chroma, buffer::copy_u8)?;
        let encoders = MaroontreeSettings::encoders_u8();
        py.detach(|| settings.encode_planes(planes, width, height, encoders))
    };
    let output = output.map_err(|error| errors::maroontree(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}
