"""PNG encoding through the image-png crate with the zlib-rs backend.

Depths up to 8 take bytes, one per sample (a palette index for "indexed");
10, 12 and 16-bit input is a buffer of 16-bit samples. Values are below
2**depth. 10 and 12-bit images are stored as 16-bit PNG with an sBIT
chunk. Use optimize_png to spend more time on a smaller file.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from lukisan._lukisan import encode_png as _encode_png
from lukisan._util import native, resolve
from lukisan.enums import PngColor, PngFilter, PngIntent, PngPixelFormat

__all__ = ["PngOptions", "encode"]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, array("H"), memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class PngOptions:
    """Every option accepted by the PNG encoder."""

    format: PngPixelFormat | str = PngPixelFormat.RGB
    """Interleaved pixel layout of the input buffer."""
    bit_depth: int = 8
    """Sample depth: 8, 10, 12 or 16; gray also takes 1, 2 and 4, indexed 1, 2, 4 and 8."""
    compression: int | None = None
    """Deflate level, 0 to 9, default 6; 0 stores the pixels without filtering."""
    ultra_fast: bool | None = None
    """Use the much faster fdeflate coder instead of a deflate level."""
    pack_gray: bool | None = None
    """Pack 8-bit gray images with at most 16 shades into 1/2/4-bit gray or indexed PNG."""
    filter: PngFilter | str | None = None
    """Row filter; the default is "adaptive", or "up" with ultra_fast."""
    palette: bytes | None = None
    """RGB triples of an indexed image, one to 2**bit_depth entries."""
    transparency: bytes | None = None
    """Alpha of the first palette entries, one byte each."""
    transparent_color: int | tuple[int, int, int] | None = None
    """The one gray or rgb colour shown as fully transparent, in input sample values."""
    dpi: float | None = None
    """Print resolution in dots per inch."""
    gamma: float | None = None
    """File gamma (gAMA), for example 1 / 2.2."""
    chromaticities: tuple[float, ...] | None = None
    """White, red, green and blue as 8 xy values (cHRM)."""
    srgb_intent: PngIntent | str | None = None
    """Mark the image as sRGB with this rendering intent."""
    text: dict[str, str] | None = None
    """Text chunks, keyword to value."""
    compress_text: bool | None = None
    """Compress the text chunks."""
    color: PngColor | str | None = None
    """cICP colour signalling; None writes no cICP chunk."""
    icc_profile: bytes | None = None
    """ICC profile to embed."""
    exif: bytes | None = None
    """Exif metadata to embed."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options to the plain dict the native encoder takes."""
        return native(self)


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: PngOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into a PNG file.

    Pass either a prebuilt PngOptions or keyword options such as
    compression=9 or format="rgba".
    """
    resolved = resolve(options, overrides, PngOptions, "options")
    return _encode_png(data, width, height, resolved.to_native())
