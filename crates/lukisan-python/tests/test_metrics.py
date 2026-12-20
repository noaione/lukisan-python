"""Perceptual metrics."""

from __future__ import annotations

import io
from array import array

import numpy as np
import pytest
from conftest import requires_djxl
from helpers import rgb_image
from PIL import Image

import lukisan


def _wide(pixels: bytes) -> array:
    return array("H", [value * 257 for value in pixels])


def _floats(pixels: bytes) -> array:
    return array("f", [value / 255.0 for value in pixels])


def _noisy(pixels: bytes) -> bytes:
    return bytes((value + (12 if index % 11 == 0 else 0)) % 256 for index, value in enumerate(pixels))


def test_identical_images_score_100() -> None:
    pixels = rgb_image(32, 32)
    assert lukisan.ssimulacra2(pixels, pixels, 32, 32) == pytest.approx(100.0)


def test_identical_images_score_100_in_every_format() -> None:
    pixels = rgb_image(32, 32)
    assert lukisan.ssimulacra2(_wide(pixels), _wide(pixels), 32, 32, format="rgb16") == pytest.approx(100.0)
    assert lukisan.ssimulacra2(_floats(pixels), _floats(pixels), 32, 32, format="rgb_f32") == pytest.approx(100.0)


def test_distortion_lowers_the_score() -> None:
    pixels = rgb_image(32, 32)
    score = lukisan.ssimulacra2(pixels, _noisy(pixels), 32, 32)
    assert 0.0 < score < 100.0


def test_metric_tracks_encoder_quality() -> None:
    pixels = rgb_image(64, 64)
    decoded = []
    for quality in (95, 40):
        data = lukisan.encode_jpeg(pixels, 64, 64, quality=quality)
        decoded.append(Image.open(io.BytesIO(data)).convert("RGB").tobytes())
    high = lukisan.ssimulacra2(pixels, decoded[0], 64, 64)
    low = lukisan.ssimulacra2(pixels, decoded[1], 64, 64)
    assert high > low


def test_writable_buffers_are_accepted() -> None:
    pixels = rgb_image(32, 32)
    assert lukisan.ssimulacra2(bytearray(pixels), bytearray(pixels), 32, 32) == pytest.approx(100.0)


def test_non_contiguous_rejected() -> None:
    pixels = np.zeros((32, 32, 3), dtype=np.uint8)
    with pytest.raises(ValueError, match="C-contiguous"):
        lukisan.ssimulacra2(pixels[::2], pixels[::2], 16, 32)


def test_buffer_length_mismatch() -> None:
    pixels = rgb_image(32, 32)
    with pytest.raises(ValueError, match="distorted pixel buffer holds"):
        lukisan.ssimulacra2(pixels, pixels[:-3], 32, 32)


def test_images_must_be_at_least_8x8() -> None:
    pixels = rgb_image(4, 4)
    with pytest.raises(ValueError, match="8x8"):
        lukisan.ssimulacra2(pixels, pixels, 4, 4)


def test_unknown_format() -> None:
    pixels = rgb_image(32, 32)
    with pytest.raises(ValueError, match="expected one of: rgb8"):
        lukisan.ssimulacra2(pixels, pixels, 32, 32, format="gray8")


def test_zero_dimensions() -> None:
    with pytest.raises(ValueError, match="non-zero"):
        lukisan.ssimulacra2(b"", b"", 0, 0)


@requires_djxl
def test_lossless_roundtrip_scores_100() -> None:
    from helpers import decode_jxl

    pixels = rgb_image(32, 32)
    data = lukisan.encode_jxl(pixels, 32, 32, lossless=True)
    assert lukisan.ssimulacra2(pixels, decode_jxl(data).tobytes(), 32, 32) == pytest.approx(100.0)
