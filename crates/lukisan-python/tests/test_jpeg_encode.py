"""JPEG encoding: markers and options."""

from __future__ import annotations

import io
from pathlib import Path

import pytest
from helpers import (
    JPEG_FORMAT_CHANNELS,
    count_scans,
    frame_info,
    gray_image,
    has_marker,
    jpeg_payload,
    jpeg_segments,
    quant_tables,
    rgb_image,
    smooth_rgb_image,
)
from PIL import Image

import lukisan


def test_basic_shape() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90)
    assert data.startswith(b"\xff\xd8") and data.endswith(b"\xff\xd9")
    image = Image.open(io.BytesIO(data))
    assert image.size == (16, 16)
    assert image.mode == "RGB"


def test_default_is_progressive() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90)
    marker, width, height, components, sampling = frame_info(data)
    assert marker == 0xC2
    assert (width, height, components) == (16, 16, 3)
    assert count_scans(data) >= 2
    assert sampling[0] == (1, 1)


def test_sequential_at_progressive_level_zero() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, progressive_level=0)
    marker, *_ = frame_info(data)
    assert marker == 0xC0
    assert count_scans(data) == 1


def test_explicit_subsampling_factors() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=75, chroma_subsampling="420")
    _, _, _, _, sampling = frame_info(data)
    assert sampling == [(2, 2), (1, 1), (1, 1)]

    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=75, chroma_subsampling="422")
    _, _, _, _, sampling = frame_info(data)
    assert sampling == [(2, 1), (1, 1), (1, 1)]

    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=75, chroma_subsampling="444")
    _, _, _, _, sampling = frame_info(data)
    assert sampling == [(1, 1), (1, 1), (1, 1)]


def test_explicit_444_wins_over_distance_heuristic() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, distance=2.0, chroma_subsampling="444")
    _, _, _, _, sampling = frame_info(data)
    assert sampling == [(1, 1), (1, 1), (1, 1)]


def test_distance_heuristic_uses_420() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, distance=3.0)
    _, _, _, _, sampling = frame_info(data)
    assert sampling[0] == (2, 2)


def test_quality_100_keeps_full_resolution() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=100)
    _, _, _, components, sampling = frame_info(data)
    assert components == 3
    assert sampling == [(1, 1), (1, 1), (1, 1)]


def test_grayscale() -> None:
    data = lukisan.encode_jpeg(gray_image(), 16, 16, format="gray", quality=90)
    _, _, _, components, sampling = frame_info(data)
    assert components == 1
    assert sampling == [(1, 1)]
    assert Image.open(io.BytesIO(data)).mode == "L"


def test_cmyk_gets_adobe_marker() -> None:
    payload = jpeg_payload("cmyk", 8, 8)
    data = lukisan.encode_jpeg(payload, 8, 8, format="cmyk", quality=90)
    _, _, _, components, _ = frame_info(data)
    assert components == 4
    assert has_marker(data, 0xEE)


def test_jfif_toggle() -> None:
    with_jfif = lukisan.encode_jpeg(rgb_image(8, 8), 8, 8, quality=90)
    without = lukisan.encode_jpeg(rgb_image(8, 8), 8, 8, quality=90, jfif=False)
    assert has_marker(with_jfif, 0xE0)
    assert not has_marker(without, 0xE0)


def test_custom_app_markers_replace_jfif() -> None:
    segment = b"\xff\xe1\x00\x08abcdef"
    data = lukisan.encode_jpeg(rgb_image(8, 8), 8, 8, quality=90, app_markers=segment)
    assert has_marker(data, 0xE1)
    assert not has_marker(data, 0xE0)
    assert b"abcd" in data


def test_restart_interval_writes_dri() -> None:
    data = lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, quality=90, restart_interval=2)
    assert has_marker(data, 0xDD)


def test_dpi_written_to_jfif() -> None:
    data = lukisan.encode_jpeg(rgb_image(8, 8), 8, 8, quality=90, dpi=(300, 300), density_unit="inch")
    app0 = next(payload for marker, payload in jpeg_segments(data) if marker == 0xE0)
    assert app0[0:5] == b"JFIF\x00"
    assert app0[7] == 1
    assert app0[8:10] == (300).to_bytes(2, "big")


