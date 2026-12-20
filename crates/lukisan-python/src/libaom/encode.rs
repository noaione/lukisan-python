//! lukisan-python entry point for libaom AVIF encoding.

use gambaran_dasar::python::YuvLayout;
use lukisan::YuvSamples;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::gambaran::{copy_yuv_planes, yuv_descriptor};
use crate::libaom::config;
use crate::options;

#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_libaom(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the libaom options")?;
    let encoder = config::parse_encoder(py, options_dict)?;
    let expected = encoder
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;

    let output = if encoder.is_wide() {
        buffer::with_u16(py, data, expected, |pixels| {
            encoder.encode_u16(pixels, width, height)
        })?
    } else {
        buffer::with_u8(py, data, expected, |pixels| {
            encoder.encode_u8(pixels, width, height)
        })?
    };
    let output = output.map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &output).unbind())
}

#[pyfunction]
#[pyo3(signature = (image, options))]
pub(crate) fn encode_libaom_yuv(
    py: Python<'_>,
    image: &Bound<'_, PyAny>,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the libaom options")?;
    let mut encoder = config::parse_encoder(py, options_dict)?;
    let layout: YuvLayout = image.extract()?;
    let descriptor = yuv_descriptor(&layout)?;
    let yuv = encoder
        .use_yuv_planes(&descriptor)
        .map_err(|error| errors::map_error(py, error))?;
    encoder
        .expected_samples(descriptor.width, descriptor.height)
        .map_err(|error| errors::map_error(py, error))?;

    let samples = if encoder.is_wide() {
        YuvSamples::U16(copy_yuv_planes(
            image,
            &layout,
            yuv.chroma,
            buffer::copy_u16,
        )?)
    } else {
        YuvSamples::U8(copy_yuv_planes(
            image,
            &layout,
            yuv.chroma,
            buffer::copy_u8,
        )?)
    };
    let output = py
        .detach(|| encoder.encode_planes(&descriptor, yuv.chroma, samples))
        .map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &output).unbind())
}

#[pyfunction]
pub(crate) fn libaom_version() -> String {
    lukisan::libaom::version()
}
