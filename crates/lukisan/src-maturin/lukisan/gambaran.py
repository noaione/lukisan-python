"""Saving images decoded by gambaran.

Every function takes a `gambaran.Image`, derives the size, pixel format and
depth, keeps its ICC profile, Exif and colour tag, and borrows the pixels
without a copy. Extra keyword arguments go to the matching encoder.

Nothing is converted behind your back: a layout an encoder cannot take raises
ValueError, and `image.convert()` picks the one you want. TIFF keeps signed and
32-bit integer samples as they are; every other encoder refuses them instead of
reinterpreting the buffer. Only the AVIF and WebP encoders take YUV, and only PNG
takes palette images. gambaran itself is never imported here.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from lukisan import jhm17, jpeg, jxl, libaom, maroontree, png, tiff, webp
from lukisan._lukisan import encode_libaom_yuv, encode_maroontree_yuv, encode_webp_yuv, gambaran_layout
from lukisan._util import INVERT, resolve

__all__ = [
    "encode_jhm17",
    "encode_jpeg",
    "encode_jxl",
    "encode_libaom",
    "encode_maroontree",
    "encode_png",
    "encode_tiff",
    "encode_webp",
]

_MODES = {
    "L": "gray",
    "I;16": "gray",
    "I;16S": "gray",
    "I;32": "gray",
    "I;32S": "gray",
    "I": "gray",
    "F": "gray",
    "LA": "graya",
    "RGB": "rgb",
    "RGBA": "rgba",
    "CMYK": "cmyk",
}

# H.273 (primaries, transfer) pairs with a name; SDR pairs need no tag at all.
_COLORS = {(12, 13): "display_p3", (9, 16): "bt2020_pq", (9, 18): "bt2020_hlg"}
_SDR_PRIMARIES = (1, 2)
_SDR_TRANSFERS = (1, 2, 6, 13)


@dataclass(frozen=True)
class _Layout:
    width: int
    height: int
    mode: str
    name: str
    depth: int
    float: bool
    signed: bool
    icc: bytes | None
    exif: bytes | None


def _read(image: Any) -> _Layout:
    width, height, mode, depth, is_float, is_signed, icc, exif = gambaran_layout(image)
    name = _MODES.get(mode)
    if name is None:
        raise ValueError(f"no encoder takes {mode} images; call image.convert() first")
    if exif is not None:
        exif = exif.removeprefix(b"Exif\0\0")
    return _Layout(width, height, mode, name, depth, is_float, is_signed, icc, exif)


def _refuse(layout: _Layout, encoder: str) -> ValueError:
    if layout.float:
        kind = "float"
    elif layout.signed:
        kind = f"signed {layout.depth}-bit"
    elif layout.depth == 32:
        kind = "32-bit unsigned"
    else:
        kind = f"{layout.depth}-bit"
    return ValueError(f"{encoder} cannot take {kind} {layout.mode} images; call image.convert() first")


def _reject_derived(options: dict[str, Any], *names: str) -> None:
    for name in names:
        if name in options:
            raise TypeError(f"{name!r} comes from the image")


def _metadata(options: dict[str, Any], layout: _Layout, *, exif: bool = True) -> None:
    """Adds the image's profile and Exif; passing the option, even None, wins."""
    options.setdefault("icc_profile", layout.icc)
    if exif:
        options.setdefault("exif", layout.exif)


def _color(options: dict[str, Any], image: Any, key: str | None, names: tuple[str, ...], encoder: str) -> None:
    """Carries a wide gamut or HDR tag over, and refuses to drop one silently."""
    if image.cicp is None or options.get("icc_profile") is not None or (key and key in options):
        return
    primaries, transfer = image.cicp[:2]
    if primaries in _SDR_PRIMARIES and transfer in _SDR_TRANSFERS:
        return
    name = _COLORS.get((primaries, transfer))
    if key and name in names:
        options[key] = name
        return
    raise ValueError(
        f"{encoder} cannot tag colour primaries {primaries} with transfer {transfer}; "
        "pass icc_profile= to say what the samples are",
    )


