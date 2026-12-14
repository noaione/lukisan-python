"""WebP still images through libwebp.

Input is 8-bit only and at most 16383 pixels on each side. WebP has no gray
mode, so gray input is stored as colour.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

from lukisan._lukisan import encode_webp as _encode_webp
from lukisan._lukisan import estimate_webp_quantizers as _estimate_webp_quantizers
from lukisan._lukisan import estimate_webp_quantizers_path as _estimate_webp_quantizers_path
from lukisan._util import native, resolve
from lukisan.enums import (
    WebpAlphaFiltering,
    WebpFilterType,
    WebpImageHint,
    WebpPixelFormat,
    WebpPreset,
)

if TYPE_CHECKING:
    import os

__all__ = ["WebpOptions", "WebpQualityEstimate", "encode", "estimate_webp_quality"]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class WebpOptions:
    """Every option accepted by the WebP encoder.

    None means "leave the encoder default". Options only libwebp's lossy or only
    its lossless coder reads raise ValueError in the other mode.
    """

    format: WebpPixelFormat | str = WebpPixelFormat.RGB
    """Interleaved pixel layout of the input buffer."""
    preset: WebpPreset | str | None = None
    """Starting tuning for a kind of image; explicit options override it."""
    quality: float | None = None
    """0 to 100. With lossless it is the effort spent, not the fidelity."""
    lossless: bool | None = None
    """Lossless coding."""
    lossless_level: int | None = None
    """Lossless effort preset, 0 to 9; turns lossless on and sets method and quality."""
    method: int | None = None
    """Effort, 0 (fast) to 6 (smallest)."""
    near_lossless: int | None = None
    """Lossless only: pixel preprocessing, 0 (strongest) to 100 (off)."""
    image_hint: WebpImageHint | str | None = None
    """Lossless only: kind of image."""
    exact: bool | None = None
    """Keep the colour of fully transparent pixels."""
    threads: bool | None = None
    """Let libwebp use a second thread."""
    target_size: int | None = None
    """Wanted file size in bytes; overrides quality."""
    target_psnr: float | None = None
    """Wanted PSNR in dB; overrides quality."""
    passes: int | None = None
    """Entropy analysis passes, 1 to 10."""
    qmin: int | None = None
    """Lowest quality a target search may use."""
    qmax: int | None = None
    """Highest quality a target search may use."""
    segments: int | None = None
    """Quantizer segments, 1 to 4."""
    sns_strength: int | None = None
    """Spatial noise shaping, 0 to 100."""
    filter_strength: int | None = None
    """Deblocking filter strength, 0 (off) to 100."""
    filter_sharpness: int | None = None
    """Deblocking filter sharpness, 0 to 7."""
    filter_type: WebpFilterType | str | None = None
    """Deblocking filter."""
    autofilter: bool | None = None
    """Tune the filter strength automatically."""
    sharp_yuv: bool | None = None
    """Slower, more accurate RGB to YUV conversion."""
    preprocessing: int | None = None
    """Bit flags: 1 segment smoothing, 2 dithering, 4 sharp conversion."""
    partitions: int | None = None
    """log2 of the number of token partitions, 0 to 3."""
    partition_limit: int | None = None
    """Quality traded to fit the first partition, 0 to 100."""
    emulate_jpeg_size: bool | None = None
    """Aim for the file size a JPEG of this quality would have."""
    low_memory: bool | None = None
    """Use less memory, more CPU."""
    alpha_quality: int | None = None
    """Alpha quality, 0 to 100."""
    alpha_compression: bool | None = None
    """Compress the alpha plane."""
    alpha_filtering: WebpAlphaFiltering | str | None = None
    """Predictive filter of the alpha plane."""
    icc_profile: bytes | None = None
    """ICC profile to embed."""
    exif: bytes | None = None
    """Exif metadata to embed."""
    xmp: bytes | None = None
    """XMP packet to embed."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options to the plain dict the native encoder takes."""
        return native(self)


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: WebpOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved 8-bit pixel buffer into a WebP file.

    Pass either a prebuilt WebpOptions or keyword options such as quality=80
    or lossless=True.
    """
    resolved = resolve(options, overrides, WebpOptions, "options")
    return _encode_webp(data, width, height, resolved.to_native())


@dataclass(frozen=True, slots=True)
class WebpQualityEstimate:
    """What the VP8 frame header of a WebP says about how it was quantized."""

    quality: int | None
    """libwebp `quality`, 0 to 100; `None` for lossless files, whose quality is only effort."""
    lossless: bool
    """Whether the file is VP8L; such a file has no quantizer."""
    quantizer: int
    """The frame's base `y_ac_qi`, 0 (best) to 127."""
    segments: tuple[int, ...]
    """The quantizer of each segment: one entry without segmentation, four with it."""


def estimate_webp_quality(data: bytes | str | os.PathLike[str]) -> WebpQualityEstimate:
    """Estimates the quality of an existing WebP from its VP8 frame header.

    `data` is the file's bytes or a filesystem path (`str` or `os.PathLike`); a path is
    read in Rust, so the file never passes through a Python buffer. Bytes are always
    content. Only headers are read. libwebp spreads its segments around the quality by `sns_strength`, so the
    quality is the macroblock-weighted mean of the segments, read back to within about two points
    for any `sns_strength`. It assumes libwebp's own quality curve: `emulate_jpeg_size` and files
    from other encoders read differently. Raises `ValueError` when `data` is not a WebP and
    `OSError` when a path cannot be read.
    """
    if isinstance(data, bytes):
        lossless, quantizer, segments, quality = _estimate_webp_quantizers(data)
    else:
        lossless, quantizer, segments, quality = _estimate_webp_quantizers_path(data)
    return WebpQualityEstimate(None if quality is None else round(quality), lossless, quantizer, tuple(segments))
