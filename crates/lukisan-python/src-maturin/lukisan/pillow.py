"""Pillow integration for lukisan.

This module derives the pixel format and buffer from a PIL image, so callers
do not have to describe the layout themselves. The image's ICC profile and Exif
are carried over; passing `icc_profile` or `exif`, even None, wins.

Pillow and NumPy are imported lazily through get_pillow() and get_numpy(), so
importing lukisan (or this module) never fails when they are not installed.
"""

from __future__ import annotations

import functools
from array import array
from enum import StrEnum
from typing import TYPE_CHECKING, Any

from lukisan import gambaran, jhm17, jpeg, jxl
from lukisan._util import INVERT
from lukisan.dispatch import Array

if TYPE_CHECKING:
    from PIL import Image

__all__ = [
    "encode_jhm17",
    "encode_jpeg",
    "encode_jxl",
    "encode_libaom",
    "encode_maroontree",
    "encode_png",
    "encode_tiff",
    "encode_webp",
    "format_from_image",
    "get_numpy",
    "get_pillow",
]

_JXL_MODES: dict[str, str] = {
    "L": "gray8",
    "LA": "graya8",
    "RGB": "rgb8",
    "RGBA": "rgba8",
    "CMYK": "cmyk8",
    "I;16": "gray16",
    "I;16B": "gray16",
    "I;16L": "gray16",
    "I;16N": "gray16",
    "F": "gray_f32",
}

_JPEG_MODES: dict[str, str] = {
    "L": "gray",
    "RGB": "rgb",
    "RGBA": "ext_rgba",
    "RGBX": "ext_rgbx",
    "CMYK": "cmyk",
    "YCbCr": "ycbcr",
    "I;16": "gray16",
    "I;16B": "gray16",
    "I;16L": "gray16",
    "I;16N": "gray16",
    "F": "gray_f32",
}

_JHM17_MODES: dict[str, str] = {
    "L": "gray",
    "RGB": "rgb",
    "RGBA": "rgba",
    "CMYK": "cmyk",
    "YCbCr": "ycbcr",
}

# Naming the colour another way means the image's profile must not override it.
_COLOUR_OPTIONS = ("color", "color_space", "primaries", "transfer_function", "white_point", "gamma", "chromaticities")

_PALETTE_MODES = frozenset({"1", "P", "PA"})
_COLOUR_MODES = frozenset({"LAB", "HSV", "YCbCr"})


class _Target(StrEnum):
    """Encoder whose input layout is being resolved."""

    JXL = "jxl"
    JPEG = "jpeg"
    JHM17 = "jhm17"


_MODE_TABLES: dict[_Target, dict[str, str]] = {
    _Target.JXL: _JXL_MODES,
    _Target.JPEG: _JPEG_MODES,
    _Target.JHM17: _JHM17_MODES,
}


@functools.lru_cache(maxsize=1)
def get_pillow() -> Any:
    """Imports Pillow on first use."""
    try:
        from PIL import Image
    except ImportError as exc:
        raise ImportError(
            "Pillow is required for lukisan.pillow; install it with pip install lukisan[pillow].",
        ) from exc
    return Image


@functools.lru_cache(maxsize=1)
def get_numpy() -> Any:
    """Imports NumPy on first use."""
    try:
        import numpy
    except ImportError as exc:
        raise ImportError(
            "NumPy is required for lukisan.pillow; install it with pip install lukisan[pillow].",
        ) from exc
    return numpy


def _typed_buffer(typecode: str, samples: Any) -> array:
    """Wraps wide samples in an array so the buffer exposes the right format."""
    buffer = array(typecode)
    buffer.frombytes(samples.tobytes())
    return buffer


