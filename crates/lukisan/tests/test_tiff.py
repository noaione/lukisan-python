"""TIFF encoding."""

from __future__ import annotations

import io
import struct
import zlib
from array import array
from typing import Any, cast

import pytest
from helpers import rgb_image, rgba_image
from PIL import Image

import lukisan

CHANNELS = {"gray": 1, "graya": 2, "rgb": 3, "rgba": 4, "cmyk": 4}
TYPECODES = {8: "B", 16: "H", 32: "f"}


def sample_code(bits: int, format_code: int) -> str:
    """The array typecode for a TIFF sample width and SampleFormat tag."""
    if format_code == 3:
        return "f"
    if bits == 8:
        return "b" if format_code == 2 else "B"
    if bits == 16:
        return "h" if format_code == 2 else "H"
    return "i" if format_code == 2 else "I"


def tags(data: bytes) -> dict[int, tuple[Any, ...]]:
    """Reads the integer tags of the first directory of a classic TIFF."""
    order = "<" if data[:2] == b"II" else ">"
    (offset,) = struct.unpack_from(order + "I", data, 4)
    (count,) = struct.unpack_from(order + "H", data, offset)
    result = {}
    for index in range(count):
        entry = offset + 2 + index * 12
        tag, kind, length = struct.unpack_from(order + "HHI", data, entry)
        code = {1: "B", 3: "H", 4: "I"}.get(kind)
        if code is None:
            continue
        size = struct.calcsize(code) * length
        at = entry + 8 if size <= 4 else struct.unpack_from(order + "I", data, entry + 8)[0]
        result[tag] = struct.unpack_from(f"{order}{length}{code}", data, at)
    return result


def samples(data: bytes) -> array:
    """Decodes an uncompressed or deflate TIFF without a library, so every depth can be checked."""
    found = tags(data)
    width, channels, bits = found[256][0], found[277][0], found[258][0]
    raw = b""
    for offset, length in zip(found[273], found[279], strict=True):
        strip = data[offset : offset + length]
        raw += zlib.decompress(strip) if found[259][0] == 8 else strip
    format_code = found.get(339, (1,))[0]
    values = array(sample_code(bits, format_code), raw)
    if found.get(317, (1,))[0] == 2:
        row = width * channels
        half = 1 << (bits - 1)
        for start in range(0, len(values), row):
            for index in range(start + channels, start + row):
                value = values[index] + values[index - channels]
                if format_code == 2:
                    values[index] = (value + half) % (1 << bits) - half
                else:
                    values[index] = value % (1 << bits)
    return values


@pytest.mark.parametrize("bit_depth", [8, 16, 32])
@pytest.mark.parametrize("format_name", list(CHANNELS))
@pytest.mark.parametrize("compression", ["none", "deflate"])
def test_samples_are_exact(format_name: str, bit_depth: int, compression: str) -> None:
    # Large enough to need several strips at every depth.
    width, height = 301, 1200 if bit_depth == 32 else 3600
    count = width * height * CHANNELS[format_name]
    top = {8: 251, 16: 65521, 32: 4099}[bit_depth]
    pattern = array(TYPECODES[bit_depth], (index * 7 % top for index in range(top)))
    pixels = (pattern * (count // top + 1))[:count]
    out = lukisan.encode_tiff(pixels, width, height, format=format_name, bit_depth=bit_depth, compression=compression)
    assert len(tags(out)[273]) > 1
    assert samples(out) == pixels
    assert tags(out).get(338) == ((2,) if format_name in ("graya", "rgba") else None)


@pytest.mark.parametrize("bit_depth", [16, 32])
@pytest.mark.parametrize("format_name", list(CHANNELS))
@pytest.mark.parametrize("compression", ["none", "deflate"])
def test_signed_samples_are_exact(format_name: str, bit_depth: int, compression: str) -> None:
    channels = CHANNELS[format_name]
    limit = 30_000 if bit_depth == 16 else 2_000_000_000
    values = array(
        "h" if bit_depth == 16 else "i",
        [(index * 7919) % (2 * limit + 1) - limit for index in range(16 * 16 * channels)],
    )
    out = lukisan.encode_tiff(
        values,
        16,
        16,
        format=format_name,
        bit_depth=bit_depth,
        compression=compression,
        predictor=compression == "deflate",
    )
    found = tags(out)
    assert found[258] == (bit_depth,) * channels
    assert found[339] == (2,) * channels
    assert samples(out) == values


@pytest.mark.parametrize("format_name", list(CHANNELS))
@pytest.mark.parametrize("compression", ["none", "deflate"])
def test_unsigned_32_bit_samples_are_exact(format_name: str, compression: str) -> None:
    channels = CHANNELS[format_name]
    values = array("I", [(index * 2_654_435_761) & 0xFFFFFFFF for index in range(16 * 16 * channels)])
    out = lukisan.encode_tiff(
        values,
        16,
        16,
        format=format_name,
        bit_depth=32,
        compression=compression,
        predictor=compression == "deflate",
    )
    found = tags(out)
    assert found[258] == (32,) * channels
    assert found[339] == (1,) * channels
    assert samples(out) == values


@pytest.mark.parametrize("compression", list(lukisan.TiffCompression))
@pytest.mark.parametrize(
    ("format_name", "mode", "data"),
    [("rgb", "RGB", rgb_image()), ("rgba", "RGBA", rgba_image()), ("cmyk", "CMYK", rgba_image())],
)
def test_pillow_reads_it(format_name: str, mode: str, data: bytes, compression: str) -> None:
    out = lukisan.encode_tiff(data, 16, 16, format=format_name, compression=compression)
    image = Image.open(io.BytesIO(out))
    assert (image.mode, image.tobytes()) == (mode, data)


def test_rows_per_strip() -> None:
    out = lukisan.encode_tiff(rgb_image(), 16, 16, rows_per_strip=5)
    assert len(tags(out)[273]) == 4
    assert bytes(samples(out)) == rgb_image()
    assert out[2:4] == b"*\x00"  # classic TIFF; BigTIFF is only for huge images


def test_metadata() -> None:
    icc, xmp = bytes(range(128)), b"<x:xmpmeta/>"
    out = lukisan.encode_tiff(rgb_image(), 16, 16, dpi=300, icc_profile=icc, xmp=xmp)
    image = Image.open(io.BytesIO(out))
    assert image.info["dpi"] == (300, 300)
    assert image.info["icc_profile"] == icc
    assert bytes(tags(out)[700]) == xmp


@pytest.mark.parametrize(
    ("options", "message"),
    [
        ({"bit_depth": 10}, "bit_depth"),
        ({"compression": "none", "level": "best"}, "level"),
        ({"compression": "packbits", "predictor": True}, "predictor"),
        ({"dpi": 0}, "dpi"),
        ({"rows_per_strip": 0}, "rows_per_strip"),
        ({"compression": "packbits", "rows_per_strip": 4}, "packbits"),
    ],
)
def test_errors(options: dict[str, object], message: str) -> None:
    with pytest.raises(ValueError, match=message):
        lukisan.encode_tiff(rgb_image(), 16, 16, **cast("dict[str, Any]", options))


def test_predictor_rejects_float_samples() -> None:
    floats = array("f", [0.0] * (16 * 16 * 3))
    with pytest.raises(ValueError, match="predictor"):
        lukisan.encode_tiff(floats, 16, 16, bit_depth=32, predictor=True)
