"""WebP encoding through libwebp."""

from __future__ import annotations

import io
import random
from typing import Any, cast

import pytest
from helpers import gray_image, psnr, rgb_image, rgba_image, smooth_rgb_image
from PIL import Image, features

import lukisan

pytestmark = pytest.mark.skipif(not features.check("webp"), reason="Pillow has no WebP decoder")


def decode(data: bytes) -> Image.Image:
    image = Image.open(io.BytesIO(data))
    image.load()
    return image


@pytest.mark.parametrize(
    ("format_name", "mode", "data"),
    [
        ("gray", "L", gray_image()),
        ("graya", "LA", bytes([90, 200, 17, 0] * 128)),
        ("rgb", "RGB", rgb_image()),
        ("rgba", "RGBA", rgba_image()),
    ],
)
def test_lossless_is_exact(format_name: str, mode: str, data: bytes) -> None:
    out = lukisan.encode_webp(data, 16, 16, format=format_name, lossless=True, exact=True)
    assert (out[:4], out[8:12]) == (b"RIFF", b"WEBP")
    assert decode(out).convert(mode).tobytes() == data


@pytest.mark.parametrize("sharp_yuv", [False, True])
def test_lossy_is_close(sharp_yuv: bool) -> None:
    # No colour jumps: WebP always subsamples chroma, which blurs hard edges.
    data = bytes(value for y in range(32) for x in range(32) for value in (x * 6, y * 6, 128))
    out = lukisan.encode_webp(data, 32, 32, quality=95, sharp_yuv=sharp_yuv)
    assert psnr(data, decode(out).tobytes()) > 30


def test_threads_do_not_change_the_output() -> None:
    data = smooth_rgb_image(600, 600)
    for lossless in (False, True):
        serial = lukisan.encode_webp(data, 600, 600, lossless=lossless, threads=False)
        assert serial == lukisan.encode_webp(data, 600, 600, lossless=lossless, threads=True)


def test_metadata() -> None:
    icc, exif, xmp = bytes(range(128)), b"MM\x00*\x00\x00\x00\x08\x00\x00", b"<x:xmpmeta/>"
    image = decode(lukisan.encode_webp(rgba_image(), 16, 16, format="rgba", icc_profile=icc, exif=exif, xmp=xmp))
    assert image.mode == "RGBA"
    assert (image.info["icc_profile"], image.info["xmp"]) == (icc, xmp)
    assert image.info["exif"].endswith(exif)


@pytest.mark.parametrize(
    ("options", "message"),
    [({"quality": 101}, "quality"), ({"method": 7}, "method"), ({"alpha_quality": 101}, "alpha_quality")],
)
def test_option_ranges(options: dict[str, int], message: str) -> None:
    with pytest.raises(ValueError, match=message):
        lukisan.encode_webp(rgb_image(), 16, 16, **cast("dict[str, Any]", options))


def textured(width: int = 96, height: int = 96) -> bytes:
    """RGBA with noise, flat areas and varying alpha, so tuning options have something to act on."""
    return bytes(
        value
        for y in range(height)
        for x in range(width)
        for value in (
            (x * y * 7) % 256 if x < width // 2 else 30,
            (x * 13 + y * 5) % 256,
            ((x // 8 + y // 8) % 2) * 200,
            (x * 3 + y * 7 * (y % 3)) % 256,
        )
    )


def webp(**options: Any) -> bytes:
    return lukisan.encode_webp(textured(), 96, 96, format="rgba", **options)


# Each differs from the default output, which shows the value reaches libwebp.
LOSSY_CHANGES: list[dict[str, Any]] = [
    {"preset": "picture"},
    {"preset": "photo"},
    {"preset": "drawing"},
    {"preset": "icon"},
    {"preset": "text"},
    {"segments": 1},
    {"sns_strength": 0},
    {"filter_strength": 0},
    {"filter_sharpness": 7},
    {"filter_type": "simple"},
    {"autofilter": True},
    {"sharp_yuv": True},
    {"preprocessing": 2},
    {"qmax": 40},
    {"qmin": 90},
    {"emulate_jpeg_size": True},
    {"alpha_quality": 10},
    {"alpha_compression": False},
    {"alpha_filtering": "none"},
]


@pytest.mark.parametrize("options", LOSSY_CHANGES, ids=str)
def test_lossy_option_reaches_libwebp(options: dict[str, Any]) -> None:
    out = webp(**options)
    assert out != webp()
    assert decode(out).size == (96, 96)


@pytest.mark.parametrize("options", [{"partition_limit": 100}, {"low_memory": True}], ids=str)
def test_lossy_option_is_accepted(options: dict[str, Any]) -> None:
    assert decode(webp(**options)).size == (96, 96)


@pytest.mark.parametrize("options", [{"partitions": 3}, {"passes": 10}], ids=str)
def test_option_libwebp_reads_at_low_methods(options: dict[str, Any]) -> None:
    assert webp(method=2, **options) != webp(method=2)


def test_explicit_option_overrides_the_preset() -> None:
    assert webp(preset="icon", sns_strength=50, filter_strength=60) == webp()


def test_targets() -> None:
    small, large = webp(target_size=2000), webp(target_size=6000)
    assert len(small) < len(large)
    assert len(webp(target_psnr=25)) < len(webp(target_psnr=40))


def test_lossless_options() -> None:
    # near_lossless is skipped for palette images, so it needs many colours.
    noise = random.Random(5).randbytes(128 * 128 * 3)  # ruff: ignore[suspicious-non-cryptographic-random-usage]
    near = lukisan.encode_webp(noise, 128, 128, lossless=True, near_lossless=0)
    assert decode(near).tobytes() != noise
    assert decode(webp(lossless_level=9, exact=True)).tobytes() == textured()
    assert webp(lossless_level=0) != webp(lossless_level=9)
    for member in lukisan.WebpImageHint:
        assert decode(webp(lossless=True, exact=True, image_hint=member)).tobytes() == textured()


@pytest.mark.parametrize(
    ("options", "message"),
    [
        ({"lossless": True, "preset": "photo"}, "only applies to lossy"),
        ({"lossless_level": 3, "sns_strength": 1}, "only applies to lossy"),
        ({"near_lossless": 60}, "only applies to lossless"),
        ({"lossless": False, "lossless_level": 3}, "contradicts"),
        ({"target_size": 100, "target_psnr": 40}, "not both"),
        ({"target_size": 0}, "target_size"),
        ({"qmin": 50, "qmax": 40}, "qmin"),
        ({"segments": 0}, "segments"),
        ({"passes": 11}, "passes"),
        ({"preset": "bogus"}, "preset"),
    ],
)
def test_option_conflicts(options: dict[str, Any], message: str) -> None:
    with pytest.raises(ValueError, match=message):
        webp(**options)


def test_size_limit() -> None:
    with pytest.raises(ValueError, match="16383"):
        lukisan.encode_webp(b"", 16384, 1)
    assert lukisan.encode_webp(bytes(16383 * 3), 16383, 1)
