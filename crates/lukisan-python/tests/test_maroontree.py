"""AVIF encoding through the maroontree encoder."""

from __future__ import annotations

import io
from array import array
from typing import Any, cast

import pytest
from helpers import gray_image, psnr, rgb_image, rgba_image, smooth_rgb_image
from PIL import Image, features

import lukisan
from lukisan import MaroontreeOptions

requires_avif = pytest.mark.skipif(not features.check("avif"), reason="Pillow has no AVIF decoder")


def decode(data: bytes) -> Image.Image:
    image = Image.open(io.BytesIO(data))
    image.load()
    return image


def test_container_brand() -> None:
    out = lukisan.encode_maroontree(rgb_image(), 16, 16)
    assert out[4:12] == b"ftypavif"


def test_deterministic() -> None:
    a = lukisan.encode_maroontree(rgb_image(), 16, 16, quality=50)
    b = lukisan.encode_maroontree(rgb_image(), 16, 16, quality=50)
    assert a == b


@requires_avif
@pytest.mark.parametrize(
    ("format_name", "data", "mode"),
    [
        ("gray", gray_image(), "L"),
        ("graya", bytes([90, 200] * 256), "LA"),
        ("rgb", rgb_image(), "RGB"),
        ("rgba", rgba_image(), "RGBA"),
    ],
)
def test_formats_roundtrip(format_name: str, data: bytes, mode: str) -> None:
    out = lukisan.encode_maroontree(data, 16, 16, format=format_name, quality=90)
    image = decode(out)
    assert image.size == (16, 16)
    assert image.mode in (mode, "RGB" if mode == "L" else "RGBA")


@requires_avif
def test_quality_is_close() -> None:
    data = smooth_rgb_image()
    out = lukisan.encode_maroontree(data, 32, 32, quality=95, chroma="444")
    assert psnr(data, decode(out).convert("RGB").tobytes()) > 30


def close(image: Image.Image, expected: tuple[int, int, int]) -> bool:
    pixel = cast("tuple[int, ...]", image.getpixel((5, 5)))
    return all(abs(a - b) <= 4 for a, b in zip(pixel[:3], expected, strict=True))


@requires_avif
def test_channel_order() -> None:
    # Regression: maroontree takes G, B, R planes, so a plain split swapped colours.
    data = bytes([200, 100, 50] * 256)
    assert close(decode(lukisan.encode_maroontree(data, 16, 16, quality=95)), (200, 100, 50))
    data = bytes([200, 100, 50, 255] * 256)
    out = lukisan.encode_maroontree(data, 16, 16, format="rgba", quality=95)
    assert close(decode(out), (200, 100, 50))


@requires_avif
def test_alpha_is_kept() -> None:
    data = bytes(v for _ in range(256) for v in (200, 40, 40, 100))
    out = lukisan.encode_maroontree(data, 16, 16, format="rgba", alpha_quality=100)
    alpha = decode(out).convert("RGBA").getchannel("A")
    assert set(alpha.tobytes()) == {100}


@requires_avif
@pytest.mark.parametrize("depth", [10, 12])
def test_wide_depth(depth: int) -> None:
    samples = array("H", [(i * 7) % (1 << depth) for i in range(16 * 16 * 3)])
    out = lukisan.encode_maroontree(samples, 16, 16, bit_depth=depth)
    assert decode(out).size == (16, 16)


@requires_avif
def test_icc_profile_is_embedded() -> None:
    from PIL import ImageCms

    icc = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
    out = lukisan.encode_maroontree(rgb_image(), 16, 16, icc_profile=icc)
    assert decode(out).info.get("icc_profile") == icc


def test_options_dataclass_and_overrides() -> None:
    options = MaroontreeOptions(quality=40)
    assert lukisan.encode_maroontree(rgb_image(), 16, 16, options) == (
        lukisan.encode_maroontree(rgb_image(), 16, 16, quality=40)
    )
    with pytest.raises(TypeError):
        lukisan.encode_maroontree(rgb_image(), 16, 16, options, quality=10)


def test_unknown_option() -> None:
    with pytest.raises(TypeError, match="unknown maroontree option"):
        lukisan._lukisan.encode_maroontree(rgb_image(), 16, 16, {"nope": 1})


@pytest.mark.parametrize(
    "overrides",
    [
        {"quality": 0},
        {"quality": 101},
        {"alpha_quality": 0},
        {"bit_depth": 9},
        {"qmatrix_level": 16},
        {"speed": "warp"},
    ],
)
def test_invalid_values(overrides: dict[str, Any]) -> None:
    with pytest.raises(ValueError):
        lukisan.encode_maroontree(rgb_image(), 16, 16, **overrides)


def test_buffer_mismatches() -> None:
    with pytest.raises(ValueError):
        lukisan.encode_maroontree(rgb_image(), 15, 16)
    with pytest.raises(ValueError):
        lukisan.encode_maroontree(rgb_image(), 0, 16)
    # 10-bit input needs 16-bit samples, not bytes.
    with pytest.raises(TypeError):
        lukisan.encode_maroontree(rgb_image(), 16, 16, bit_depth=10)


def test_out_of_range_samples_are_rejected() -> None:
    samples = array("H", [1024] * (16 * 16 * 3))
    with pytest.raises(ValueError, match=r"0\.\.=1023"):
        lukisan.encode_maroontree(samples, 16, 16, bit_depth=10)


def test_error_hierarchy() -> None:
    assert issubclass(lukisan.MaroontreeError, lukisan.EncodeError)


def test_av2_encodes_every_format() -> None:
    for format_name, data in [
        ("gray", gray_image()),
        ("graya", bytes([90, 200] * 256)),
        ("rgb", rgb_image()),
        ("rgba", rgba_image()),
    ]:
        out = lukisan.encode_maroontree(data, 16, 16, codec="av2", format=format_name)
        assert out[4:12] == b"ftypavif"


def test_av2_differs_from_av1() -> None:
    av1 = lukisan.encode_maroontree(smooth_rgb_image(), 32, 32, quality=60)
    av2 = lukisan.encode_maroontree(smooth_rgb_image(), 32, 32, quality=60, codec="av2")
    assert av1 != av2


def test_av2_rejects_av1_only_options() -> None:
    with pytest.raises(ValueError, match="only applies to codec"):
        lukisan.encode_maroontree(rgb_image(), 16, 16, codec="av2", wiener=True)
    with pytest.raises(ValueError, match="codec"):
        lukisan.encode_maroontree(rgb_image(), 16, 16, codec="av3")
