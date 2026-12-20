//! lukisan-python entry point for WebP encoding.

use gambaran_dasar::python::YuvLayout;
use lukisan::YuvChroma;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::gambaran::{copy_yuv_planes, yuv_descriptor};
use crate::options;
use crate::webp::config;

#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_webp(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the webp options")?;
    let encoder = config::parse_encoder(py, options_dict)?;
    let expected = encoder
        .expected_samples(width, height)
        .map_err(|error| errors::map_error(py, error))?;

    let output = buffer::with_u8(py, data, expected, |pixels| {
        encoder.encode(pixels, width, height)
    })?;
    let output = output.map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &output).unbind())
}

#[pyfunction]
#[pyo3(signature = (image, options))]
pub(crate) fn encode_webp_yuv(
    py: Python<'_>,
    image: &Bound<'_, PyAny>,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the webp options")?;
    let encoder = config::parse_encoder(py, options_dict)?;
    let layout: YuvLayout = image.extract()?;
    let descriptor = yuv_descriptor(&layout)?;
    encoder
        .check_yuv_planes(&descriptor)
        .map_err(|error| errors::map_error(py, error))?;
    encoder
        .expected_samples(descriptor.width, descriptor.height)
        .map_err(|error| errors::map_error(py, error))?;

    let planes = copy_yuv_planes(image, &layout, YuvChroma::S420, buffer::copy_u8)?;
    let output = py
        .detach(|| encoder.encode_yuv(&descriptor, planes))
        .map_err(|error| errors::map_error(py, error))?;
    Ok(PyBytes::new(py, &output).unbind())
}
