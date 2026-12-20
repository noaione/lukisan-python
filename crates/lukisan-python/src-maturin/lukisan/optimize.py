"""Optimization of existing PNG and JPEG files.

The default operations preserve pixels and return the original bytes when a
rewrite would be larger. JPEG RGB conversion and grayscale are opt-in.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

from lukisan._lukisan import optimize_jpeg as _optimize_jpeg
from lukisan._lukisan import optimize_png as _optimize_png
from lukisan._util import native, resolve

if TYPE_CHECKING:
    from collections.abc import Sequence

__all__ = ["JpegOptimizeOptions", "PngOptimizeOptions", "optimize_jpeg", "optimize_png"]


@dataclass(frozen=True, slots=True, kw_only=True)
class PngOptimizeOptions:
    """Every option accepted by the PNG optimizer (oxipng).

    ``level`` applies an oxipng preset first; every other option left as
    ``None`` keeps the preset's value.
    """

    level: int = 2
    """oxipng preset, 0 (fastest) to 6 (smallest)."""
    filters: tuple[str, ...] | None = None
    """Filter strategies: none, sub, up, average, paeth, min_sum, entropy,
    bigrams, big_entropy or brute_force."""
    interlace: bool | None = None
    """Force interlacing on or off; None keeps the source layout."""
    optimize_alpha: bool | None = None
    """Allow altering fully transparent pixels to improve compression."""
    bit_depth_reduction: bool | None = None
    """Try to reduce the bit depth."""
    color_type_reduction: bool | None = None
    """Try to reduce the colour type."""
    palette_reduction: bool | None = None
    """Try to reduce to a palette."""
    grayscale_reduction: bool | None = None
    """Try to reduce to grayscale."""
    idat_recoding: bool | None = None
    """Recode the IDAT chunks."""
    scale_16: bool | None = None
    """Forcibly scale 16-bit channels down to 8-bit."""
    strip: str | tuple[str, ...] = "none"
    """Which chunks to drop: "none", "safe", "all" or a tuple of chunk names."""
    deflate: str = "libdeflater"
    """DEFLATE backend: "libdeflater" (fast) or "zopfli" (smallest)."""
    compression: int | None = None
    """libdeflater compression level, 0 to 12."""
    zopfli_iterations: int | None = None
    """Zopfli iteration count; None uses 15."""
    fast_evaluation: bool | None = None
    """Use the fast filter heuristic instead of trying every filter."""
    timeout: float | None = None
    """Seconds to spend on the file before skipping further work."""
    max_decompressed_size: int | None = None
    """Reject inputs whose IDAT would expand past this many bytes."""
    fix_errors: bool | None = None
    """Try to repair malformed PNGs instead of failing."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def optimize(self, data: bytes) -> bytes:
        """Optimizes one PNG with these options."""
        return _optimize_png(data, self.to_native())


@dataclass(frozen=True, slots=True, kw_only=True)
class JpegOptimizeOptions:
    """Every option accepted by the JPEG optimizer.

    The defaults reproduce ``jpegtran -optimize``: the mozjpeg-style scan
    search, optimized Huffman tables and every marker copied.
    """

    progressive_search: bool = True
    """Search for the smallest progressive scan script."""
    progressive_level: int = 2
    """Progressive level used when the search is disabled: 0 sequential, 1 or 2
    progressive."""
    scan_script: Sequence[tuple[Sequence[int], int, int, int, int]] | None = None
    """Custom (components, ss, se, ah, al) scan list; disables the search."""
    optimize_huffman: bool = True
    """Rewrite the Huffman tables."""
    restart_interval: int = 0
    """Restart interval in MCUs; 0 disables restart markers."""
    keep_icc: bool = True
    """Copy the ICC profile (APP2 ICC_PROFILE)."""
    keep_exif: bool = True
    """Copy the Exif payload (APP1 Exif)."""
    keep_xmp: bool = True
    """Copy the XMP payload (APP1 XMP)."""
    keep_comments: bool = True
    """Copy the COM comments."""
    threads: int | None = None
    """Worker threads for progressive_search; None or 0 is auto, 1 is serial."""
    grayscale: bool = False
    """Drop chroma losslessly (jpegtran -grayscale), keeping only Y."""
    convert_rgb: bool = False
    """Re-encode RGB JPEGs as YCbCr at quality 100 with 4:4:4 sampling (lossy)."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def optimize(self, data: bytes) -> bytes:
        """Optimizes one JPEG with these options."""
        return _optimize_jpeg(data, self.to_native())


def optimize_png(
    data: bytes,
    options: PngOptimizeOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Optimizes an existing PNG losslessly.

    Pass either a prebuilt PngOptimizeOptions or keyword options such as
    level=3 or strip="all". The original bytes come back when the optimizer
    cannot make the file smaller.
    """
    resolved = resolve(options, overrides, PngOptimizeOptions, "options")
    return _optimize_png(data, resolved.to_native())


def optimize_jpeg(
    data: bytes,
    options: JpegOptimizeOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Optimizes an existing JPEG.

    The quantized coefficients are copied, so the decoded pixels do not
    change. Pass either a prebuilt JpegOptimizeOptions or keyword options
    such as progressive_search=False or keep_comments=False. The original
    bytes come back when the rewrite would be larger. With convert_rgb=True,
    RGB JPEGs are instead decoded and re-encoded as YCbCr at quality 100 and
    4:4:4; pixels may change and the result may grow.
    """
    resolved = resolve(options, overrides, JpegOptimizeOptions, "options")
    return _optimize_jpeg(data, resolved.to_native())
