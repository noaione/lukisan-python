"""Public surface and version reporting."""

from __future__ import annotations

import re

import pytest

import lukisan

ENUM_CASES = [
    (lukisan.Speed, "speed"),
    (lukisan.Orientation, "orientation"),
    (lukisan.CodingTransform, "coding_transform"),
    (lukisan.LossyModular, "lossy_modular"),
    (lukisan.GroupOrder, "group_order"),
    (lukisan.Arbiter, "arbiter"),
    (lukisan.DecodingSpeed, "decoding_speed"),
    (lukisan.ColorSpacePreset, "color_space"),
    (lukisan.WhitePoint, "white_point"),
    (lukisan.Primaries, "primaries"),
    (lukisan.TransferFunction, "transfer_function"),
    (lukisan.RenderingIntent, "rendering_intent"),
]


def test_version_string() -> None:
    assert re.match(r"^\d+\.\d+\.\d+", lukisan.__version__)


def test_all_names_resolve() -> None:
    for name in lukisan.__all__:
        assert hasattr(lukisan, name), name


def test_build_info() -> None:
    info = lukisan.__build_info__
    assert info["lukisan"] == lukisan.__version__
    assert isinstance(info["libjpeg_version"], int)
    assert info["python"]


def test_jpegli_version() -> None:
    version = lukisan.jpegli_version()
    assert version.version.count(".") == 2
    assert version.libjpeg_version > 0


def test_quality_to_distance_is_monotonic() -> None:
    distances = [lukisan.quality_to_distance(quality) for quality in (10, 50, 90, 100)]
    assert distances == sorted(distances, reverse=True)
    assert distances[-1] < distances[0]


@pytest.mark.parametrize(("enum", "option"), ENUM_CASES)
def test_jxl_enum_values_are_accepted(enum: type, option: str) -> None:
    pixel = b"\x80\x80\x80"
    for member in enum:
        encoded = lukisan.encode_jxl(pixel, 1, 1, lossless=True, **{option: member})
        assert encoded[:2] in (b"\xff\x0a", b"\x00\x00")


def test_jpeg_enum_values_are_accepted() -> None:
    pixel = bytes([128] * (4 * 4 * 3))
    for member in lukisan.ChromaSubsampling:
        assert lukisan.encode_jpeg(pixel, 4, 4, quality=80, chroma_subsampling=member)
    for member in lukisan.DensityUnit:
        assert lukisan.encode_jpeg(pixel, 4, 4, quality=80, density_unit=member)


def test_plain_strings_are_accepted() -> None:
    pixel = bytes([128] * (4 * 4 * 3))
    assert lukisan.encode_jxl(pixel, 4, 4, speed="medium_slow", lossless=True)
    assert lukisan.encode_jpeg(pixel, 4, 4, quality=70, chroma_subsampling="422")
