"""JPEG decode round-trips through Pillow."""

from __future__ import annotations

import io
from typing import Any

import pytest
from helpers import gray_image, jpeg_payload, psnr, smooth_rgb_image
from PIL import Image

import lukisan


def _decode(data: bytes) -> bytes:
    return Image.open(io.BytesIO(data)).convert("RGB").tobytes()


def test_quality_controls_psnr() -> None:
    pixels = smooth_rgb_image(48, 48)
    high = lukisan.encode_jpeg(pixels, 48, 48, quality=95, chroma_subsampling="444")
    low = lukisan.encode_jpeg(pixels, 48, 48, quality=40, chroma_subsampling="420")
    high_psnr = psnr(pixels, _decode(high))
    low_psnr = psnr(pixels, _decode(low))
    assert high_psnr > 36.0, high_psnr
    assert low_psnr < high_psnr


def test_distance_controls_quality() -> None:
    pixels = smooth_rgb_image(32, 32)
    near = lukisan.encode_jpeg(pixels, 32, 32, distance=0.5)
    far = lukisan.encode_jpeg(pixels, 32, 32, distance=5.0)
    assert psnr(pixels, _decode(near)) > psnr(pixels, _decode(far))


def test_target_size_search() -> None:
    pixels = smooth_rgb_image(64, 64)
    target = 3000
    data = lukisan.encode_jpeg(pixels, 64, 64, target_size=target)
    assert abs(len(data) - target) < target * 0.25


def test_grayscale_roundtrip() -> None:
    pixels = gray_image(32, 32)
    data = lukisan.encode_jpeg(pixels, 32, 32, format="gray", quality=95)
    image = Image.open(io.BytesIO(data))
    assert image.mode == "L"
    assert image.size == (32, 32)


@pytest.mark.parametrize("format_name", ["rgb16", "rgba16", "rgb_f32", "gray_f32"])
def test_high_precision_inputs(format_name: str) -> None:
    payload = jpeg_payload(format_name, 16, 16)
    data = lukisan.encode_jpeg(payload, 16, 16, format=format_name, quality=90)
    assert Image.open(io.BytesIO(data)).size == (16, 16)


def test_psnr_target() -> None:
    pixels = smooth_rgb_image(32, 32)
    data = lukisan.encode_jpeg(pixels, 32, 32, psnr_target=40.0)
    # jpegli measures the PSNR target differently from the RGB metric here,
    # so only assert that it lands in a high-quality range.
    assert psnr(pixels, _decode(data)) > 32.0


@pytest.mark.parametrize("options", [{"quality": 90, "rgb": True}, {"quality": 100, "yuv": False}])
@pytest.mark.parametrize("jfif", [None, True, False])
def test_rgb_colour_space(options: dict[str, Any], jfif: bool | None) -> None:
    pixels = smooth_rgb_image(16, 16)
    data = lukisan.encode_jpeg(pixels, 16, 16, jfif=jfif, **options)
    # A JFIF marker would make decoders read the RGB samples as YCbCr.
    assert psnr(pixels, _decode(data)) > 30.0
