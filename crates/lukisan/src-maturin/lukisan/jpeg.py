"""JPEG encoding through the vendored jpegli encoder.

The entry points take an interleaved pixel buffer (anything supporting the
buffer protocol) and return baseline or progressive JPEG bytes. Option
objects mirror cjpegli's flags; None means "let jpegli decide".
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

from lukisan._lukisan import encode_jpeg as _encode_jpeg
from lukisan._lukisan import estimate_jpeg_quality as _estimate_jpeg_quality
from lukisan._lukisan import estimate_jpeg_quality_path as _estimate_jpeg_quality_path
from lukisan._util import native, resolve
from lukisan.enums import ChromaSubsampling, DensityUnit, JpegPixelFormat

if TYPE_CHECKING:
    import os
    from collections.abc import Sequence

__all__ = ["JpegOptions", "JpegQualityEstimate", "encode", "estimate_jpeg_quality"]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, bytearray, memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class JpegOptions:
    """Every option accepted by the JPEG encoder."""

    format: JpegPixelFormat | str = JpegPixelFormat.RGB
    """Interleaved pixel layout of the input buffer."""
    quality: int | None = None
    """libjpeg-style quality, 1 to 100."""
    distance: float | None = None
    """Butteraugli distance, 0 to 25; mutually exclusive with quality."""
    target_size: int | None = None
    """Target output size in bytes; runs an iterative distance search."""
    psnr_target: float | None = None
    """Aim for this PSNR instead of a distance."""
    psnr_tolerance: float = 0.01
    """PSNR search tolerance."""
    psnr_min_distance: float = 0.1
    """Lower distance bound of the PSNR search."""
    psnr_max_distance: float = 25.0
    """Upper distance bound of the PSNR search."""
    chroma_subsampling: ChromaSubsampling | str | None = None
    """Explicit chroma subsampling."""
    progressive_level: int = 2
    """Progressive level: 0 sequential, 1 and 2 add progressively more scans."""
    optimize_coding: bool = True
    """Optimise the Huffman tables; disabling requires progressive_level 0."""
    rgb: bool = False
    """Encode in the RGB colour space rather than YCbCr."""
    yuv: bool | None = None
    """Keep YCbCr at quality 100 by default; False enables jpegli's RGB heuristic."""
    sharp_yuv: bool = False
    """Use linear-light sharp YUV downsampling for 4:2:0."""
    aq_mode: int | None = None
    """Adaptive quantization mode: 0 off, 1 legacy, 2 AQ plus visual energy correction."""
    aq_scale: float | None = None
    """Adaptive quantization scale; None derives it from the distance."""
    visual_energy_correction: bool | None = None
    """Visual energy correction toggle; None derives it from aq_mode."""
    energy_based_rdoq: bool | None = None
    """Energy-based RDOQ toggle; None derives it from aq_mode."""
    wasserstein_quant: bool = False
    """Wasserstein optimal-transport quantization."""
    std_quant: bool = False
    """Use the Annex K standard quantization tables."""
    quant_table: str | tuple[Sequence[int], Sequence[int]] | None = None
    """Base quantization tables: a preset name or a `(luma, chroma)` pair of 64 natural-order entries.

    They replace jpegli's tables and are scaled by the distance like `std_quant`; not usable with
    `std_quant`, `wasserstein_quant` or `psnr_target`.
    """
    xyb: bool = False
    """Encode in jpegli's XYB colour space, like `cjpegli --xyb`.

    Needs 3 channel sRGB input and embeds the XYB ICC profile. Few decoders understand the result:
    without XYB-aware colour management the colours look wrong. Cannot be combined with `rgb`,
    `std_quant`, `quant_table`, `sharp_yuv`, `icc_profile` or `cicp_transfer_function`.
    """
    color_shift_correction: float | None = None
    """Colour-shift correction factor in 0 to 1; None auto-detects it."""
    smoothing_factor: int = 0
    """libjpeg smoothing factor, 0 to 100."""
    cicp_transfer_function: int | None = None
    """CICP transfer function code; None derives it from the ICC profile."""
    dpi: tuple[int, int] | None = None
    """Physical resolution in dots per inch, as x and y."""
    density_unit: DensityUnit | str | None = None
    """Unit of the JFIF density fields."""
    jfif: bool | None = True
    """Write the JFIF APP0 marker."""
    restart_interval: int = 0
    """Restart interval in MCUs; 0 disables restart markers."""
    icc_profile: bytes | None = None
    """ICC profile embedded as APP2 segments."""
    app_markers: bytes | None = None
    """Raw concatenated APPn segments; suppresses the JFIF and Adobe markers."""
    scan_script: list[tuple[tuple[int, ...], int, int, int, int]] | None = None
    """Custom progressive scan script of `(components, ss, se, ah, al)` tuples.

    Mutually exclusive with `progressive_search`.
    """
    progressive_search: bool = False
    """Run mozjpeg's progressive scan-script search on the quantized DCT coefficients and keep the smallest output."""
    threads: int | None = None
    """Worker threads for progressive_search; None or 0 is auto, 1 is serial."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def encode(self, data: PixelBuffer, width: int, height: int) -> bytes:
        """Encodes one image with these options."""
        return _encode_jpeg(data, width, height, self.to_native())


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: JpegOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into a JPEG.

    Pass either a prebuilt JpegOptions or keyword options such as
    quality=90 or chroma_subsampling="420".
    """
    resolved = resolve(options, overrides, JpegOptions, "options")
    return _encode_jpeg(data, width, height, resolved.to_native())


@dataclass(frozen=True, slots=True)
class JpegQualityEstimate:
    """What the quantization tables of a JPEG say about how it was encoded."""

    quality: int | None
    """libjpeg-style quality: exact for `"jpegli"` and presets, a guess for `"unknown"`."""
    table: str
    """`"jpegli"` (YCbCr or XYB), a `quant_table` preset name such as `"annex_k"`, or `"unknown"`."""
    distance: float | None
    """The jpegli butteraugli distance the tables came from; only set for `"jpegli"`."""
    xyb: bool
    """Whether this is a jpegli XYB file (matching XYB tables or the XYB ICC profile).

    Such files need colour management: decoders that ignore the profile show wrong colours.
    """


def estimate_jpeg_quality(data: bytes | str | os.PathLike[str]) -> JpegQualityEstimate:
    """Estimates the quality of an existing JPEG from its quantization tables.

    `data` is the file's bytes or a filesystem path (`str` or `os.PathLike`); a path is
    read in Rust, so the file never passes through a Python buffer. Bytes are always
    content. Only the headers are read. Tables written by jpegli (YCbCr or XYB) give back the exact
    quality and distance; a preset scaled the libjpeg way or by jpegli (`std_quant`, `quant_table`)
    gives the quality; anything else (cameras,
    Photoshop, `wasserstein_quant`) is reported as `"unknown"` with an ImageMagick-style
    guess of the quality, taken from the table sum.
    Raises `ValueError` when `data` is not a JPEG and `OSError` when a path cannot be read.
    """
    if isinstance(data, bytes):
        return JpegQualityEstimate(*_estimate_jpeg_quality(data))
    return JpegQualityEstimate(*_estimate_jpeg_quality_path(data))
