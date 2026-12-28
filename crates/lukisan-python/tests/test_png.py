"""PNG encoding."""

from __future__ import annotations

import io
from array import array
from typing import Any, cast

import pytest
from helpers import gray_image, rgb_image, rgba_image
from PIL import Image

import lukisan


def decode(data: bytes) -> Image.Image:
    image = Image.open(io.BytesIO(data))
    image.load()
    return image


@pytest.mark.parametrize("compression", [0, 1, 6, 9])
@pytest.mark.parametrize(
    ("format_name", "data", "mode"),
    [
        ("gray", gray_image(), "L"),
        ("graya", bytes([90, 200] * 256), "LA"),
        ("rgb", rgb_image(), "RGB"),
        ("rgba", rgba_image(), "RGBA"),
    ],
)
def test_roundtrip_is_exact(format_name: str, data: bytes, mode: str, compression: int) -> None:
    image = decode(lukisan.encode_png(data, 16, 16, format=format_name, compression=compression))
    assert (image.mode, image.size, image.tobytes()) == (mode, (16, 16), data)


@pytest.mark.parametrize(("bit_depth", "sample", "word"), [(10, 1023, 65535), (12, 0x801, 0x8018), (16, 513, 513)])
def test_high_bit_depth(bit_depth: int, sample: int, word: int) -> None:
    out = lukisan.encode_png(array("H", [sample] * 4), 2, 2, format="gray", bit_depth=bit_depth)
    assert out[24] == 16
    assert (b"sBIT" in out) == (bit_depth != 16)
    assert decode(out).getpixel((1, 1)) == word


def test_metadata_chunks() -> None:
    out = lukisan.encode_png(rgb_image(), 16, 16, color="bt2020_pq", exif=b"MM\x00*\x00\x00\x00\x08\x00\x00")
    assert b"cICP\x09\x10\x00\x01" in out
    assert out.index(b"eXIf") < out.index(b"IDAT")
    icc = bytes(range(128))
    assert decode(lukisan.encode_png(rgb_image(), 16, 16, icc_profile=icc)).info["icc_profile"] == icc


def chunk_names(data: bytes) -> list[str]:
    names, at = [], 8
    while at < len(data):
        names.append(data[at + 4 : at + 8].decode())
        at += int.from_bytes(data[at : at + 4], "big") + 12
    return names


@pytest.mark.parametrize("bit_depth", [1, 2, 4, 8])
def test_indexed(bit_depth: int) -> None:
    # 13 wide, so packed rows end in the middle of a byte.
    entries = 1 << bit_depth
    palette = bytes(value for index in range(entries) for value in (index, 255 - index, 7))
    indices = bytes((x + y) % entries for y in range(5) for x in range(13))
    out = lukisan.encode_png(
        indices, 13, 5, format="indexed", bit_depth=bit_depth, palette=palette, transparency=b"\x00", color="srgb"
    )
    image = decode(out)
    assert (image.mode, image.tobytes()) == ("P", indices)
    assert image.convert("RGBA").getpixel((1, 0)) == (1, 254, 7, 255)
    assert image.convert("RGBA").getpixel((0, 0)) == (0, 255, 7, 0)
    names = chunk_names(out)
    assert names.index("cICP") < names.index("PLTE") < names.index("tRNS") < names.index("IDAT")


