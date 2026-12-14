"""TIFF encoding through the image-tiff crate.

8-bit input is a buffer of 8-bit samples, 16-bit input is 16-bit samples and
32-bit input is float, unsigned integer or signed integer samples; the buffer's
dtype picks the sample format. Images over 2.5 GiB of raw data are written as
BigTIFF automatically.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from lukisan._lukisan import encode_tiff as _encode_tiff
from lukisan._util import native, resolve
from lukisan.enums import TiffCompression, TiffLevel, TiffPixelFormat

__all__ = ["TiffOptions", "encode"]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, array("H"), array("h"), array("I"), array("i"), memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class TiffOptions:
    """Every option accepted by the TIFF encoder."""

    format: TiffPixelFormat | str = TiffPixelFormat.RGB
    """Interleaved pixel layout of the input buffer."""
    bit_depth: int = 8
    """Sample depth: 8, 16 or 32. At 32 the buffer dtype picks float, unsigned or signed."""
    compression: TiffCompression | str = TiffCompression.DEFLATE
    """Lossless compression of the pixels."""
    level: TiffLevel | str | None = None
    """Deflate effort; None is "balanced"."""
    predictor: bool | None = None
    """Horizontal differencing; None turns it on for lzw and deflate with integer samples."""
    rows_per_strip: int | None = None
    """Rows in each compressed strip; None picks strips of about 1 MB."""
    dpi: float | None = None
    """Print resolution in dots per inch."""
    icc_profile: bytes | None = None
    """ICC profile to embed."""
    xmp: bytes | None = None
    """XMP packet to embed."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options to the plain dict the native encoder takes."""
        return native(self)


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: TiffOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into a TIFF file.

    Pass either a prebuilt TiffOptions or keyword options such as
    compression="lzw" or format="cmyk".
    """
    resolved = resolve(options, overrides, TiffOptions, "options")
    return _encode_tiff(data, width, height, resolved.to_native())
