"""JPEG XL encoding behaviour."""

from __future__ import annotations

import pytest
from helpers import (
    JXL_CODESTREAM,
    JXL_CONTAINER,
    JXL_FORMAT_LAYOUT,
    jxl_payload,
    rgb16_image,
    rgb_image,
    smooth_rgb_image,
)

import lukisan


def test_lossy_codestream() -> None:
    data = lukisan.encode_jxl(rgb_image(), 16, 16)
    assert data.startswith(JXL_CODESTREAM)


@pytest.mark.parametrize("format_name", sorted(JXL_FORMAT_LAYOUT))
def test_pixel_formats(format_name: str) -> None:
    if format_name.startswith("cmyk"):
        pytest.skip("CMYK formats require a real ICC profile")
    payload = jxl_payload(format_name, 4, 4)
    encoded = lukisan.encode_jxl(payload, 4, 4, format=format_name, lossless=True)
    assert encoded


def test_lossless_roundtrip_size_exceeds_lossy() -> None:
    pixels = rgb_image(32, 32)
    lossy = lukisan.encode_jxl(pixels, 32, 32, distance=1.0)
    lossless = lukisan.encode_jxl(pixels, 32, 32, lossless=True)
    assert len(lossless) > len(lossy)


def test_distance_controls_size() -> None:
    pixels = rgb_image(48, 48)
    high_quality = lukisan.encode_jxl(pixels, 48, 48, distance=0.5)
    low_quality = lukisan.encode_jxl(pixels, 48, 48, distance=6.0)
    assert len(high_quality) > len(low_quality)


def test_quality_option_maps_to_distance() -> None:
    pixels = rgb_image(32, 32)
    encoded = lukisan.encode_jxl(pixels, 32, 32, quality=90)
    assert encoded.startswith(JXL_CODESTREAM)


def test_progressive_output_is_decodable_or_well_formed() -> None:
    encoded = lukisan.encode_jxl(rgb_image(), 16, 16, progressive=True, distance=1.0)
    assert encoded.startswith(JXL_CODESTREAM)


def test_options_object_and_helper() -> None:
    pixels = rgb_image()
    options = lukisan.JxlOptions(distance=2.0, speed=lukisan.Speed.FAST)
    assert options.encode(pixels, 16, 16)
    assert options.to_native()["speed"] == "fast"


def test_container_used_for_metadata() -> None:
    encoded = lukisan.encode_jxl(rgb_image(), 16, 16, exif=b"II*\x00", xmp=b"<x/>")
    assert encoded.startswith(JXL_CONTAINER)


def test_rgb16_lossless() -> None:
    encoded = lukisan.encode_jxl(rgb16_image(), 8, 8, format="rgb16", lossless=True)
    assert encoded.startswith(JXL_CODESTREAM) or encoded.startswith(JXL_CONTAINER)


def test_grain_and_photon_noise() -> None:
    pixels = rgb_image(32, 32)
    grained = lukisan.encode_jxl(pixels, 32, 32, grain="measured", grain_multiplier=1.5)
    assert grained
    photon = lukisan.encode_jxl(pixels, 32, 32, photon_noise_iso=3200.0)
    assert photon
    lut = lukisan.encode_jxl(pixels, 32, 32, grain_lut=[0.1] * 8)
    assert lut


# 64x64 is a single group with a trivial DC frame, so these need a larger image to tell the options apart.
def test_progressive_is_the_cjxl_p_shortcut() -> None:
    pixels = smooth_rgb_image(300, 300)
    shortcut = lukisan.encode_jxl(pixels, 300, 300, progressive=True)
    spelled_out = lukisan.encode_jxl(
        pixels,
        300,
        300,
        qprogressive_ac=True,
        progressive_dc=True,
        group_order="center_first",
        patches=False,
    )
    assert shortcut == spelled_out
    assert shortcut != lukisan.encode_jxl(pixels, 300, 300)


def test_progressive_shortcut_yields_to_explicit_options() -> None:
    pixels = smooth_rgb_image(300, 300)
    no_dc = lukisan.encode_jxl(pixels, 300, 300, progressive=True, progressive_dc=False)
    spelled_out = lukisan.encode_jxl(pixels, 300, 300, qprogressive_ac=True, group_order="center_first", patches=False)
    assert no_dc == spelled_out
    scanline = lukisan.encode_jxl(pixels, 300, 300, progressive=True, group_order="scanline")
    assert scanline != lukisan.encode_jxl(pixels, 300, 300, progressive=True)


def test_qprogressive_ac_alone_is_ac_passes_only() -> None:
    pixels = smooth_rgb_image(300, 300)
    alone = lukisan.encode_jxl(pixels, 300, 300, qprogressive_ac=True)
    assert alone != lukisan.encode_jxl(pixels, 300, 300)
    assert alone != lukisan.encode_jxl(pixels, 300, 300, progressive=True)
