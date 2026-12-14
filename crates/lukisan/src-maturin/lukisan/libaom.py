"""AVIF encoding through libaom.

libaom is the reference AV1 encoder. lukisan converts the colour in Rust and
writes the AVIF container itself, so libaom only codes ready YCbCr planes.
8-bit input is bytes; 10 and 12-bit input is a buffer of 16-bit samples with
values below 2**depth.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, Any, Literal

from lukisan._lukisan import encode_libaom as _encode_libaom
from lukisan._lukisan import estimate_avif_quality as _estimate_avif_quality
from lukisan._lukisan import estimate_avif_quality_path as _estimate_avif_quality_path
from lukisan._util import native, resolve
from lukisan.enums import (
    LibaomChroma,
    LibaomColor,
    LibaomPixelFormat,
    LibaomTiling,
    LibaomTune,
    Orientation,
)

if TYPE_CHECKING:
    import os

__all__ = ["AvifQualityEstimate", "LibaomOptions", "encode", "estimate_avif_quality"]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, array("H"), memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class LibaomOptions:
    """Every option accepted by the libaom AVIF encoder.

    None means "leave the libaom default" for the optional tuning controls.
    """

    format: LibaomPixelFormat | str = LibaomPixelFormat.RGB
    """Interleaved pixel layout of the input buffer."""
    bit_depth: int = 8
    """Sample depth: 8 (bytes), 10 or 12 (16-bit samples)."""
    quality: int = 60
    """Visual quality, 1 to 100 on libavif's scale (its iq table when tune is "iq")."""
    alpha_quality: int | None = None
    """Alpha quality, 1 to 100; None follows quality."""
    chroma: LibaomChroma | str = LibaomChroma.S420
    """Chroma subsampling; ignored for gray input."""
    speed: int = 6
    """libaom cpu-used, 0 (slowest, smallest) to 9 (fastest)."""
    threads: int = 0
    """Worker threads for libaom; 0 uses every core."""
    tune: LibaomTune | str = LibaomTune.IQ
    """Tuning mode; "iq" (libavif's default) and "ssimulacra2" are meant for stills."""
    row_mt: bool | None = None
    """Row based multithreading inside libaom."""
    tiling: LibaomTiling | str = LibaomTiling.NONE
    """Automatic tile layout: "none" (one tile), "libavif" (avifenc's rule) or "libaom".

    Cannot be combined with the two tile_*_log2 options.
    """
    tile_columns_log2: int | None = None
    """log2 of the tile columns, 0 to 6."""
    tile_rows_log2: int | None = None
    """log2 of the tile rows, 0 to 6."""
    sharpness: int | None = None
    """Loop filter sharpness, 0 to 7."""
    deltaq_mode: int | None = None
    """Delta quantizer mode, 0 to 5."""
    enable_qm: bool | None = None
    """AV1 quantization matrices."""
    qm_min: int | None = None
    """Lowest quantization matrix level, 0 to 15."""
    qm_max: int | None = None
    """Highest quantization matrix level, 0 to 15."""
    color: LibaomColor | str = LibaomColor.SRGB_YCBCR
    """Colour signalling and conversion matrix."""
    icc_profile: bytes | None = None
    """ICC profile to embed; it replaces the CICP colour box."""
    exif: bytes | None = None
    """Exif metadata to embed."""
    orientation: Orientation | str | None = None
    """Orientation stored in the container; the pixels are not rotated."""
    content_light_level: tuple[int, int] | None = None
    """HDR light level as (max content, max frame average) in nits."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options to the plain dict the native encoder takes."""
        return native(self)


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: LibaomOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into an AVIF file with libaom.

    Pass either a prebuilt LibaomOptions or keyword options such as
    quality=60 or speed=4.
    """
    resolved = resolve(options, overrides, LibaomOptions, "options")
    return _encode_libaom(data, width, height, resolved.to_native())


@dataclass(frozen=True, slots=True)
class AvifQualityEstimate:
    """What the first frame header of an AVIF says about its quantizer."""

    quality: int
    """libavif-style quality, 0 to 100: the middle of `quality_range`."""
    quality_range: tuple[int, int]
    """Every quality that maps to `quantizer`; 101 qualities share 64 quantizers, so it is often two wide."""
    quantizer: int
    """libaom quantizer, 0 (best) to 63; the nearest one for an encoder with another index table."""
    base_q_idx: int
    """The AV1 `base_q_idx`, 0 to 255. Every AV1 encoder writes it, so it is exact for any AVIF."""


def estimate_avif_quality(
    data: bytes | str | os.PathLike[str],
    tune: LibaomTune | str = LibaomTune.IQ,
    encoder: Literal["libaom", "maroontree"] = "libaom",
) -> AvifQualityEstimate:
    """Estimates the quality of an existing AVIF from its first frame header.

    `data` is the file's bytes or a filesystem path (`str` or `os.PathLike`); a path is
    read in Rust, so the file never passes through a Python buffer. Bytes are always
    content. Only headers are read. `base_q_idx` is exact whatever encoder wrote the file. `quantizer` and
    `quality` invert libaom's index table and libavif's quality curve, so they are exact for libaom
    and libavif output and a guess for encoders with their own mapping (SVT-AV1, rav1e).
    The curve depends on `tune`: libavif uses its own for `"iq"` (lukisan's default) and a linear one
    for every other tune, and the file does not say which was used.
    `encoder="maroontree"` reads the quality with maroontree's own curve instead, which is exact for
    its output (`tune` is ignored, and `quantizer` stays the nearest libaom one).
    Raises `ValueError` when `data` is not an AVIF this reader understands: grid images, files that
    keep the image in `idat`, and non-uniform tile spacing. Raises `OSError` when a path cannot be
    read.
    """
    if isinstance(data, bytes):
        base_q_idx, quantizer, quality_range = _estimate_avif_quality(data, str(encoder), str(tune))
    else:
        base_q_idx, quantizer, quality_range = _estimate_avif_quality_path(data, str(encoder), str(tune))
    low, high = quality_range
    return AvifQualityEstimate((low + high + 1) // 2, quality_range, quantizer, base_q_idx)
