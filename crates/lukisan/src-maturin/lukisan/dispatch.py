"""One `encode` for every output format and every kind of input."""

from __future__ import annotations

import sys
from dataclasses import dataclass, fields
from typing import Any

from lukisan import jhm17, jpeg, jxl, libaom, maroontree, png, tiff, webp
from lukisan._util import resolve

__all__ = ["encode"]

_ENCODERS: dict[str, tuple[Any, type]] = {
    "jxl": (jxl, jxl.JxlOptions),
    "jpeg": (jpeg, jpeg.JpegOptions),
    "jhm17": (jhm17, jhm17.Jhm17Options),
    "libaom": (libaom, libaom.LibaomOptions),
    "maroontree": (maroontree, maroontree.MaroontreeOptions),
    "png": (png, png.PngOptions),
    "tiff": (tiff, tiff.TiffOptions),
    "webp": (webp, webp.WebpOptions),
}
_ALIASES = {"avif": "libaom", "jpegli": "jpeg"}
_MODES = {1: "L", 2: "LA", 3: "RGB", 4: "RGBA"}
_SAMPLES = {"B": 8, "b": 8, "H": 16, "h": 16, "I": 32, "i": 32, "f": 32}


def _shape(view: memoryview) -> tuple[int, int, int]:
    """`(height, width, channels)` of a shaped buffer."""
    shape = view.shape or ()
    if len(shape) not in (2, 3):
        raise TypeError("pass width and height, or a (height, width[, channels]) array")
    return shape[0], shape[1], shape[2] if len(shape) == 3 else 1


@dataclass
class Array:
    """A shaped buffer dressed as a gambaran image, to share its format tables."""

    data: memoryview
    width: int
    height: int
    channels: int
    mode: str
    bit_depth: int
    is_float: bool
    icc_profile: None = None
    exif: None = None
    cicp: None = None

    def __buffer__(self, flags: int) -> memoryview:
        return self.data

    @classmethod
    def of(cls, data: Any, bit_depth: int | None = None, mode: str | None = None) -> Array:
        """Reads size, layout and depth off a `(height, width[, channels])` buffer."""
        view = memoryview(data)
        height, width, channels = _shape(view)
        format = view.format.lstrip("@=<>!")
        depth = _SAMPLES.get(format)
        if depth is None or channels not in _MODES:
            raise ValueError(
                f"cannot infer a pixel format from {channels} channels of {view.format!r} samples; pass format=",
            )
        is_float = format == "f"
        signed = format in ("b", "h", "i")
        if signed and (channels != 1 or (mode is not None and mode not in ("I;16S", "I;32S", "I"))):
            raise ValueError("signed colour samples have no gambaran mode; convert them to unsigned first")
        if mode is None:
            if channels != 1:
                mode = _MODES[channels]
            elif is_float:
                mode = "F"
            elif signed:
                mode = "I;32S" if depth == 32 else "I;16S"
            elif depth == 8:
                mode = "L"
            elif depth == 32:
                mode = "I;32"
            else:
                mode = "I;16"
        return cls(view, width, height, channels, mode, bit_depth or depth, is_float)


def _keywords(options: Any, options_type: type) -> dict[str, Any]:
    """The fields of an options object that were changed from their defaults."""
    if not isinstance(options, options_type):
        raise TypeError(f"options must be a {options_type.__name__} instance")
    changed = ((field, getattr(options, field.name)) for field in fields(options))
    return {field.name: value for field, value in changed if value != field.default}


def encode(
    source: Any,
    output: str,
    /,
    width: int | None = None,
    height: int | None = None,
    *,
    options: Any = None,
    **overrides: Any,
) -> bytes:
    """Encodes an image into `output`.

    `output` is "jxl", "jpeg", "png", "tiff", "webp" or "avif" (libaom), or an
    encoder by name: "jpegli", "jhm17", "libaom", "maroontree".

    `source` may be a gambaran or Pillow image, a `(height, width[, channels])`
    array, or any pixel buffer together with width and height. The first three
    bring their own size and pixel format. Pass the encoder's options object as
    `options`, or its fields as keywords.
    """
    name = _ALIASES.get(output, output)
    if name not in _ENCODERS:
        known = ", ".join(sorted([*_ENCODERS, *_ALIASES]))
        raise ValueError(f"unknown output format {output!r}; expected one of {known}")
    module, options_type = _ENCODERS[name]
    if options is not None and overrides:
        raise TypeError("pass either options or keyword options, not both")
    if (width is None) != (height is None):
        raise TypeError("pass both width and height, or neither")

    pillow_image = sys.modules.get("PIL.Image")
    if pillow_image is not None and isinstance(source, pillow_image.Image):
        integration = "pillow"
    elif hasattr(source, "mode") and hasattr(source, "bit_depth"):
        integration = "gambaran"
    else:
        integration = None

    if integration is None and width is not None and height is not None:
        return module.encode(source, width, height, resolve(options, overrides, options_type, "options"))
    if integration is not None and width is not None:
        raise TypeError("width and height come from the image")

    keywords = overrides if options is None else _keywords(options, options_type)
    if integration is None:
        if "format" in keywords:
            rows, columns, _ = _shape(memoryview(source))
            return module.encode(source, columns, rows, **keywords)
        source = Array.of(source, keywords.pop("bit_depth", None))
        integration = "gambaran"

    # Imported here so that `import lukisan` stays free of both integrations.
    from lukisan import gambaran, pillow

    encoders = gambaran if integration == "gambaran" else pillow
    return getattr(encoders, f"encode_{name}")(source, **keywords)
