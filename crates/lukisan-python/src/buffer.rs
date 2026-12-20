//! Buffer-protocol plumbing: validate pixel buffers and lend them to the
//! encoders with the GIL released.

use pyo3::buffer::{Element, PyBuffer, PyUntypedBuffer};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

macro_rules! impl_with_pixels {
    ($name:ident, $ty:ty, $label:literal) => {
        /// Validates a C-contiguous buffer of the expected number of samples
        /// and runs f on it with the GIL released.
        pub(crate) fn $name<R>(
            py: Python<'_>,
            object: &Bound<'_, PyAny>,
            expected: usize,
            f: impl FnOnce(&[$ty]) -> R + Send,
        ) -> PyResult<R>
        where
            R: Send,
        {
            let buffer = PyBuffer::<$ty>::get(object).map_err(|_| {
                PyTypeError::new_err(concat!(
                    "expected a C-contiguous buffer of ",
                    $label,
                    " samples"
                ))
            })?;
            if !buffer.is_c_contiguous() {
                return Err(PyValueError::new_err(concat!(
                    "the ",
                    $label,
                    " pixel buffer must be C-contiguous"
                )));
            }
            if buffer.item_count() != expected {
                return Err(PyValueError::new_err(format!(
                    "the pixel buffer holds {} {} samples, expected {} (width * height * channels)",
                    buffer.item_count(),
                    $label,
                    expected
                )));
            }
            if buffer.readonly() {
                let pointer = buffer.as_slice_ptr().ok_or_else(|| {
                    PyValueError::new_err("the pixel buffer must be C-contiguous")
                })?;
                // SAFETY: a read-only buffer cannot be resized or written while
                // it is exported, so the slice stays valid without the GIL.
                let pixels: &[$ty] = unsafe { pointer.as_ref() };
                Ok(py.detach(|| f(pixels)))
            } else {
                // A writable buffer could be mutated by another Python thread
                // while the GIL is released; copy it once and read the copy.
                let owned: Vec<$ty> = buffer.to_vec(py)?;
                Ok(py.detach(|| f(&owned)))
            }
        }
    };
}

impl_with_pixels!(with_u8, u8, "8-bit unsigned");
impl_with_pixels!(with_i8, i8, "8-bit signed");
impl_with_pixels!(with_u16, u16, "16-bit unsigned");
impl_with_pixels!(with_i16, i16, "16-bit signed");
impl_with_pixels!(with_u32, u32, "32-bit unsigned");
impl_with_pixels!(with_i32, i32, "32-bit signed");
impl_with_pixels!(with_f32, f32, "32-bit float");

/// The element type of a buffer, as chosen by its format code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputSample {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F32,
}

impl InputSample {
    /// Reads the sample type from a buffer's format code.
    pub(crate) fn of(object: &Bound<'_, PyAny>) -> PyResult<Self> {
        let buffer = PyUntypedBuffer::get(object)
            .map_err(|_| PyTypeError::new_err("expected a buffer of pixel samples"))?;
        let format = buffer.format();
        let sample = if <u8 as Element>::is_compatible_format(format) {
            Self::U8
        } else if <i8 as Element>::is_compatible_format(format) {
            Self::I8
        } else if <u16 as Element>::is_compatible_format(format) {
            Self::U16
        } else if <i16 as Element>::is_compatible_format(format) {
            Self::I16
        } else if <u32 as Element>::is_compatible_format(format) {
            Self::U32
        } else if <i32 as Element>::is_compatible_format(format) {
            Self::I32
        } else if <f32 as Element>::is_compatible_format(format) {
            Self::F32
        } else {
            return Err(PyTypeError::new_err(
                "expected a buffer of 8, 16 or 32-bit integer or float samples",
            ));
        };
        Ok(sample)
    }

    pub(crate) fn is_float(self) -> bool {
        self == Self::F32
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::U8 => "8-bit unsigned",
            Self::I8 => "8-bit signed",
            Self::U16 => "16-bit unsigned",
            Self::I16 => "16-bit signed",
            Self::U32 => "32-bit unsigned",
            Self::I32 => "32-bit signed",
            Self::F32 => "32-bit float",
        }
    }
}

/// Validates the geometry of one buffer that is about to be paired with another.
fn check_paired<T: Element>(buffer: &PyBuffer<T>, expected: usize, what: &str) -> PyResult<()> {
    if !buffer.is_c_contiguous() {
        return Err(PyValueError::new_err(format!(
            "the {what} pixel buffer must be C-contiguous"
        )));
    }
    if buffer.item_count() != expected {
        return Err(PyValueError::new_err(format!(
            "the {what} pixel buffer holds {} samples, expected {expected} (width * height * channels)",
            buffer.item_count()
        )));
    }
    Ok(())
}