def test_optimize_coding_false_requires_sequential() -> None:
    data = lukisan.encode_jpeg(
        rgb_image(8, 8),
        8,
        8,
        quality=90,
        progressive_level=0,
        optimize_coding=False,
    )
    assert data.startswith(b"\xff\xd8")


@pytest.mark.parametrize("format_name", sorted(JPEG_FORMAT_CHANNELS))
def test_pixel_formats(format_name: str) -> None:
    payload = jpeg_payload(format_name, 8, 8)
    data = lukisan.encode_jpeg(payload, 8, 8, format=format_name, quality=85)
    assert data.startswith(b"\xff\xd8")


def test_smoothing_changes_output() -> None:
    plain = lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, quality=80)
    smoothed = lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, quality=80, smoothing_factor=40)
    assert plain != smoothed


def test_std_quant_and_wasserstein() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=80, std_quant=True, wasserstein_quant=True)
    assert data.startswith(b"\xff\xd8")


RAMP = list(range(1, 65))


def test_quant_table_pair_is_used_in_natural_order() -> None:
    # quality 50 scales jpegli's tables by exactly 100%, so the bases come out unchanged.
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=50, quant_table=(RAMP, RAMP[::-1]))
    tables = quant_tables(data)
    assert tables[0] == RAMP
    assert tables[1] == RAMP[::-1]
    assert Image.open(io.BytesIO(data)).convert("RGB").size == (16, 16)


def test_quant_table_preset_names() -> None:
    flat = quant_tables(lukisan.encode_jpeg(rgb_image(), 16, 16, quality=50, quant_table="flat"))
    assert flat[0] == [16] * 64
    magick = quant_tables(lukisan.encode_jpeg(rgb_image(), 16, 16, quality=50, quant_table="ImageMagick"))
    assert magick[0][:8] == [16, 16, 16, 18, 25, 37, 56, 85]
    annex = quant_tables(lukisan.encode_jpeg(rgb_image(), 16, 16, quality=50, quant_table="annex_k"))
    assert annex[0][:4] == [16, 11, 10, 16]
    assert annex[1][:4] == [17, 18, 24, 47]


def test_quant_table_scales_with_quality() -> None:
    coarse = quant_tables(lukisan.encode_jpeg(rgb_image(), 16, 16, quality=30, quant_table="imagemagick"))
    fine = quant_tables(lukisan.encode_jpeg(rgb_image(), 16, 16, quality=90, quant_table="imagemagick"))
    assert all(a >= b for a, b in zip(coarse[0], fine[0], strict=True))
    assert coarse[0] != fine[0]


def test_quant_table_applies_with_target_size() -> None:
    data = lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, target_size=800, quant_table="imagemagick")
    assert quant_tables(data)[0] != quant_tables(lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, target_size=800))[0]


def test_quant_table_validation() -> None:
    with pytest.raises(ValueError, match="quant_table"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quant_table="nope")
    with pytest.raises(ValueError, match="64 entries"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quant_table=([1] * 63, [1] * 64))
    with pytest.raises(TypeError, match="quant_table"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quant_table=12)
    with pytest.raises(ValueError, match="greater than zero"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, quant_table=([0] * 64, [1] * 64))
    with pytest.raises(ValueError, match="psnr_target"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, psnr_target=40.0, quant_table="flat")
    with pytest.raises(ValueError, match="std_quant"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, std_quant=True, quant_table="flat")
    with pytest.raises(ValueError, match="wasserstein_quant"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, wasserstein_quant=True, quant_table="flat")


def test_estimate_jpeg_quality_matches_preset_at_100() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=100, quant_table="imagemagick")
    estimate = lukisan.estimate_jpeg_quality(data)
    assert (estimate.quality, estimate.table, estimate.distance) == (100, "imagemagick", None)


