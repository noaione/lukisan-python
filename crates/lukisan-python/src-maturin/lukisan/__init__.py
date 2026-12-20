"""
lukisan
~~~~~~~
Safe Python bindings to jixel and jpegli-redux project

:copyright: (c) 2026-present serik.at collective
:license: MPL 2.0, see LICENSE for more details.
"""

from __future__ import annotations

import importlib
from typing import TYPE_CHECKING

from lukisan import _lukisan
from lukisan._lukisan import (
    __build_info__,
    __version__,
    quality_to_distance,
    ssimulacra2,
)
from lukisan.dispatch import encode
from lukisan.enums import (
    Arbiter,
    ChromaSubsampling,
    CodingTransform,
    ColorSpacePreset,
    DecodingSpeed,
    DensityUnit,
    Grain,
    GroupOrder,
    InkConvention,
    Jhm17ChromaSubsampling,
    Jhm17PixelFormat,
    Jhm17Polish,
    Jhm17Progressive,
    Jhm17QuantizationTable,
    JpegPixelFormat,
    LibaomChroma,
    LibaomColor,
    LibaomPixelFormat,
    LibaomTiling,
    LibaomTune,
    LossyModular,
    MaroontreeChroma,
    MaroontreeCodec,
    MaroontreeColor,
    MaroontreePixelFormat,
    MaroontreeSpeed,
    Orientation,
    PixelFormat,
    PngColor,
    PngFilter,
    PngIntent,
    PngPixelFormat,
    Primaries,
    RenderingIntent,
    Speed,
    TiffCompression,
    TiffLevel,
    TiffPixelFormat,
    TransferFunction,
    WebpAlphaFiltering,
    WebpFilterType,
    WebpImageHint,
    WebpPixelFormat,
    WebpPreset,
    WhitePoint,
)
from lukisan.errors import (
    EncodeError,
    Jhm17Error,
    JpegliError,
    JxlEncodeError,
    LibaomError,
    MaroontreeError,
    PngError,
    TiffError,
    WebpError,
)
from lukisan.jhm17 import Jhm17Options
from lukisan.jhm17 import encode as encode_jhm17
from lukisan.jpeg import JpegOptions, JpegQualityEstimate, estimate_jpeg_quality
from lukisan.jpeg import encode as encode_jpeg
from lukisan.jxl import (
    FastLosslessOptions,
    GainMap,
    GainMapMetadata,
    JxlOptions,
    TranscodeOptions,
    encode_fast_lossless,
    transcode_jpeg_lossless,
)
from lukisan.jxl import (
    encode as encode_jxl,
)
from lukisan.libaom import AvifQualityEstimate, LibaomOptions, estimate_avif_quality
from lukisan.libaom import encode as encode_libaom
from lukisan.maroontree import MaroontreeOptions
from lukisan.maroontree import encode as encode_maroontree
from lukisan.optimize import (
    JpegOptimizeOptions,
    PngOptimizeOptions,
    optimize_jpeg,
    optimize_png,
)
from lukisan.png import PngOptions
from lukisan.png import encode as encode_png
from lukisan.tiff import TiffOptions
from lukisan.tiff import encode as encode_tiff
from lukisan.version import JpegliVersion, jpegli_version
from lukisan.webp import WebpOptions, WebpQualityEstimate, estimate_webp_quality
from lukisan.webp import encode as encode_webp

if TYPE_CHECKING:
    from typing import Any


def __getattr__(name: str) -> Any:
    """Lazily exposes the Pillow and gambaran integrations."""
    if name in ("gambaran", "pillow"):
        return importlib.import_module(f"lukisan.{name}")
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


__all__ = [
    "Arbiter",
    "AvifQualityEstimate",
    "ChromaSubsampling",
    "CodingTransform",
    "ColorSpacePreset",
    "DecodingSpeed",
    "DensityUnit",
    "EncodeError",
    "FastLosslessOptions",
    "GainMap",
    "GainMapMetadata",
    "Grain",
    "GroupOrder",
    "InkConvention",
    "Jhm17ChromaSubsampling",
    "Jhm17Error",
    "Jhm17Options",
    "Jhm17PixelFormat",
    "Jhm17Polish",
    "Jhm17Progressive",
    "Jhm17QuantizationTable",
    "JpegOptimizeOptions",
    "JpegOptions",
    "JpegPixelFormat",
    "JpegQualityEstimate",
    "JpegliError",
    "JpegliVersion",
    "JxlEncodeError",
    "JxlOptions",
    "LibaomChroma",
    "LibaomColor",
    "LibaomError",
    "LibaomOptions",
    "LibaomPixelFormat",
    "LibaomTiling",
    "LibaomTune",
    "LossyModular",
    "MaroontreeChroma",
    "MaroontreeCodec",
    "MaroontreeColor",
    "MaroontreeError",
    "MaroontreeOptions",
    "MaroontreePixelFormat",
    "MaroontreeSpeed",
    "Orientation",
    "PixelFormat",
    "PngColor",
    "PngError",
    "PngFilter",
    "PngIntent",
    "PngOptimizeOptions",
    "PngOptions",
    "PngPixelFormat",
    "Primaries",
    "RenderingIntent",
    "Speed",
    "TiffCompression",
    "TiffError",
    "TiffLevel",
    "TiffOptions",
    "TiffPixelFormat",
    "TranscodeOptions",
    "TransferFunction",
    "WebpAlphaFiltering",
    "WebpError",
    "WebpFilterType",
    "WebpImageHint",
    "WebpOptions",
    "WebpPixelFormat",
    "WebpPreset",
    "WebpQualityEstimate",
    "WhitePoint",
    "__build_info__",
    "__version__",
    "encode",
    "encode_fast_lossless",
    "encode_jhm17",
    "encode_jpeg",
    "encode_jxl",
    "encode_libaom",
    "encode_maroontree",
    "encode_png",
    "encode_tiff",
    "encode_webp",
    "estimate_avif_quality",
    "estimate_jpeg_quality",
    "estimate_webp_quality",
    "jpegli_version",
    "optimize_jpeg",
    "optimize_png",
    "quality_to_distance",
    "ssimulacra2",
    "transcode_jpeg_lossless",
]
