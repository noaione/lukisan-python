"""JPEG encoding through the jhm17 encoder."""

from __future__ import annotations

import io
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import cast

import pytest
from helpers import (
    count_scans,
    frame_info,
    gray_image,
    jpeg_segments,
    rgb_image,
    rgba_image,
    smooth_rgb_image,
)
from PIL import Image, ImageCms

import lukisan
from lukisan import Jhm17Options

DJPEG = shutil.which("djpeg")
requires_djpeg = pytest.mark.skipif(DJPEG is None, reason="djpeg is not installed")

# fmt: off
FORMAT_CASES = [
    ("gray", gray_image(), "L"),
    ("rgb", rgb_image(), "RGB"),
    ("rgba", rgba_image(), "RGB"),
    ("bgr", rgb_image(), "RGB"),
    ("bgra", rgba_image(), "RGB"),
    ("ycbcr", rgb_image(), "RGB"),
    ("cmyk", bytes([16, 48, 96, 160] * 256), "CMYK"),
    ("cmyk_as_ycck", bytes([16, 48, 96, 160] * 256), "CMYK"),
    ("ycck", bytes([16, 48, 96, 160] * 256), "CMYK"),
]
# fmt: on


def decode_djpeg(data: bytes) -> Image.Image:
    assert DJPEG is not None
    with tempfile.TemporaryDirectory() as directory:
        source = Path(directory) / "input.jpg"
        target = Path(directory) / "output.ppm"
        source.write_bytes(data)
        subprocess.run([DJPEG, "-outfile", str(target), str(source)], check=True, capture_output=True)
        return Image.open(target).convert("RGB")


def test_default_is_progressive_optimized() -> None:
    data = lukisan.encode_jhm17(rgb_image(), 16, 16)
    marker, width, height, components, sampling = frame_info(data)
    assert marker == 0xC2
    assert (width, height, components) == (16, 16, 3)
    assert sampling[0] == (2, 2)
    assert count_scans(data) >= 2


def test_default_options_match_the_encoder_defaults() -> None:
    options = Jhm17Options()
    assert options.quality == 90
    assert options.progressive == "optimized"
    assert options.chroma_subsampling == "auto"
    assert options.arithmetic_coding is False
    assert options.polish is None
    data = lukisan.jhm17.encode(rgb_image(), 16, 16)
    assert data == lukisan.encode_jhm17(rgb_image(), 16, 16)


def test_sequential_produces_baseline() -> None:
    data = lukisan.encode_jhm17(rgb_image(), 16, 16, progressive="off")
    assert frame_info(data)[0] == 0xC0
    assert count_scans(data) == 1


def test_standard_and_optimized_layouts() -> None:
    for mode in ("standard", "optimized"):
        data = lukisan.encode_jhm17(rgb_image(32, 32), 32, 32, progressive=mode)
        assert frame_info(data)[0] == 0xC2
        assert count_scans(data) >= 2


def test_spectral_layout_uses_the_scan_count() -> None:
    data = lukisan.encode_jhm17(rgb_image(32, 32), 32, 32, progressive="spectral", progressive_scans=8)
    assert frame_info(data)[0] == 0xC2
    assert count_scans(data) >= 2


def decoded_rgb(data: bytes) -> bytes:
    return Image.open(io.BytesIO(data)).convert("RGB").tobytes()


def test_quality_changes_size_and_score() -> None:
    pixels = smooth_rgb_image(64, 64)
    low = lukisan.encode_jhm17(pixels, 64, 64, quality=50)
    high = lukisan.encode_jhm17(pixels, 64, 64, quality=95)
    assert len(low) < len(high)
    low_score = lukisan.ssimulacra2(pixels, decoded_rgb(low), 64, 64)
    high_score = lukisan.ssimulacra2(pixels, decoded_rgb(high), 64, 64)
    assert high_score > low_score


def test_subsampling_factors() -> None:
    expected = {
        "444": (1, 1),
        "440": (1, 2),
        "422": (2, 1),
        "420": (2, 2),
        "411": (4, 1),
        "410": (4, 2),
    }
    for name, factor in expected.items():
        data = lukisan.encode_jhm17(rgb_image(16, 16), 16, 16, chroma_subsampling=name, progressive="off")
        sampling = frame_info(data)[4]
        assert sampling[0] == factor
        assert sampling[1] == (1, 1)


