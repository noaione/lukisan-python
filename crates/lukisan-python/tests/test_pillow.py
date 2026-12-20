"""Pillow integration."""

from __future__ import annotations

import io
import subprocess
import sys

import pytest
from conftest import requires_djxl
from helpers import rgb_image
from PIL import Image, ImageCms

import lukisan
import lukisan.pillow as pillow_integration


def test_pillow_is_not_imported_eagerly() -> None:
    code = (
        "import sys, lukisan, lukisan.pillow; "
        "assert 'PIL' not in sys.modules, 'PIL was imported eagerly'; "
        "assert 'numpy' not in sys.modules, 'numpy was imported eagerly'"
    )
    subprocess.run([sys.executable, "-c", code], check=True)


def test_pillow_attribute_is_lazy() -> None:
    assert lukisan.pillow is pillow_integration  # pyrefly: ignore[implicit-import]


def test_pillow_attribute_imports_without_recursion() -> None:
    code = (
        "import lukisan, sys; "
        "module = lukisan.pillow; "
        "assert module.__name__ == 'lukisan.pillow'; "
        "assert 'PIL' not in sys.modules"
    )
    subprocess.run([sys.executable, "-c", code], check=True)


@pytest.mark.parametrize(
    ("mode", "expected"),
    [
        ("1", "rgb8"),
        ("L", "gray8"),
        ("LA", "graya8"),
        ("RGB", "rgb8"),
        ("RGBA", "rgba8"),
        ("CMYK", "cmyk8"),
        ("I;16", "gray16"),
        ("F", "gray_f32"),
    ],
)
def test_format_detection(mode: str, expected: str) -> None:
    image = Image.new(mode, (4, 4))
    assert pillow_integration.format_from_image(image) == expected


def test_palette_with_transparency_becomes_rgba() -> None:
    image = Image.new("P", (4, 4))
    image.putpalette([0, 0, 0, 255, 255, 255] + [0] * 762)
    assert pillow_integration.format_from_image(image) == "rgb8"
    image.info["transparency"] = 0
    assert pillow_integration.format_from_image(image) == "rgba8"


@pytest.mark.parametrize("transparency", [None, 1, b"\x00\x80"])
@pytest.mark.parametrize(("entries", "bit_depth"), [(2, 1), (4, 2), (5, 4), (17, 8)])
def test_png_keeps_a_palette_image_indexed(entries: int, bit_depth: int, transparency: int | bytes | None) -> None:
    image = Image.frombytes("P", (17, 2), bytes(index % entries for index in range(34)))
    image.putpalette([value for index in range(entries) for value in (index, 255 - index, 7)])
    if transparency is not None:
        image.info["transparency"] = transparency
    data = pillow_integration.encode_png(image)
    assert data[24:26] == bytes([bit_depth, 3])  # bit depth, colour type
    assert Image.open(io.BytesIO(data)).convert("RGBA").tobytes() == image.convert("RGBA").tobytes()


def test_png_pads_a_palette_shorter_than_its_indices() -> None:
    image = Image.frombytes("P", (2, 1), bytes([0, 3]))
    image.putpalette([9, 9, 9])
    decoded = Image.open(io.BytesIO(pillow_integration.encode_png(image))).convert("RGB")
    assert decoded.tobytes() == bytes([9, 9, 9, 0, 0, 0])


def test_jpeg_format_detection() -> None:
    assert pillow_integration.format_from_image(Image.new("RGB", (4, 4)), jpeg=True) == "rgb"
    assert pillow_integration.format_from_image(Image.new("L", (4, 4)), jpeg=True) == "gray"
    assert pillow_integration.format_from_image(Image.new("CMYK", (4, 4)), jpeg=True) == "cmyk"
    assert pillow_integration.format_from_image(Image.new("RGBA", (4, 4)), jpeg=True) == "ext_rgba"


def test_jhm17_format_detection() -> None:
    assert pillow_integration.format_from_image(Image.new("RGB", (4, 4)), jhm17=True) == "rgb"
    assert pillow_integration.format_from_image(Image.new("L", (4, 4)), jhm17=True) == "gray"
    assert pillow_integration.format_from_image(Image.new("LA", (4, 4)), jhm17=True) == "gray"
    assert pillow_integration.format_from_image(Image.new("CMYK", (4, 4)), jhm17=True) == "cmyk"
    assert pillow_integration.format_from_image(Image.new("RGBA", (4, 4)), jhm17=True) == "rgba"
    assert pillow_integration.format_from_image(Image.new("YCbCr", (4, 4)), jhm17=True) == "ycbcr"


