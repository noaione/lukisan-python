"""Exceptions raised by lukisan.

The native module defines the classes; this module only re-exports them so
that lukisan.errors and lukisan expose the same objects.
"""

from __future__ import annotations

from lukisan._lukisan import (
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

__all__ = [
    "EncodeError",
    "Jhm17Error",
    "JpegliError",
    "JxlEncodeError",
    "LibaomError",
    "MaroontreeError",
    "PngError",
    "TiffError",
    "WebpError",
]