@pytest.mark.parametrize("quality", [1, 20, 50, 85, 99])
@pytest.mark.parametrize("subsampling", ["444", "420"])
def test_estimate_jpeg_quality_round_trips(quality: int, subsampling: str) -> None:
    data = lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, quality=quality, chroma_subsampling=subsampling)
    estimate = lukisan.estimate_jpeg_quality(data)
    assert (estimate.quality, estimate.table) == (quality, "jpegli")
    assert estimate.distance == pytest.approx(lukisan.quality_to_distance(quality), abs=0.05)


def test_estimate_jpeg_quality_ignores_pixels_and_pillow_tables() -> None:
    buffer = io.BytesIO()
    Image.frombytes("RGB", (16, 16), rgb_image()).save(buffer, "JPEG", quality=75)
    estimate = lukisan.estimate_jpeg_quality(buffer.getvalue())
    assert (estimate.quality, estimate.table, estimate.distance) == (75, "annex_k", None)


def test_estimate_jpeg_quality_unknown_and_invalid() -> None:
    scrambled = [(index * 37) % 90 + 20 for index in range(64)]
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=80, quant_table=(scrambled, scrambled))
    estimate = lukisan.estimate_jpeg_quality(data)
    assert (estimate.table, estimate.distance) == ("unknown", None)
    assert estimate.quality is not None
    with pytest.raises(ValueError, match="not a JPEG"):
        lukisan.estimate_jpeg_quality(b"hello")


def test_estimate_jpeg_quality_reads_a_path(tmp_path: Path) -> None:
    # Several APP2 segments force the file reader past a single header chunk.
    profile = bytes(range(256)) * 1024
    data = lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, quality=85, icc_profile=profile)
    path = tmp_path / "image.jpg"
    path.write_bytes(data)
    assert lukisan.estimate_jpeg_quality(path) == lukisan.estimate_jpeg_quality(data)
    assert lukisan.estimate_jpeg_quality(str(path)) == lukisan.estimate_jpeg_quality(data)
    with pytest.raises(FileNotFoundError):
        lukisan.estimate_jpeg_quality(tmp_path / "missing.jpg")


def test_icc_profile_embedded() -> None:
    profile = bytes(range(256)) * 2
    data = lukisan.encode_jpeg(rgb_image(8, 8), 8, 8, quality=90, icc_profile=profile)
    assert b"ICC_PROFILE" in data


def _frame_components(data: bytes) -> list[tuple[int, int, int]]:
    """(id, h, v) of every frame component."""
    for marker, payload in jpeg_segments(data):
        if marker in (0xC0, 0xC1, 0xC2):
            return [(payload[6 + 3 * i], payload[7 + 3 * i] >> 4, payload[7 + 3 * i] & 15) for i in range(payload[5])]
    raise AssertionError("no SOF marker")


def _component_ids(data: bytes) -> list[int]:
    for marker, payload in jpeg_segments(data):
        if marker in (0xC0, 0xC1, 0xC2):
            return [payload[6 + 3 * index] for index in range(payload[5])]
    raise AssertionError("no SOF marker")


def test_quality_100_defaults_to_ycbcr() -> None:
    pixels = smooth_rgb_image(32, 32)
    assert _component_ids(lukisan.encode_jpeg(pixels, 32, 32, quality=99)) == [1, 2, 3]
    data = lukisan.encode_jpeg(pixels, 32, 32, quality=100)
    assert _component_ids(data) == [1, 2, 3]
    assert _component_ids(lukisan.optimize_jpeg(data)) == [1, 2, 3]
    assert _component_ids(lukisan.encode_jpeg(pixels, 32, 32, distance=0)) == [1, 2, 3]
    assert _component_ids(lukisan.encode_jpeg(pixels, 32, 32, lukisan.JpegOptions(quality=100))) == [1, 2, 3]
    assert _component_ids(lukisan.encode_jpeg(pixels, 32, 32, quality=100, yuv=False)) == [0x52, 0x47, 0x42]
    assert _component_ids(lukisan.encode_jpeg(pixels, 32, 32, quality=100, rgb=True)) == [0x52, 0x47, 0x42]