def _normalize(image: "Image.Image", target: _Target) -> "Image.Image":
    """Converts modes that have no direct pixel format into a supported one."""
    mode = image.mode
    if target is _Target.JXL:
        if mode in _PALETTE_MODES:
            opaque = mode == "1" or "transparency" not in image.info
            return image.convert("RGB" if opaque else "RGBA")
        if mode in _COLOUR_MODES or mode in {"RGBX", "RGBa"}:
            return image.convert("RGBA" if "A" in mode else "RGB")
        if mode == "I":
            return image.convert("I;16")
        return image
    # JPEG and jhm17 both drop alpha from grayscale and have no palette mode.
    if mode == "LA":
        return image.convert("L")
    if mode in _PALETTE_MODES:
        opaque = mode == "1" or "transparency" not in image.info
        return image.convert("RGB" if opaque else "RGBA")
    # jhm17 reads YCbCr directly, while jpegli expects RGB.
    if mode in _COLOUR_MODES and (target is _Target.JPEG or mode != "YCbCr"):
        return image.convert("RGB")
    if mode == "RGBa" or (target is _Target.JHM17 and mode == "RGBX"):
        return image.convert("RGB")
    if mode == "I":
        return image.convert("I;16")
    return image


def _buffer_from_image(image: "Image.Image") -> Any:
    numpy = get_numpy()
    samples = numpy.asarray(image)
    if samples.dtype == numpy.uint8:
        return numpy.ascontiguousarray(samples).tobytes()
    if samples.dtype == numpy.uint16:
        return _typed_buffer("H", samples)
    if samples.dtype == numpy.float32:
        return _typed_buffer("f", samples)
    if samples.dtype == numpy.int32:
        clipped = numpy.clip(samples, 0, 65535).astype(numpy.uint16)
        return _typed_buffer("H", clipped)
    raise TypeError(f"unsupported Pillow mode {image.mode!r}")


def _prepare(image: "Image.Image", target: _Target) -> tuple[Any, int, int, str]:
    Image = get_pillow()
    if not isinstance(image, Image.Image):
        raise TypeError("expected a PIL.Image.Image instance")
    prepared = _normalize(image, target)
    pixel_format = _MODE_TABLES[target].get(prepared.mode)
    if pixel_format is None:
        raise ValueError(f"unsupported Pillow mode {prepared.mode!r} for {target}")
    data = _buffer_from_image(prepared)
    if target is _Target.JPEG and pixel_format == "cmyk":
        # JPEG readers expect Adobe's inverted inks, and jpegli stores what it gets.
        data = data.translate(INVERT)
    return (
        data,
        prepared.width,
        prepared.height,
        pixel_format,
    )


def _metadata(image: "Image.Image", options: dict[str, Any], layout: str, *, exif: bool = True) -> None:
    """Adds the image's profile and Exif to the options.

    `layout` names the pixels being written. A profile for another colour space,
    as left over after converting LAB or a gray image to RGB, is dropped.
    """
    space = b"GRAY" if layout.startswith("gray") else b"CMYK" if layout.startswith("cmyk") else b"RGB "
    profile = image.info.get("icc_profile")
    # Bytes 16 to 20 of an ICC header name the colour space it describes.
    if (
        profile
        and profile[16:20] == space
        and not options.get("xyb")
        and not any(key in options for key in _COLOUR_OPTIONS)
    ):
        options.setdefault("icc_profile", profile)
    data = image.info.get("exif")
    if exif and data:
        options.setdefault("exif", data.removeprefix(b"Exif\0\0"))


def format_from_image(
    image: "Image.Image",
    *,
    jpeg: bool = False,
    jhm17: bool = False,
) -> str:
    """Returns the lukisan pixel format that matches a PIL image.

    Modes without a direct layout are converted first, so the result always
    describes the samples the encoder will receive. Pass `jpeg=True` or
    `jhm17=True` to describe that encoder's input instead of JPEG XL's.
    """
    if jpeg and jhm17:
        raise TypeError("pass either jpeg=True or jhm17=True, not both")
    target = _Target.JXL
    if jhm17:
        target = _Target.JHM17
    elif jpeg:
        target = _Target.JPEG
    _, _, _, pixel_format = _prepare(image, target)
    return pixel_format


def _resolve_format(options: dict[str, Any], pixel_format: str) -> None:
    explicit = options.pop("format", None)
    if explicit is None:
        options["format"] = pixel_format
        return
    if str(explicit) != pixel_format:
        raise ValueError(
            f"format {explicit!r} does not match the image layout ({pixel_format!r})",
        )
    options["format"] = pixel_format


