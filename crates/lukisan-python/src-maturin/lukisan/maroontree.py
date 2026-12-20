"""AVIF encoding (AV1, and experimental AV2) through the pure-Rust maroontree encoder.

maroontree writes a complete AVIF file (container, alpha item, ICC, Exif,
orientation and light level) from an interleaved buffer. 8-bit input is bytes;
10 and 12-bit input is a buffer of 16-bit samples with values below 2**depth.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from lukisan._lukisan import encode_maroontree as _encode_maroontree
from lukisan._util import native, resolve
from lukisan.enums import (
    MaroontreeChroma,
    MaroontreeCodec,
    MaroontreeColor,
    MaroontreePixelFormat,
    MaroontreeSpeed,
    Orientation,
)

__all__ = ["MaroontreeOptions", "encode"]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, array("H"), memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class MaroontreeOptions:
    """Every option accepted by the maroontree AVIF encoder.

    None means "leave the encoder default".
    """

    codec: MaroontreeCodec | str = MaroontreeCodec.AV1
    """Bitstream: "av1" (readable by every AVIF decoder) or "av2" (experimental).

    The AV1-only options below (`alpha_quality`, `variance_boost`, `dark_aq`,
    `cdef`, `wiener`, `quantization_matrices`, `qmatrix_level`, `screen_content`,
    `intrabc`, `updating_cdf`) raise `ValueError` with "av2".
    """
    format: MaroontreePixelFormat | str = MaroontreePixelFormat.RGB
    """Interleaved pixel layout of the input buffer."""
    bit_depth: int = 8
    """Sample depth: 8 (bytes), 10 or 12 (16-bit samples)."""
    quality: int | None = None
    """Visual quality, 1 to 100; the encoder default is 80."""
    alpha_quality: int | None = None
    """Alpha quality, 1 to 100; None follows quality and 100 is lossless."""
    chroma: MaroontreeChroma | str | None = None
    """Chroma subsampling; the encoder default is 4:2:0."""
    speed: MaroontreeSpeed | str | None = None
    """Mode search effort; the encoder default is "slow"."""
    threads: int | None = None
    """Worker threads; 0 uses every core, 1 is serial."""
    color: MaroontreeColor | str | None = None
    """Colour signalling; the encoder default is "srgb_ycbcr"."""
    icc_profile: bytes | None = None
    """ICC profile to embed."""
    exif: bytes | None = None
    """Exif metadata to embed."""
    orientation: Orientation | str | None = None
    """Orientation stored in the container; the pixels are not rotated."""
    content_light_level: tuple[int, int] | None = None
    """HDR light level as (max content, max frame average) in nits."""
    adaptive_quant: bool | None = None
    """Adaptive quantization."""
    variance_boost: bool | None = None
    """Variance based quantizer boost."""
    dark_aq: bool | None = None
    """Dark-area adaptive quantization."""
    cdef: bool | None = None
    """Constrained directional enhancement filter (always on for slow tiers)."""
    wiener: bool | None = None
    """Luma Wiener loop restoration."""
    quantization_matrices: bool | None = None
    """AV1 quantization matrices."""
    qmatrix_level: int | None = None
    """Quantization matrix level, 0 to 15; lower weights high frequencies more."""
    screen_content: bool | None = None
    """Palette search for synthetic content."""
    intrabc: bool | None = None
    """Allow intra block copy when the image has enough exact duplicates."""
    updating_cdf: bool | None = None
    """Update the entropy CDFs after each symbol."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options to the plain dict the native encoder takes."""
        return native(self)


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: MaroontreeOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into an AVIF file with maroontree.

    Pass either a prebuilt MaroontreeOptions or keyword options such as
    quality=60 or format="rgba".
    """
    resolved = resolve(options, overrides, MaroontreeOptions, "options")
    return _encode_maroontree(data, width, height, resolved.to_native())
