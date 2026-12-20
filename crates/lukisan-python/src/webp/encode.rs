//! lukisan entry point for the libwebp WebP encoder.

use gambaran_dasar::python::YuvLayout;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::gambaran::{Chroma, planes};
use crate::options;
use crate::webp::config::WebpSettings;

/// Encodes an interleaved 8-bit pixel buffer into a WebP file.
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
    let settings = WebpSettings::parse(options_dict)?;
    let expected = settings.check_size(width, height)?;

    let output = buffer::with_u8(py, data, expected, |pixels| {
        libwebp_bridge::encode(
            pixels,
            width,
            height,
            settings.layout,
            &settings.config,
            &settings.metadata,
        )
    })?;
    let output = output.map_err(|error| errors::webp(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}

/// Encodes the planes of a YUV `gambaran.Image` without converting them.
#[pyfunction]
#[pyo3(signature = (image, options))]
pub(crate) fn encode_webp_yuv(
    py: Python<'_>,
    image: &Bound<'_, PyAny>,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the webp options")?;
    let settings = WebpSettings::parse(options_dict)?;
    let layout: YuvLayout = image.extract()?;
    settings.check_planes(&layout)?;
    let (width, height) = (layout.width as usize, layout.height as usize);
    settings.check_size(width, height)?;
    let mut planes = planes(image, &layout, Chroma::S420, buffer::copy_u8)?;
    let output = py.detach(|| {
        libwebp_bridge::encode_yuv420(
            &mut planes,
            width,
            height,
            &settings.config,
            &settings.metadata,
        )
    });
    let output = output.map_err(|error| errors::webp(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}
