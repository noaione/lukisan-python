"""Fast lossless encoding."""

from __future__ import annotations

import pytest
from conftest import requires_djxl
from helpers import (
    JXL_CODESTREAM,
    gray_image,
    rgb16_image,
    rgb_image,
    rgba_image,
)

import lukisan


def test_fast_lossless_rgb() -> None:
    encoded = lukisan.encode_fast_lossless(rgb_image(), 16, 16)
    assert encoded.startswith(JXL_CODESTREAM)


def test_fast_lossless_rgba_and_gray() -> None:
    assert lukisan.encode_fast_lossless(rgba_image(), 16, 16, format="rgba8")
    assert lukisan.encode_fast_lossless(gray_image(), 16, 16, format="gray8")


def test_fast_lossless_16bit() -> None:
    assert lukisan.encode_fast_lossless(rgb16_image(), 8, 8, format="rgb16")


def test_fast_lossless_options_object() -> None:
    options = lukisan.FastLosslessOptions(format="rgba8", alpha_premultiplied=True)
    assert options.encode(rgba_image(), 16, 16)


def test_fast_lossless_rejects_float() -> None:
    with pytest.raises(ValueError, match="format"):
        lukisan.encode_fast_lossless(b"\x00" * 12, 2, 2, format="rgb_f32")


@requires_djxl
def test_fast_lossless_is_exact() -> None:
    from helpers import decode_jxl

    pixels = rgb_image(16, 16)
    encoded = lukisan.encode_fast_lossless(pixels, 16, 16)
    assert decode_jxl(encoded).tobytes() == pixels