def encode_jxl(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into JPEG XL.

    Extra keyword arguments are forwarded to lukisan.jxl.encode.
    """
    buffer, width, height, pixel_format = _prepare(image, _Target.JXL)
    options = dict(options)
    _resolve_format(options, pixel_format)
    _metadata(image, options, pixel_format)
    return jxl.encode(buffer, width, height, **options)


def encode_jpeg(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into JPEG.

    Extra keyword arguments are forwarded to lukisan.jpeg.encode. Alpha
    channels are encoded as an ignored fourth channel. Exif is not carried,
    because jpegli only takes raw APP segments; use encode_jhm17 when it matters.
    """
    buffer, width, height, pixel_format = _prepare(image, _Target.JPEG)
    options = dict(options)
    _resolve_format(options, pixel_format)
    _metadata(image, options, pixel_format, exif=False)
    return jpeg.encode(buffer, width, height, **options)


def encode_jhm17(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into JPEG with jhm17.

    Extra keyword arguments are forwarded to lukisan.jhm17.encode. Alpha
    channels are encoded as an ignored fourth channel, and 16-bit or float
    images are rejected because jhm17 reads 8-bit samples only.
    """
    buffer, width, height, pixel_format = _prepare(image, _Target.JHM17)
    options = dict(options)
    _resolve_format(options, pixel_format)
    _metadata(image, options, pixel_format)
    return jhm17.encode(buffer, width, height, **options)


def _array(image: "Image.Image") -> Array:
    """Pillow samples with their layout, for the encoders that share gambaran's tables."""
    Image = get_pillow()
    if not isinstance(image, Image.Image):
        raise TypeError("expected a PIL.Image.Image instance")
    mode = image.mode
    transparent = "transparency" in image.info
    if mode == "I":
        image = image.convert("I;16")
    elif mode in _PALETTE_MODES or (transparent and mode in ("L", "RGB")):
        image = image.convert("RGBA" if transparent else "RGB")
    elif mode not in ("L", "LA", "RGB", "RGBA", "CMYK", "F") and not mode.startswith("I;16"):
        image = image.convert("RGBA" if mode == "RGBa" else "RGB")
    samples = get_numpy().asarray(image)
    samples = get_numpy().ascontiguousarray(samples, samples.dtype.newbyteorder("="))
    return Array.of(samples, mode="CMYK" if image.mode == "CMYK" else None)


def _written(array: Array) -> str:
    """The colour family of what an array holds, as _metadata names it."""
    return {"L": "gray", "LA": "gray", "F": "gray", "CMYK": "cmyk"}.get(array.mode, "rgb")


def _encode_indexed_png(image: "Image.Image", options: dict[str, Any]) -> bytes:
    indices = image.tobytes()
    colours = bytearray(image.getpalette("RGBA") or ())
    # Pillow shows an index past the palette as black, and PNG forbids one.
    colours += b"\0\0\0\xff" * (max(indices) + 1 - len(colours) // 4)
    transparency = image.info.get("transparency")
    if isinstance(transparency, int):
        transparency = b"\xff" * transparency + b"\0"
    if transparency:
        alpha = transparency[: len(colours) // 4]
        colours[3 : 4 * len(alpha) : 4] = alpha
    _metadata(image, options, "rgb")
    return gambaran.indexed_png(indices, image.width, image.height, bytes(colours), 4, options)


def encode_png(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into PNG. A "P" image stays indexed."""
    if isinstance(image, get_pillow().Image) and image.mode == "P":
        return _encode_indexed_png(image, options)
    array = _array(image)
    _metadata(image, options, _written(array))
    return gambaran.encode_png(array, **options)


def encode_tiff(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into TIFF. Exif is not carried."""
    array = _array(image)
    _metadata(image, options, _written(array), exif=False)
    return gambaran.encode_tiff(array, **options)


def encode_webp(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into WebP."""
    array = _array(image)
    _metadata(image, options, "rgb")
    return gambaran.encode_webp(array, **options)


def encode_libaom(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into AVIF with libaom."""
    array = _array(image)
    _metadata(image, options, _written(array))
    return gambaran.encode_libaom(array, **options)


def encode_maroontree(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into AVIF with maroontree."""
    array = _array(image)
    _metadata(image, options, _written(array))
    return gambaran.encode_maroontree(array, **options)
