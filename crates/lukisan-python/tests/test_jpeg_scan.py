"""JPEG progressive scan scripts, the scan-script search and APP14."""

from __future__ import annotations

import io

import pytest
from helpers import count_scans, frame_info, gray_image, has_marker, jpeg_segments, rgb_image, smooth_rgb_image
from PIL import Image

import lukisan


def level_two_script(
    components: int = 3,
) -> list[tuple[tuple[int, ...], int, int, int, int]]:
    """Rebuilds jpegli's progressive level 2 script explicitly."""
    scans = [(tuple(range(components)), 0, 0, 0, 0)]
    for component in range(components):
        scans.append(((component,), 1, 2, 0, 0))
        scans.append(((component,), 3, 63, 0, 2))
        scans.append(((component,), 3, 63, 2, 1))
        scans.append(((component,), 3, 63, 1, 0))
    return scans


def test_custom_script_roundtrip() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, scan_script=level_two_script())
    marker, width, height, components, _ = frame_info(data)
    assert (marker, width, height, components) == (0xC2, 16, 16, 3)
    assert count_scans(data) == 13


def test_custom_script_keeps_pixels() -> None:
    default = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90)
    custom = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, scan_script=level_two_script())
    assert Image.open(io.BytesIO(default)).tobytes() == Image.open(io.BytesIO(custom)).tobytes()


def test_script_changes_the_file_size() -> None:
    default = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90)
    spectral = [(tuple(range(3)), 0, 0, 0, 0)]
    spectral += [((component,), 1, 63, 0, 0) for component in range(3)]
    other = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, scan_script=spectral)
    assert len(other) != len(default)
    assert Image.open(io.BytesIO(other)).tobytes() == Image.open(io.BytesIO(default)).tobytes()


def test_search_never_grows_the_file() -> None:
    gray_base = lukisan.encode_jpeg(gray_image(), 16, 16, format="gray", quality=80)
    gray_searched = lukisan.encode_jpeg(
        gray_image(),
        16,
        16,
        format="gray",
        quality=80,
        progressive_search=True,
    )
    assert len(gray_searched) <= len(gray_base)
    assert Image.open(io.BytesIO(gray_base)).tobytes() == Image.open(io.BytesIO(gray_searched)).tobytes()

    rgb_pixels = smooth_rgb_image(64, 64)
    rgb_base = lukisan.encode_jpeg(rgb_pixels, 64, 64, quality=80)
    rgb_searched = lukisan.encode_jpeg(rgb_pixels, 64, 64, quality=80, progressive_search=True)
    assert len(rgb_searched) <= len(rgb_base)
    assert Image.open(io.BytesIO(rgb_base)).tobytes() == Image.open(io.BytesIO(rgb_searched)).tobytes()


def test_search_is_deterministic() -> None:
    plain = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=85)
    disabled = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=85, progressive_search=False)
    assert disabled == plain

    first = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=85, progressive_search=True)
    second = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=85, progressive_search=True)
    assert first == second


def test_search_threads_match_serial() -> None:
    # 256x256 meets the parallel threshold (65536 pixels) in the bridge.
    pixels = smooth_rgb_image(256, 256)
    for quality in (90, 70):
        serial = lukisan.encode_jpeg(pixels, 256, 256, quality=quality, progressive_search=True, threads=1)
        two = lukisan.encode_jpeg(pixels, 256, 256, quality=quality, progressive_search=True, threads=2)
        auto_zero = lukisan.encode_jpeg(pixels, 256, 256, quality=quality, progressive_search=True, threads=0)
        auto_none = lukisan.encode_jpeg(pixels, 256, 256, quality=quality, progressive_search=True, threads=None)
        assert two == serial
        assert auto_zero == serial
        assert auto_none == serial


def test_search_preserves_markers_and_non_ycbcr() -> None:
    profile = bytes(range(256)) * 2
    searched = lukisan.encode_jpeg(
        rgb_image(32, 32),
        32,
        32,
        quality=85,
        dpi=(300, 300),
        density_unit="inch",
        restart_interval=2,
        icc_profile=profile,
        progressive_search=True,
    )
    assert b"ICC_PROFILE" in searched
    assert has_marker(searched, 0xDD)
    app0 = next(payload for marker, payload in jpeg_segments(searched) if marker == 0xE0)
    assert app0[8:10] == (300).to_bytes(2, "big")

    rgb_mode = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=85, rgb=True, progressive_search=True)
    assert has_marker(rgb_mode, 0xEE)


def test_search_needs_a_progressive_encode() -> None:
    with pytest.raises(ValueError, match=r"progressive_level"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, progressive_level=0, progressive_search=True)


def test_search_rejects_a_scan_script() -> None:
    with pytest.raises(ValueError, match=r"scan_script"):
        lukisan.encode_jpeg(
            rgb_image(),
            16,
            16,
            quality=90,
            progressive_search=True,
            scan_script=level_two_script(),
        )


def test_search_rejects_target_size() -> None:
    with pytest.raises(ValueError, match=r"target_size"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, progressive_search=True, target_size=1024)


def test_search_requires_a_bool() -> None:
    with pytest.raises(TypeError, match=r"progressive_search"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, progressive_search=4)


def test_script_rejects_unknown_component() -> None:
    with pytest.raises(ValueError, match=r"component"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, scan_script=[((3,), 0, 0, 0, 0)])


def test_script_rejects_a_bad_range() -> None:
    with pytest.raises(ValueError, match=r"spectral"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, scan_script=[((0,), 5, 2, 0, 0)])


def test_script_rejects_unsorted_components() -> None:
    with pytest.raises(ValueError, match=r"ascend"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, scan_script=[((1, 0), 0, 0, 0, 0)])


def test_script_rejects_an_empty_list() -> None:
    with pytest.raises(ValueError, match=r"1 and 128"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, scan_script=[])


def test_adobe_marker_follows_the_output_colorspace() -> None:
    ycbcr = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90)
    rgb = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, rgb=True)
    gray = lukisan.encode_jpeg(gray_image(), 16, 16, format="gray", quality=90)
    assert not has_marker(ycbcr, 0xEE)
    assert has_marker(rgb, 0xEE)
    assert not has_marker(gray, 0xEE)