def test_auto_subsampling_follows_quality() -> None:
    low = frame_info(lukisan.encode_jhm17(rgb_image(), 16, 16, quality=50, progressive="off"))[4]
    mid = frame_info(lukisan.encode_jhm17(rgb_image(), 16, 16, quality=95, progressive="off"))[4]
    high = frame_info(lukisan.encode_jhm17(rgb_image(), 16, 16, quality=99, progressive="off"))[4]
    assert low[0] == (2, 2)
    assert mid[0] == (2, 2)
    assert high[0] == (1, 1)


@pytest.mark.parametrize(("name", "pixels", "mode"), FORMAT_CASES)
def test_formats_decode(name: str, pixels: bytes, mode: str) -> None:
    data = lukisan.encode_jhm17(pixels, 16, 16, format=name, progressive="off")
    image = Image.open(io.BytesIO(data))
    image.load()
    assert image.size == (16, 16)
    assert image.mode == mode


def test_rgba_alpha_channel_is_ignored() -> None:
    pixels = rgb_image()
    rgba = bytearray()
    rgba = bytearray()
    for index in range(0, len(pixels), 3):
        rgba.extend(pixels[index : index + 3])
        rgba.append(255)
    assert lukisan.encode_jhm17(bytes(rgba), 16, 16, format="rgba") == lukisan.encode_jhm17(pixels, 16, 16)


def test_arithmetic_marks_the_stream() -> None:
    sequential = lukisan.encode_jhm17(rgb_image(), 16, 16, arithmetic_coding=True, progressive="off")
    progressive = lukisan.encode_jhm17(rgb_image(), 16, 16, arithmetic_coding=True)
    assert frame_info(sequential)[0] == 0xC9
    assert frame_info(progressive)[0] == 0xCA


@requires_djpeg
def test_arithmetic_decodes_with_djpeg() -> None:
    pixels = smooth_rgb_image(64, 64)
    data = lukisan.encode_jhm17(pixels, 64, 64, arithmetic_coding=True, progressive="off")
    image = decode_djpeg(data)
    assert image.size == (64, 64)
    assert lukisan.ssimulacra2(pixels, image.tobytes(), 64, 64) > 30.0


def test_quantization_table_changes_output() -> None:
    default = lukisan.encode_jhm17(rgb_image(), 16, 16)
    annex = lukisan.encode_jhm17(rgb_image(), 16, 16, quantization_table="default")
    visual = lukisan.encode_jhm17(rgb_image(), 16, 16, quantization_table="visual_detection_model")
    assert annex != default
    assert visual != default


def test_default_table_follows_quality() -> None:
    low = lukisan.encode_jhm17(rgb_image(), 16, 16, quality=90)
    low_explicit = lukisan.encode_jhm17(rgb_image(), 16, 16, quality=90, quantization_table="improved_detection_model")
    high = lukisan.encode_jhm17(rgb_image(), 16, 16, quality=98)
    high_explicit = lukisan.encode_jhm17(rgb_image(), 16, 16, quality=98, quantization_table="psnr_hvs")
    assert low == low_explicit
    assert high == high_explicit


def test_rdo_can_be_disabled() -> None:
    with_rdo = lukisan.encode_jhm17(smooth_rgb_image(32, 32), 32, 32)
    without = lukisan.encode_jhm17(smooth_rgb_image(32, 32), 32, 32, rdo=False)
    assert with_rdo != without


def test_huffman_flag_is_accepted() -> None:
    data = lukisan.encode_jhm17(rgb_image(), 16, 16, optimize_huffman=False, progressive="off")
    assert Image.open(io.BytesIO(data)).size == (16, 16)


def test_restart_interval_writes_dri() -> None:
    data = lukisan.encode_jhm17(rgb_image(32, 32), 32, 32, restart_interval=2, progressive="off")
    intervals = [payload for marker, payload in jpeg_segments(data) if marker == 0xDD]
    assert intervals
    assert int.from_bytes(intervals[0][:2], "big") == 2


def test_density_roundtrip() -> None:
    data = lukisan.encode_jhm17(rgb_image(), 16, 16, dpi=(300, 300))
    image = Image.open(io.BytesIO(data))
    assert tuple(round(value) for value in image.info["dpi"]) == (300, 300)


