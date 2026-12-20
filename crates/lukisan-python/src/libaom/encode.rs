//! lukisan entry point for the libaom AVIF encoder.

use gambaran_dasar::python::YuvLayout;
use libaom_bridge::AomError;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::gambaran::{Yuv, planes};
use crate::libaom::config::LibaomSettings;
use crate::options;

/// Maps a bridge failure onto the Python exception split: bad input is a
/// ValueError, encoder failures are LibaomError.
fn convert(error: AomError) -> PyErr {
    match error {
        AomError::Invalid(message) => PyValueError::new_err(message),
        other => errors::libaom(other.to_string()),
    }
}

/// Encodes an interleaved pixel buffer into an AVIF file with libaom.
///
/// 8-bit input is a buffer of bytes, 10 and 12-bit input is a buffer of
/// 16-bit samples holding values in 0..2^depth.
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
    let mut settings = LibaomSettings::parse(options_dict)?;
    let expected = settings.check_size(width, height)?;

    let output = if settings.wide() {
        buffer::with_u16(py, data, expected, |pixels| {
            libaom_bridge::encode_avif(pixels, settings.params())
        })?
    } else {
        buffer::with_u8(py, data, expected, |pixels| {
            libaom_bridge::encode_avif(pixels, settings.params())
        })?
    };
    let output = output.map_err(convert)?;
    Ok(PyBytes::new(py, &output).unbind())
}

/// Encodes the planes of a YUV `gambaran.Image` without converting them.
#[pyfunction]
#[pyo3(signature = (image, options))]
pub(crate) fn encode_libaom_yuv(
    py: Python<'_>,
    image: &Bound<'_, PyAny>,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the libaom options")?;
    let mut settings = LibaomSettings::parse(options_dict)?;
    let layout: YuvLayout = image.extract()?;
    let yuv = Yuv::of(&layout)?;
    settings.use_planes(&layout, yuv);
    settings.check_size(layout.width as usize, layout.height as usize)?;
    let params = settings.params();

    macro_rules! encode {
        ($copy:path) => {{
            let [y, u, v, alpha] = planes(image, &layout, yuv.chroma, $copy)?;
            let alpha = layout.alpha.then_some(alpha);
            py.detach(|| libaom_bridge::encode_avif_planes(y, u, v, alpha, params))
        }};
    }
    let output = if settings.wide() {
        encode!(buffer::copy_u16)
    } else {
        encode!(buffer::copy_u8)
    };
    let output = output.map_err(convert)?;
    Ok(PyBytes::new(py, &output).unbind())
}

/// The libaom version string the module was built with.
#[pyfunction]
pub(crate) fn libaom_version() -> String {
    libaom_bridge::version()
}