def encode_jxl(image: Any, **options: Any) -> bytes:
    """Encodes a gambaran image into JPEG XL."""
    layout = _read(image)
    _reject_derived(options, "format")
    if layout.signed or (layout.depth == 32 and not layout.float):
        raise _refuse(layout, "jxl")
    if layout.float:
        pixel_format = None if layout.name in ("graya", "cmyk") else f"{layout.name}_f32"
    elif layout.name == "cmyk":
        pixel_format = f"cmyk{layout.depth}" if layout.depth in (8, 16) else None
    else:
        pixel_format = f"{layout.name}{layout.depth}"
    if pixel_format is None:
        raise _refuse(layout, "jxl")
    _metadata(options, layout)
    _color(options, image, "color_space", tuple(_COLORS.values()), "jxl")
    return jxl.encode(image, layout.width, layout.height, format=pixel_format, **options)


def encode_jpeg(image: Any, **options: Any) -> bytes:
    """Encodes a gambaran image into JPEG with jpegli.

    Alpha is dropped. Exif is not carried, because jpegli only takes raw APP
    segments; use encode_jhm17 when it matters.
    """
    layout = _read(image)
    _reject_derived(options, "format")
    if layout.signed or (layout.depth == 32 and not layout.float):
        raise _refuse(layout, "jpeg")
    formats: dict[tuple[str, int], str] = {
        ("gray", 8): "gray",
        ("gray", 16): "gray16",
        ("gray", 32): "gray_f32",
        ("rgb", 8): "rgb",
        ("rgb", 16): "rgb16",
        ("rgb", 32): "rgb_f32",
        ("rgba", 8): "ext_rgba",
        ("rgba", 16): "rgba16",
        ("cmyk", 8): "cmyk",
    }
    pixel_format = formats.get((layout.name, layout.depth))
    if pixel_format is None:
        raise _refuse(layout, "jpeg")
    if not options.get("xyb"):
        _metadata(options, layout, exif=False)
    _color(options, image, None, (), "jpeg")
    data = image
    if pixel_format == "cmyk":
        # JPEG readers expect Adobe's inverted inks, and jpegli stores what it gets.
        data = memoryview(image).tobytes().translate(INVERT)
    return jpeg.encode(data, layout.width, layout.height, format=pixel_format, **options)


def encode_jhm17(image: Any, **options: Any) -> bytes:
    """Encodes a gambaran image into JPEG with jhm17. Alpha is dropped."""
    layout = _read(image)
    _reject_derived(options, "format")
    if layout.signed or layout.depth != 8 or layout.name == "graya":
        raise _refuse(layout, "jhm17")
    _metadata(options, layout)
    _color(options, image, None, (), "jhm17")
    return jhm17.encode(image, layout.width, layout.height, format=layout.name, **options)


def _encode_avif(module: Any, encoder: str, image: Any, options: dict[str, Any]) -> bytes:
    layout = _read(image)
    _reject_derived(options, "format", "bit_depth")
    if layout.float or layout.signed or layout.depth not in (8, 10, 12) or layout.name == "cmyk":
        raise _refuse(layout, encoder)
    _metadata(options, layout)
    _color(options, image, "color", ("bt2020_pq",), encoder)
    return module.encode(image, layout.width, layout.height, format=layout.name, bit_depth=layout.depth, **options)


def _encode_yuv(encode: Any, options_type: Any, image: Any, options: dict[str, Any]) -> bytes:
    """Hands the planes of a YUV image to an encoder as they are."""
    _reject_derived(options, "format", "bit_depth", "chroma", "color")
    options.setdefault("icc_profile", image.icc_profile)
    options.setdefault("exif", image.exif and image.exif.removeprefix(b"Exif\0\0"))
    return encode(image, resolve(None, options, options_type, "options").to_native())


def _is_yuv(image: Any) -> bool:
    return getattr(image, "mode", None) in ("YUV", "YUVA")