@pytest.mark.parametrize("bit_depth", [1, 2, 4])
def test_low_depth_gray(bit_depth: int) -> None:
    top = (1 << bit_depth) - 1
    data = bytes((x + y) % (top + 1) for y in range(5) for x in range(13))
    out = lukisan.encode_png(data, 13, 5, format="gray", bit_depth=bit_depth)
    assert out[24] == bit_depth
    assert decode(out).convert("L").tobytes() == bytes(value * (255 // top) for value in data)


@pytest.mark.parametrize("options", [{"filter": member} for member in lukisan.PngFilter] + [{"ultra_fast": True}])
def test_filters_are_lossless(options: dict[str, Any]) -> None:
    assert decode(lukisan.encode_png(rgb_image(), 16, 16, **options)).tobytes() == rgb_image()


def test_filter_reaches_the_encoder() -> None:
    assert len({lukisan.encode_png(rgb_image(), 16, 16, filter=name) for name in ("none", "sub", "up", "paeth")}) == 4


def test_ancillary_chunks() -> None:
    text = {"Title": "caf\u00e9", "Comment": "\u65e5\u672c"}
    for compress in (False, True):
        out = lukisan.encode_png(
            rgb_image(),
            16,
            16,
            dpi=300,
            gamma=0.45455,
            chromaticities=(0.3127, 0.329, 0.64, 0.33, 0.3, 0.6, 0.15, 0.06),
            text=text,
            compress_text=compress,
        )
        image = decode(out)
        assert image.info["dpi"] == pytest.approx((300, 300), abs=0.01)
        assert image.info["gamma"] == pytest.approx(0.45455)
        assert image.info["chromaticity"][:2] == pytest.approx((0.3127, 0.329))
        assert {key: cast("Any", image).text[key] for key in text} == text
        assert ("zTXt" if compress else "tEXt") in chunk_names(out)
    assert decode(lukisan.encode_png(rgb_image(), 16, 16, srgb_intent="relative")).info["srgb"] == 1


@pytest.mark.parametrize(
    ("options", "message"),
    [
        ({"format": "indexed"}, "palette"),
        ({"format": "indexed", "palette": bytes(4)}, "triples"),
        ({"format": "indexed", "palette": bytes(9), "bit_depth": 1}, "triples"),
        ({"format": "indexed", "palette": bytes(3), "transparency": bytes(2)}, "transparency"),
        ({"palette": bytes(3)}, "indexed"),
        ({"bit_depth": 4}, "bit_depth"),
        ({"ultra_fast": True, "compression": 3}, "not both"),
        ({"srgb_intent": "absolute", "gamma": 0.5}, "srgb_intent"),
        ({"chromaticities": (0.1,)}, "8 values"),
        ({"dpi": 0}, "dpi"),
    ],
)
def test_option_conflicts(options: dict[str, Any], message: str) -> None:
    with pytest.raises(ValueError, match=message):
        lukisan.encode_png(rgb_image(), 16, 16, **options)


def alpha(data: bytes) -> list[int]:
    return list(decode(data).convert("RGBA").tobytes()[3::4])


@pytest.mark.parametrize("bit_depth", [1, 2, 4, 8, 10, 12, 16])
def test_transparent_gray(bit_depth: int) -> None:
    top = (1 << bit_depth) - 1
    values = [0, top]
    data = bytes(values) if bit_depth <= 8 else array("H", values)
    out = lukisan.encode_png(data, 2, 1, format="gray", bit_depth=bit_depth, transparent_color=top)
    names = chunk_names(out)
    assert names.index("tRNS") < names.index("IDAT")
    at = out.index(b"tRNS") + 4
    # The key is stored the way the samples are: widened for 10 and 12-bit.
    assert int.from_bytes(out[at : at + 2], "big") == (top if bit_depth <= 8 else 65535)
    # Pillow ignores the key of 2 and 4-bit gray, so only the stored bytes are checked there.
    if bit_depth in (1, 8):
        assert alpha(out) == [255, 0]


def test_transparent_rgb() -> None:
    out = lukisan.encode_png(bytes([1, 2, 3, 1, 2, 4]), 2, 1, transparent_color=(1, 2, 3))
    assert alpha(out) == [0, 255]


@pytest.mark.parametrize(
    "options",
    [
        {"format": "rgb", "transparent_color": 1},
        {"format": "gray", "transparent_color": (1, 2, 3)},
        {"format": "gray", "transparent_color": 256},
        {"format": "rgba", "transparent_color": (1, 2, 3)},
    ],
    ids=str,
)
def test_bad_transparent_color(options: dict[str, Any]) -> None:
    with pytest.raises(ValueError, match="transparent_color"):
        lukisan.encode_png(bytes(16 * 16 * 4), 16, 16, **options)


def test_index_outside_the_palette() -> None:
    with pytest.raises(ValueError, match=r"0\.\.=1"):
        lukisan.encode_png(bytes([0, 2]), 2, 1, format="indexed", palette=bytes(6))


def test_bad_text() -> None:
    with pytest.raises(lukisan.PngError):
        lukisan.encode_png(rgb_image(), 16, 16, text={"k" * 80: "v"})
    with pytest.raises(TypeError, match="text"):
        lukisan.encode_png(rgb_image(), 16, 16, text={"k": 1})


def test_errors() -> None:
    with pytest.raises(TypeError, match="bogus"):
        lukisan.encode_png(rgb_image(), 16, 16, bogus=1)
    with pytest.raises(ValueError, match="compression"):
        lukisan.encode_png(rgb_image(), 16, 16, compression=10)
    with pytest.raises(ValueError, match="pixel values"):
        lukisan.encode_png(array("H", [1024]), 1, 1, format="gray", bit_depth=10)
    with pytest.raises(ValueError, match="non-zero"):
        lukisan.encode_png(b"", 0, 1)


@pytest.mark.parametrize(
    ("shades", "expected_depth", "expected_color_type"),
    [
        ([0, 255], 1, 0),
        ([0, 85, 170, 255], 2, 0),
        ([i * 17 for i in range(16)], 4, 0),
        ([12, 240], 1, 3),
        ([0, 42, 130, 255], 2, 3),
        ([i * 15 + 3 for i in range(12)], 4, 3),
        ([i * 14 for i in range(17)], 8, 0),
    ],
)
def test_pack_gray_roundtrip(shades: list[int], expected_depth: int, expected_color_type: int) -> None:
    data = bytes(shades[i % len(shades)] for i in range(13 * 7))
    out = lukisan.encode_png(data, 13, 7, format="gray", pack_gray=True)
    assert (out[24], out[25]) == (expected_depth, expected_color_type)
    assert decode(out).convert("L").tobytes() == data