def test_pillow_encoder_flags_are_exclusive() -> None:
    with pytest.raises(TypeError, match="not both"):
        pillow_integration.format_from_image(Image.new("RGB", (4, 4)), jpeg=True, jhm17=True)


def test_encode_jpeg_from_image() -> None:
    image = Image.frombytes("RGB", (16, 16), rgb_image())
    data = pillow_integration.encode_jpeg(image, quality=90)
    assert data.startswith(b"\xff\xd8")
    assert Image.open(io.BytesIO(data)).size == (16, 16)


def test_encode_jhm17_from_image() -> None:
    image = Image.frombytes("RGB", (16, 16), rgb_image())
    data = pillow_integration.encode_jhm17(image, quality=90)
    assert data.startswith(b"\xff\xd8")
    assert Image.open(io.BytesIO(data)).size == (16, 16)


def test_jhm17_rejects_wide_images() -> None:
    with pytest.raises(ValueError, match="jhm17"):
        pillow_integration.encode_jhm17(Image.new("I;16", (8, 8), 40000))
    with pytest.raises(ValueError, match="jhm17"):
        pillow_integration.encode_jhm17(Image.new("F", (8, 8), 0.5))


def test_encode_jxl_from_gray_image() -> None:
    image = Image.new("L", (8, 8), 128)
    data = pillow_integration.encode_jxl(image, lossless=True)
    assert data


def test_encode_jxl_from_16bit_image() -> None:
    image = Image.new("I;16", (8, 8), 40000)
    data = pillow_integration.encode_jxl(image, lossless=True)
    assert data


def test_encode_jxl_from_float_image() -> None:
    image = Image.new("F", (8, 8), 0.5)
    assert pillow_integration.encode_jxl(image, distance=2.0)


def test_explicit_format_mismatch_is_rejected() -> None:
    image = Image.new("L", (8, 8), 128)
    with pytest.raises(ValueError, match="does not match"):
        pillow_integration.encode_jxl(image, format="rgb8")


def test_non_image_rejected() -> None:
    with pytest.raises(TypeError, match="PIL"):
        pillow_integration.encode_jxl(b"\x00" * 12)  # pyrefly: ignore[bad-argument-type]


@requires_djxl
def test_pillow_lossless_roundtrip() -> None:
    from helpers import decode_jxl

    pixels = rgb_image(16, 16)
    image = Image.frombytes("RGB", (16, 16), pixels)
    encoded = pillow_integration.encode_jxl(image, lossless=True)
    assert decode_jxl(encoded).tobytes() == pixels


def _tagged(mode: str = "RGB") -> tuple[Image.Image, bytes]:
    profile = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
    exif = Image.Exif()
    exif[0x010E] = "kept description"
    image = Image.new(mode, (16, 16))
    image.info.update(icc_profile=profile, exif=exif.tobytes())
    return image, profile


@pytest.mark.parametrize("output", ["jpeg", "jhm17", "png", "tiff", "webp", "avif", "maroontree"])
def test_profile_is_carried(output: str) -> None:
    image, profile = _tagged()
    assert Image.open(io.BytesIO(lukisan.encode(image, output))).info["icc_profile"] == profile
    plain = Image.open(io.BytesIO(lukisan.encode(image, output, icc_profile=None)))
    assert plain.info.get("icc_profile") != profile


@pytest.mark.parametrize("output", ["jhm17", "png", "webp", "avif", "maroontree"])
def test_exif_is_carried(output: str) -> None:
    image, _ = _tagged()
    decoded = Image.open(io.BytesIO(lukisan.encode(image, output)))
    assert decoded.getexif()[0x010E] == "kept description"


def test_jxl_carries_profile_and_exif() -> None:
    image, _ = _tagged()
    kept = lukisan.encode(image, "jxl")
    assert b"Exif" in kept
    assert kept != lukisan.encode(image, "jxl", icc_profile=None)


def test_a_profile_for_other_pixels_is_dropped() -> None:
    # An RGB profile on a gray image, and any profile once a colour is named.
    gray, _ = _tagged("L")
    assert "icc_profile" not in Image.open(io.BytesIO(lukisan.encode(gray, "png"))).info
    image, profile = _tagged()
    named = Image.open(io.BytesIO(lukisan.encode(image, "png", color="display_p3")))
    assert named.info.get("icc_profile") != profile


def test_pillow_xyb_drops_source_icc_and_embeds_xyb_profile() -> None:
    image, _ = _tagged()
    data = pillow_integration.encode_jpeg(image, quality=80, xyb=True)
    estimate = lukisan.estimate_jpeg_quality(data)
    assert (estimate.quality, estimate.table, estimate.xyb) == (80, "jpegli", True)