def encode_maroontree(image: Any, **options: Any) -> bytes:
    """Encodes a gambaran image into AVIF with maroontree.

    YUV planes are coded as they are, keeping their depth, subsampling and CICP.
    """
    if _is_yuv(image):
        return _encode_yuv(encode_maroontree_yuv, maroontree.MaroontreeOptions, image, options)
    return _encode_avif(maroontree, "maroontree", image, options)


def encode_libaom(image: Any, **options: Any) -> bytes:
    """Encodes a gambaran image into AVIF with libaom.

    YUV planes are coded as they are, keeping their depth, subsampling and CICP.
    """
    if _is_yuv(image):
        return _encode_yuv(encode_libaom_yuv, libaom.LibaomOptions, image, options)
    return _encode_avif(libaom, "libaom", image, options)


def indexed_png(indices: Any, width: int, height: int, colours: bytes, channels: int, options: dict[str, Any]) -> bytes:
    """Writes palette indices and their RGB or RGBA colour table as an indexed PNG."""
    _reject_derived(options, "format", "bit_depth", "palette", "transparency", "transparent_color")
    entries = len(colours) // channels
    bit_depth = next((depth for depth in (1, 2, 4, 8) if entries <= 1 << depth), None)
    if bit_depth is None:
        raise ValueError(f"png cannot index {entries} colours; call image.convert() first")
    palette = bytearray(colours)
    if channels == 4:
        del palette[3::4]
        # tRNS may stop at the last entry that is not opaque.
        options["transparency"] = colours[3::4].rstrip(b"\xff") or None
    return png.encode(indices, width, height, format="indexed", bit_depth=bit_depth, palette=bytes(palette), **options)


def encode_png(image: Any, **options: Any) -> bytes:
    """Encodes a gambaran image into PNG. A "P" image stays indexed."""
    if getattr(image, "mode", None) == "P":
        colours = memoryview(image.palette)
        if colours.format != "B":
            raise ValueError("png palettes are 8-bit; call image.convert() first")
        options.setdefault("icc_profile", image.icc_profile)
        options.setdefault("exif", image.exif and image.exif.removeprefix(b"Exif\0\0"))
        _color(options, image, "color", tuple(_COLORS.values()), "png")
        return indexed_png(image, image.width, image.height, colours.tobytes(), colours.nbytes // len(colours), options)
    layout = _read(image)
    _reject_derived(options, "format", "bit_depth")
    if layout.float or layout.signed or (layout.depth == 32 and not layout.float) or layout.name == "cmyk":
        raise _refuse(layout, "png")
    _metadata(options, layout)
    _color(options, image, "color", tuple(_COLORS.values()), "png")
    return png.encode(image, layout.width, layout.height, format=layout.name, bit_depth=layout.depth, **options)


def encode_tiff(image: Any, **options: Any) -> bytes:
    """Encodes a gambaran image into TIFF. Exif is not carried."""
    layout = _read(image)
    _reject_derived(options, "format", "bit_depth")
    if layout.depth not in (8, 16, 32):
        raise _refuse(layout, "tiff")
    _metadata(options, layout, exif=False)
    _color(options, image, None, (), "tiff")
    return tiff.encode(image, layout.width, layout.height, format=layout.name, bit_depth=layout.depth, **options)


def encode_webp(image: Any, **options: Any) -> bytes:
    """Encodes a gambaran image into WebP.

    Lossy YUV planes in WebP's own layout (8-bit 4:2:0 BT.601 limited range,
    centred chroma) are coded as they are.
    """
    if _is_yuv(image):
        options.setdefault("icc_profile", image.icc_profile)
        _color(options, image, None, (), "webp")
        return _encode_yuv(encode_webp_yuv, webp.WebpOptions, image, options)
    layout = _read(image)
    _reject_derived(options, "format")
    if layout.signed or layout.depth != 8 or layout.name == "cmyk":
        raise _refuse(layout, "webp")
    _metadata(options, layout)
    _color(options, image, None, (), "webp")
    return webp.encode(image, layout.width, layout.height, format=layout.name, **options)