macro_rules! impl_with_two_pixels {
    ($name:ident, $ty:ty, $label:literal) => {
        /// Validates two C-contiguous buffers of the expected number of samples
        /// and runs f on both of them with the GIL released.
        pub(crate) fn $name<R>(
            py: Python<'_>,
            reference: &Bound<'_, PyAny>,
            distorted: &Bound<'_, PyAny>,
            expected: usize,
            f: impl FnOnce(&[$ty], &[$ty]) -> R + Send,
        ) -> PyResult<R>
        where
            R: Send,
        {
            let reference_buffer = PyBuffer::<$ty>::get(reference).map_err(|_| {
                PyTypeError::new_err(concat!(
                    "expected the reference image to be a C-contiguous buffer of ",
                    $label,
                    " samples"
                ))
            })?;
            let distorted_buffer = PyBuffer::<$ty>::get(distorted).map_err(|_| {
                PyTypeError::new_err(concat!(
                    "expected the distorted image to be a C-contiguous buffer of ",
                    $label,
                    " samples"
                ))
            })?;
            check_paired(&reference_buffer, expected, "reference")?;
            check_paired(&distorted_buffer, expected, "distorted")?;

            // A writable buffer could be mutated by another Python thread while
            // the GIL is released; copy those and borrow the read-only ones.
            let reference_copy = if reference_buffer.readonly() {
                None
            } else {
                Some(reference_buffer.to_vec(py)?)
            };
            let distorted_copy = if distorted_buffer.readonly() {
                None
            } else {
                Some(distorted_buffer.to_vec(py)?)
            };

            // SAFETY: a read-only buffer cannot be resized or written while it is
            // exported, so the slices stay valid without the GIL.
            let reference_slice: &[$ty] = match &reference_copy {
                Some(owned) => owned.as_slice(),
                None => unsafe {
                    reference_buffer
                        .as_slice_ptr()
                        .ok_or_else(|| {
                            PyValueError::new_err("the pixel buffer must be C-contiguous")
                        })?
                        .as_ref()
                },
            };
            let distorted_slice: &[$ty] = match &distorted_copy {
                Some(owned) => owned.as_slice(),
                None => unsafe {
                    distorted_buffer
                        .as_slice_ptr()
                        .ok_or_else(|| {
                            PyValueError::new_err("the pixel buffer must be C-contiguous")
                        })?
                        .as_ref()
                },
            };

            Ok(py.detach(|| f(reference_slice, distorted_slice)))
        }
    };
}

impl_with_two_pixels!(with_two_u8, u8, "8-bit unsigned");
impl_with_two_pixels!(with_two_u16, u16, "16-bit unsigned");
impl_with_two_pixels!(with_two_f32, f32, "32-bit float");

/// Copies an 8-bit buffer (metadata, gain-map or YUV planes) into a Vec.
pub(crate) fn copy_u8(object: &Bound<'_, PyAny>, expected: usize, what: &str) -> PyResult<Vec<u8>> {
    let buffer = PyBuffer::<u8>::get(object)
        .map_err(|_| PyTypeError::new_err(format!("{what} must be a buffer of 8-bit samples")))?;
    if !buffer.is_c_contiguous() {
        return Err(PyValueError::new_err(format!(
            "{what} must be C-contiguous"
        )));
    }
    if buffer.item_count() != expected {
        return Err(PyValueError::new_err(format!(
            "{what} holds {} samples, expected {expected}",
            buffer.item_count()
        )));
    }
    buffer.to_vec(object.py())
}

/// Copies a 16-bit buffer (gain-map or YUV planes) into a Vec.
pub(crate) fn copy_u16(
    object: &Bound<'_, PyAny>,
    expected: usize,
    what: &str,
) -> PyResult<Vec<u16>> {
    let buffer = PyBuffer::<u16>::get(object)
        .map_err(|_| PyTypeError::new_err(format!("{what} must be a buffer of 16-bit samples")))?;
    if !buffer.is_c_contiguous() {
        return Err(PyValueError::new_err(format!(
            "{what} must be C-contiguous"
        )));
    }
    if buffer.item_count() != expected {
        return Err(PyValueError::new_err(format!(
            "{what} holds {} samples, expected {expected}",
            buffer.item_count()
        )));
    }
    buffer.to_vec(object.py())
}

/// Copies any bytes-like object (including memoryview and bytearray).
pub(crate) fn bytes_of(object: &Bound<'_, PyAny>, what: &str) -> PyResult<Vec<u8>> {
    if let Ok(bytes) = object.cast::<PyBytes>() {
        return Ok(bytes.as_bytes().to_vec());
    }
    let buffer = PyBuffer::<u8>::get(object).map_err(|_| {
        PyTypeError::new_err(format!(
            "{what} must be bytes-like (bytes, bytearray or memoryview)"
        ))
    })?;
    if !buffer.is_c_contiguous() {
        return Err(PyValueError::new_err(format!(
            "{what} must be C-contiguous"
        )));
    }
    buffer.to_vec(object.py())
}
