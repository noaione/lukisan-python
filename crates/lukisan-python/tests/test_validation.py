"""Argument validation for both encoders."""

from __future__ import annotations

import pytest
from helpers import gray_image, jpeg_payload, rgb_image

import lukisan


def test_unknown_option_name() -> None:
    with pytest.raises(TypeError):
        lukisan.encode_jxl(rgb_image(), 16, 16, nonsense=1)
    with pytest.raises(TypeError):
        lukisan.encode_jpeg(rgb_image(), 16, 16, nonsense=1)


def test_unknown_option_in_options_object() -> None:
    options = lukisan.JxlOptions()
    payload = options.to_native()
    payload["bogus"] = True
    with pytest.raises(TypeError, match="bogus"):
        lukisan._lukisan.encode_jxl(rgb_image(), 16, 16, payload)


def test_quality_and_distance_are_exclusive() -> None:
    with pytest.raises(ValueError, match="quality and distance"):
        lukisan.encode_jxl(rgb_image(), 16, 16, quality=90, distance=1.0)
    with pytest.raises(ValueError, match="only one of"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, distance=1.0)


def test_jpeg_multiple_size_controls() -> None:
    with pytest.raises(ValueError, match="only one of"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, target_size=1000, psnr_target=40.0)


def test_quality_range() -> None:
    with pytest.raises(ValueError, match="quality"):
        lukisan.encode_jxl(rgb_image(), 16, 16, quality=0)
    with pytest.raises(ValueError, match="quality"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=0)


def test_distance_range() -> None:
    with pytest.raises(ValueError, match="distance"):
        lukisan.encode_jxl(rgb_image(), 16, 16, distance=0.0)
    with pytest.raises(ValueError, match="distance"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, distance=30.0)


def test_nan_distance_rejected() -> None:
    with pytest.raises(ValueError, match="distance"):
        lukisan.encode_jxl(rgb_image(), 16, 16, distance=float("nan"))


def test_progressive_level_range() -> None:
    with pytest.raises(ValueError, match="progressive_level"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, progressive_level=3)


def test_progressive_passes_range() -> None:
    with pytest.raises(ValueError, match="progressive_passes"):
        lukisan.encode_jxl(rgb_image(), 16, 16, progressive_passes=5)


def test_progressive_shifts_validation() -> None:
    with pytest.raises(ValueError, match="progressive_shifts"):
        lukisan.encode_jxl(rgb_image(), 16, 16, progressive_shifts=[1])
    with pytest.raises(ValueError, match="progressive_shifts"):
        lukisan.encode_jxl(rgb_image(), 16, 16, progressive_shifts=[1, 0, 5])


def test_aq_mode_range() -> None:
    with pytest.raises(ValueError, match="aq_mode"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, aq_mode=3)


def test_smoothing_range() -> None:
    with pytest.raises(ValueError, match="smoothing_factor"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, smoothing_factor=200)


def test_dpi_range() -> None:
    with pytest.raises(ValueError, match="dpi"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, dpi=(0, 72))


def test_restart_interval_range() -> None:
    with pytest.raises(TypeError, match="restart_interval"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, restart_interval=70000)


def test_cmyk_requires_icc() -> None:
    with pytest.raises(ValueError, match="cmyk"):
        lukisan.encode_jxl(b"\x00" * 64, 4, 4, format="cmyk8")


def test_rgb_output_requires_rgb_input() -> None:
    with pytest.raises(ValueError, match="rgb"):
        lukisan.encode_jpeg(gray_image(), 16, 16, format="gray", rgb=True)


def test_rgb_output_requires_444() -> None:
    with pytest.raises(ValueError, match="4:4:4"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, rgb=True, chroma_subsampling="420")


def test_fixed_code_requires_sequential() -> None:
    with pytest.raises(ValueError, match="optimize_coding"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, optimize_coding=False)


def test_buffer_size_mismatch() -> None:
    with pytest.raises(ValueError, match="expected"):
        lukisan.encode_jxl(rgb_image()[:-3], 16, 16)
    with pytest.raises(ValueError, match="expected"):
        lukisan.encode_jpeg(rgb_image()[:-3], 16, 16)


def test_zero_dimensions() -> None:
    with pytest.raises(ValueError, match="non-zero"):
        lukisan.encode_jxl(b"", 0, 0)
    with pytest.raises(ValueError, match="non-zero"):
        lukisan.encode_jpeg(b"", 0, 0)


def test_oversized_dimensions() -> None:
    with pytest.raises(ValueError, match="65500"):
        lukisan.encode_jpeg(b"\x00" * 3, 70000, 1)


def test_bytes_like_metadata_only() -> None:
    with pytest.raises(TypeError, match="bytes-like"):
        lukisan.encode_jxl(rgb_image(), 16, 16, xmp="text")


def test_options_and_keywords_conflict() -> None:
    with pytest.raises(TypeError, match="either"):
        lukisan.jxl.encode(rgb_image(), 16, 16, lukisan.JxlOptions(), quality=90)
    with pytest.raises(TypeError, match="either"):
        lukisan.jpeg.encode(rgb_image(), 16, 16, lukisan.JpegOptions(), quality=90)


def test_grain_lut_length() -> None:
    with pytest.raises(ValueError, match="grain_lut"):
        lukisan.encode_jxl(rgb_image(), 16, 16, grain_lut=[0.5] * 3)


def test_ink_convention_invalid_value() -> None:
    with pytest.raises(ValueError, match="ink_convention"):
        lukisan.encode_jxl(rgb_image(), 16, 16, ink_convention="weird")


def test_hdr_dimensions_for_16bit() -> None:
    payload = jpeg_payload("gray16", 8, 8)
    assert lukisan.encode_jpeg(payload, 8, 8, format="gray16", quality=80)