def test_yuv_keeps_ycbcr_at_quality_100() -> None:
    pixels = smooth_rgb_image(32, 32)
    data = lukisan.encode_jpeg(pixels, 32, 32, quality=100, yuv=True)
    assert _component_ids(data) == [1, 2, 3]
    assert lukisan.encode_jpeg(pixels, 32, 32, quality=100, yuv=True) == data


def test_yuv_does_not_change_other_qualities() -> None:
    pixels = smooth_rgb_image(32, 32)
    assert lukisan.encode_jpeg(pixels, 32, 32, quality=90, yuv=True) == lukisan.encode_jpeg(pixels, 32, 32, quality=90)


def test_yuv_conflicts_with_rgb() -> None:
    with pytest.raises(ValueError, match="rgb and yuv"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, rgb=True, yuv=True)


def test_420_uses_rescaled_quant_tables() -> None:
    def luma_dqt(subsampling: str) -> bytes:
        data = lukisan.encode_jpeg(smooth_rgb_image(64, 64), 64, 64, quality=90, chroma_subsampling=subsampling)
        return next(p for m, p in jpeg_segments(data) if m == 0xDB)

    assert luma_dqt("420") != luma_dqt("444")


XYB_FIXTURE = Path(__file__).parents[2] / "jpegli-bridge" / "tests" / "data" / "xyb_q75.jpg"


def _xyb_source() -> bytes:
    """The 24x24 image the cjpegli fixture was made from."""
    return bytes(
        channel
        for y in range(24)
        for x in range(24)
        for channel in ((x * 10 + y * 3) % 256, (y * 10 + x * 2) % 256, (x * y) % 256)
    )


@pytest.mark.skipif(not XYB_FIXTURE.exists(), reason="bridge fixtures are not next to the tests")
def test_xyb_matches_cjpegli_byte_for_byte() -> None:
    assert lukisan.encode_jpeg(_xyb_source(), 24, 24, quality=75, xyb=True) == XYB_FIXTURE.read_bytes()


def test_xyb_file_structure() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=80, xyb=True)
    assert not has_marker(data, 0xE0)
    assert b"ICC_PROFILE" in data
    assert [component[0] for component in _frame_components(data)] == [ord("R"), ord("G"), ord("B")]
    estimate = lukisan.estimate_jpeg_quality(data)
    assert (estimate.quality, estimate.table) == (80, "jpegli")
    assert estimate.xyb


def test_estimate_flags_xyb_only_for_xyb_files() -> None:
    plain = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=80)
    assert not lukisan.estimate_jpeg_quality(plain).xyb
    # Other tables stop the inversion; the embedded profile still gives it away.
    odd = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=80, xyb=True, wasserstein_quant=True)
    estimate = lukisan.estimate_jpeg_quality(odd)
    assert (estimate.table, estimate.xyb) == ("unknown", True)


def test_xyb_subsamples_the_blue_plane() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=60, xyb=True, chroma_subsampling="420")
    assert [component[1:] for component in _frame_components(data)] == [(2, 2), (2, 2), (1, 1)]


@pytest.mark.parametrize(
    "conflict",
    [{"rgb": True}, {"std_quant": True}, {"sharp_yuv": True}, {"quant_table": "flat"}, {"icc_profile": b"x" * 128}],
)
def test_xyb_rejects_incompatible_options(conflict: dict) -> None:
    with pytest.raises(ValueError, match="xyb"):
        lukisan.encode_jpeg(rgb_image(), 16, 16, xyb=True, **conflict)


def test_xyb_needs_rgb_input() -> None:
    with pytest.raises(ValueError, match="xyb"):
        lukisan.encode_jpeg(gray_image(), 16, 16, format="gray", xyb=True)


def test_optimizer_refuses_to_convert_xyb() -> None:
    data = lukisan.encode_jpeg(rgb_image(), 16, 16, quality=80, xyb=True)
    with pytest.raises(lukisan.JpegliError, match="XYB"):
        lukisan.optimize_jpeg(data, convert_rgb=True)
