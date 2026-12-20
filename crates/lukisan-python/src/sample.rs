//! Sample type shared by every pixel format.

/// Sample type of an interleaved pixel buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SampleType {
    U8,
    U16,
    F32,
}