def test_icc_profile_roundtrip() -> None:
    profile = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
    data = lukisan.encode_jhm17(rgb_image(), 16, 16, icc_profile=profile)
    image = Image.open(io.BytesIO(data))
    assert image.info["icc_profile"] == profile


def test_exif_roundtrip() -> None:
    exif = Image.Exif()
    exif[0x0131] = "lukisan"
    data = lukisan.encode_jhm17(rgb_image(), 16, 16, exif=exif.tobytes())
    image = Image.open(io.BytesIO(data))
    assert image.getexif().get(0x0131) == "lukisan"


def test_app_segment_is_written() -> None:
    data = lukisan.encode_jhm17(rgb_image(), 16, 16, app_segments=[(3, b"comment")])
    assert (0xE3, b"comment") in jpeg_segments(data)


def test_polish_smoke() -> None:
    pixels = smooth_rgb_image(16, 16)
    plain = lukisan.encode_jhm17(pixels, 16, 16)
    polished = lukisan.encode_jhm17(pixels, 16, 16, polish="trellis_greedy")
    assert len(polished) <= len(plain)
    assert Image.open(io.BytesIO(polished)).size == (16, 16)


def test_options_object_and_keywords() -> None:
    options = Jhm17Options(quality=95, progressive="off")
    data = lukisan.encode_jhm17(rgb_image(), 16, 16, options)
    assert frame_info(data)[0] == 0xC0
    with pytest.raises(TypeError, match="not both"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, options, quality=90)
    with pytest.raises(TypeError, match="Jhm17Options"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, cast("Jhm17Options", {"quality": 90}))


def test_quality_bounds() -> None:
    for quality in (0, 101):
        with pytest.raises(ValueError, match=r"1\.\.=100"):
            lukisan.encode_jhm17(rgb_image(), 16, 16, quality=quality)
    with pytest.raises(TypeError, match="quality"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, quality="90")


def test_unknown_option() -> None:
    with pytest.raises(TypeError):
        lukisan.encode_jhm17(rgb_image(), 16, 16, nope=1)
    with pytest.raises(TypeError, match="unknown jhm17 option 'nope'"):
        lukisan._lukisan.encode_jhm17(rgb_image(), 16, 16, {"nope": 1})


def test_non_byte_format_is_rejected() -> None:
    with pytest.raises(ValueError, match="expected one of"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, format="rgb16")


def test_dimension_limits() -> None:
    with pytest.raises(ValueError, match="non-zero"):
        lukisan.encode_jhm17(b"", 0, 0)
    with pytest.raises(ValueError, match="65535"):
        lukisan.encode_jhm17(b"", 70000, 1)


def test_buffer_length_mismatch() -> None:
    with pytest.raises(ValueError, match="samples, expected"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, format="rgba")


def test_non_contiguous_rejected() -> None:
    import numpy as np

    pixels = np.zeros((32, 32, 3), dtype=np.uint8)
    with pytest.raises(ValueError, match="C-contiguous"):
        lukisan.encode_jhm17(pixels[::2], 16, 32)


def test_writable_buffer_accepted() -> None:
    pixels = bytearray(rgb_image())
    assert lukisan.encode_jhm17(pixels, 16, 16) == lukisan.encode_jhm17(bytes(pixels), 16, 16)


def test_progressive_scans_requires_spectral() -> None:
    with pytest.raises(ValueError, match="only valid with progressive"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, progressive="off", progressive_scans=8)
    with pytest.raises(ValueError, match="progressive_scans"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, progressive="spectral")
    with pytest.raises(ValueError, match=r"2\.\.=64"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, progressive="spectral", progressive_scans=1)


def test_metadata_limits() -> None:
    with pytest.raises(ValueError, match="APP segment numbers"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, app_segments=[(16, b"x")])
    with pytest.raises(ValueError, match="APP segment"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, app_segments=[(1, b"x" * 65_535)])
    with pytest.raises(ValueError, match="Exif"):
        lukisan.encode_jhm17(rgb_image(), 16, 16, exif=b"x" * 65_529)


def test_deterministic_and_threaded() -> None:
    from concurrent.futures import ThreadPoolExecutor

    pixels = smooth_rgb_image(32, 32)
    first = lukisan.encode_jhm17(pixels, 32, 32)
    assert first == lukisan.encode_jhm17(pixels, 32, 32)

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(lambda _: lukisan.encode_jhm17(pixels, 32, 32), range(8)))
    assert all(result == first for result in results)
