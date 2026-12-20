"""Decode round-trips through libjxl (requires djxl)."""

from __future__ import annotations

import pytest
from conftest import requires_djxl
from helpers import (
    decode_jxl,
    decode_jxl_gray,
    gray_image,
    psnr,
    rgb_image,
    rgba_image,
    smooth_rgb_image,
)

import lukisan

pytestmark = requires_djxl


THRESHOLDS = {0.5: 30.0, 1.0: 28.0, 3.0: 22.0}


def test_lossless_rgb_is_bit_exact() -> None:
    pixels = rgb_image(24, 24)
    encoded = lukisan.encode_jxl(pixels, 24, 24, lossless=True)
    assert decode_jxl(encoded).tobytes() == pixels


def test_lossless_rgba_keeps_colour() -> None:
    pixels = rgba_image(16, 16)
    encoded = lukisan.encode_jxl(pixels, 16, 16, format="rgba8", lossless=True)
    assert decode_jxl(encoded).size == (16, 16)


def test_lossless_gray() -> None:
    pixels = gray_image(16, 16)
    encoded = lukisan.encode_jxl(pixels, 16, 16, format="gray8", lossless=True)
    assert decode_jxl_gray(encoded) == pixels


@pytest.mark.parametrize("distance", sorted(THRESHOLDS))
def test_lossy_psnr(distance: float) -> None:
    pixels = smooth_rgb_image(32, 32)
    encoded = lukisan.encode_jxl(pixels, 32, 32, distance=distance, speed="fast")
    score = psnr(pixels, decode_jxl(encoded).tobytes())
    assert score > THRESHOLDS[distance], f"{score:.1f} dB"


def test_progressive_decodes() -> None:
    pixels = rgb_image(24, 24)
    encoded = lukisan.encode_jxl(pixels, 24, 24, progressive=True, progressive_passes=3)
    assert decode_jxl(encoded).size == (24, 24)


def test_fast_lossless_exact() -> None:
    pixels = rgb_image(16, 16)
    encoded = lukisan.encode_fast_lossless(pixels, 16, 16)
    assert decode_jxl(encoded).tobytes() == pixels
