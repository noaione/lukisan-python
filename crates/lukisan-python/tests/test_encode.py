"""lukisan.encode: one entry point over every encoder and input kind."""

from __future__ import annotations

import io
import subprocess
import sys
from array import array
from typing import Any, Literal

import pytest
from helpers import rgb_image
from PIL import Image

import lukisan

OUTPUTS = ["jxl", "jpeg", "jpegli", "jhm17", "avif", "libaom", "maroontree", "png", "tiff", "webp"]


def shaped(channels: int = 3, code: Literal["B", "H"] = "B", size: int = 16) -> memoryview:
    values = array(code, [100] * (size * size * channels))
    return memoryview(values.tobytes()).cast(code, [size, size, channels])


@pytest.mark.parametrize("output", OUTPUTS)
def test_every_output_takes_every_input(output: str) -> None:
    raw = lukisan.encode(rgb_image(), output, 16, 16)
    array_file = lukisan.encode(memoryview(rgb_image()).cast("B", [16, 16, 3]), output)
    pillow = lukisan.encode(Image.frombytes("RGB", (16, 16), rgb_image()), output)
    assert raw == array_file == pillow


@pytest.mark.parametrize("output", ["png", "tiff", "webp", "avif", "maroontree", "jxl"])
def test_alpha_and_palette_images(output: str) -> None:
    assert lukisan.encode(shaped(4), output)
    assert lukisan.encode(Image.new("P", (16, 16)), output)


def test_inferred_layouts_are_kept() -> None:
    assert Image.open(io.BytesIO(lukisan.encode(shaped(4), "png"))).mode == "RGBA"
    assert Image.open(io.BytesIO(lukisan.encode(shaped(1, "H"), "png"))).mode == "I;16"
    wide = Image.frombytes("I;16B", (16, 16), bytes([1, 0]) * 256)
    assert Image.open(io.BytesIO(lukisan.encode(wide, "png"))).getpixel((0, 0)) == 256
    inks = Image.new("CMYK", (16, 16), (200, 40, 0, 10))
    assert Image.open(io.BytesIO(lukisan.encode(inks, "tiff"))).getpixel((0, 0)) == (200, 40, 0, 10)
    assert lukisan.encode(shaped(3, "H"), "avif", bit_depth=10)
    assert lukisan.encode(shaped(4), "jpeg", format="cmyk")


@pytest.mark.parametrize(
    ("output", "options"),
    [("jxl", lukisan.JxlOptions(lossless=True)), ("png", lukisan.PngOptions(compression=9))],
)
def test_options_object(output: str, options: Any) -> None:
    expected = lukisan.encode(rgb_image(), output, 16, 16, options=options)
    assert lukisan.encode(Image.frombytes("RGB", (16, 16), rgb_image()), output, options=options) == expected


@pytest.mark.parametrize(
    ("source", "arguments", "keywords", "error", "match"),
    [
        (b"abc", ("gif",), {}, ValueError, "unknown output"),
        (b"abc", ("png",), {}, TypeError, "width and height"),
        (b"abc", ("png", 1), {}, TypeError, "both width and height"),
        (Image.new("RGB", (1, 1)), ("png", 1, 1), {}, TypeError, "come from the image"),
        (b"abc", ("png", 1, 1), {"options": lukisan.PngOptions(), "compression": 1}, TypeError, "not both"),
        (b"abc", ("png", 1, 1), {"options": lukisan.WebpOptions()}, TypeError, "PngOptions"),
        (shaped(5), ("png",), {}, ValueError, "cannot infer"),
        (Image.new("CMYK", (16, 16)), ("png",), {}, ValueError, "CMYK"),
    ],
)
def test_wrong_calls(source: Any, arguments: tuple, keywords: dict, error: type, match: str) -> None:
    with pytest.raises(error, match=match):
        lukisan.encode(source, *arguments, **keywords)


def test_encoding_a_buffer_imports_no_integration_dependency() -> None:
    code = (
        "import sys, lukisan; lukisan.encode(memoryview(bytes(192)).cast('B', [8, 8, 3]), 'png');"
        "assert not {'PIL', 'numpy', 'gambaran'} & set(sys.modules)"
    )
    subprocess.run([sys.executable, "-c", code], check=True)
