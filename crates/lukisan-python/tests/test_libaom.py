"""AVIF encoding through libaom."""

from __future__ import annotations

import io
from array import array
from typing import Any, cast

import pytest
from helpers import gray_image, psnr, rgb_image, rgba_image, smooth_rgb_image
from PIL import Image, ImageCms, features

import lukisan
from lukisan import LibaomOptions

requires_avif = pytest.mark.skipif(not features.check("avif"), reason="Pillow has no AVIF decoder")


def decode(data: bytes) -> Image.Image:
    image = Image.open(io.BytesIO(data))
    image.load()
    return image


def close(image: Image.Image, expected: tuple[int, int, int], tolerance: int = 4) -> bool:
    pixel = cast("tuple[int, ...]", image.convert("RGB").getpixel((5, 5)))
    return all(abs(a - b) <= tolerance for a, b in zip(pixel, expected, strict=True))


def test_container_brand() -> None:
    out = lukisan.encode_libaom(rgb_image(), 16, 16)
    assert out[4:12] == b"ftypavif"


def test_version_is_reported() -> None:
    assert lukisan.__build_info__["libaom"].count(".") == 2


def test_deterministic() -> None:
    a = lukisan.encode_libaom(rgb_image(), 16, 16, quality=50, threads=1)
    b = lukisan.encode_libaom(rgb_image(), 16, 16, quality=50, threads=1)
    assert a == b


@requires_avif
@pytest.mark.parametrize(
    ("format_name", "data", "mode"),
    [
        ("gray", gray_image(), "L"),
        ("graya", bytes([90, 200] * 256), "LA"),
        ("rgb", rgb_image(), "RGB"),
        ("rgba", rgba_image(), "RGBA"),
    ],
)
def test_formats_roundtrip(format_name: str, data: bytes, mode: str) -> None:
    out = lukisan.encode_libaom(data, 16, 16, format=format_name, quality=90)
    image = decode(out)
    assert image.size == (16, 16)
    assert image.mode in (mode, "RGB" if mode == "L" else "RGBA")


@requires_avif
@pytest.mark.parametrize("chroma", ["420", "422", "444"])
@pytest.mark.parametrize("color", ["srgb_ycbcr", "bt709"])
def test_channel_order_and_matrix(chroma: str, color: str) -> None:
    # Regression guard for swapped planes and a wrong conversion matrix: the
    # decoder reads the matrix from the file, so a mismatch shows as a shift.
    out = lukisan.encode_libaom(bytes([200, 100, 50] * 256), 16, 16, quality=95, chroma=chroma, color=color)
    assert close(decode(out), (200, 100, 50))


@requires_avif
def test_identity_matrix() -> None:
    out = lukisan.encode_libaom(bytes([200, 100, 50] * 256), 16, 16, quality=95, chroma="444", color="srgb")
    assert close(decode(out), (200, 100, 50))


@requires_avif
def test_quality_is_close() -> None:
    data = smooth_rgb_image()
    out = lukisan.encode_libaom(data, 32, 32, quality=95, chroma="444")
    assert psnr(data, decode(out).convert("RGB").tobytes()) > 30


@requires_avif
def test_odd_dimensions() -> None:
    out = lukisan.encode_libaom(bytes([10, 200, 30] * (31 * 17)), 31, 17, quality=95)
    image = decode(out)
    assert image.size == (31, 17)
    assert close(image, (10, 200, 30))


@requires_avif
def test_alpha_is_kept() -> None:
    data = bytes(v for _ in range(256) for v in (200, 40, 40, 100))
    out = lukisan.encode_libaom(data, 16, 16, format="rgba", quality=95, alpha_quality=100)
    alpha = decode(out).convert("RGBA").getchannel("A")
    assert set(alpha.tobytes()) == {100}


@requires_avif
@pytest.mark.parametrize("depth", [10, 12])
def test_wide_depth(depth: int) -> None:
    samples = array("H", [(i * 7) % (1 << depth) for i in range(16 * 16 * 3)])
    out = lukisan.encode_libaom(samples, 16, 16, bit_depth=depth)
    assert decode(out).size == (16, 16)


@requires_avif
def test_metadata_roundtrip() -> None:
    icc = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
    exif = Image.Exif()
    exif[271] = "lukisan"
    out = lukisan.encode_libaom(rgb_image(), 16, 16, icc_profile=icc, exif=exif.tobytes(), orientation="rotate_90")
    image = decode(out)
    assert image.info.get("icc_profile") == icc
    assert image.getexif().get(271) == "lukisan"
    assert image.getexif().get(274) == 6


@requires_avif
@pytest.mark.parametrize(
    ("name", "exif_value"),
    [
        ("flip_h", 2),
        ("rotate_180", 3),
        ("flip_v", 4),
        ("transpose", 5),
        ("rotate_90", 6),
        ("transverse", 7),
        ("rotate_270", 8),
    ],
)
def test_orientation_maps_to_exif(name: str, exif_value: int) -> None:
    out = lukisan.encode_libaom(rgb_image(), 16, 16, orientation=name)
    assert decode(out).getexif().get(274) == exif_value


@requires_avif
def test_tuning_options_are_accepted() -> None:
    out = lukisan.encode_libaom(
        smooth_rgb_image(),
        32,
        32,
        tune="iq",
        speed=8,
        row_mt=True,
        sharpness=2,
        deltaq_mode=1,
        enable_qm=True,
        qm_min=4,
        qm_max=10,
        threads=2,
    )
    assert decode(out).size == (32, 32)


def test_options_dataclass_and_overrides() -> None:
    options = LibaomOptions(quality=40, threads=1)
    assert lukisan.encode_libaom(rgb_image(), 16, 16, options) == lukisan.encode_libaom(
        rgb_image(), 16, 16, quality=40, threads=1
    )
    with pytest.raises(TypeError):
        lukisan.encode_libaom(rgb_image(), 16, 16, options, quality=10)


def test_unknown_option() -> None:
    with pytest.raises(TypeError, match="unknown libaom option"):
        lukisan._lukisan.encode_libaom(rgb_image(), 16, 16, {"nope": 1})


@pytest.mark.parametrize(
    "overrides",
    [
        {"quality": 0},
        {"quality": 101},
        {"alpha_quality": 0},
        {"bit_depth": 9},
        {"speed": 10},
        {"sharpness": 8},
        {"tune": "vmaf"},
        {"color": "srgb"},
        {"color": "srgb", "chroma": "444", "format": "gray"},
    ],
)
def test_invalid_values(overrides: dict[str, Any]) -> None:
    with pytest.raises(ValueError):
        lukisan.encode_libaom(rgb_image(), 16, 16, **overrides)


def test_buffer_mismatches() -> None:
    with pytest.raises(ValueError):
        lukisan.encode_libaom(rgb_image(), 15, 16)
    with pytest.raises(ValueError):
        lukisan.encode_libaom(rgb_image(), 0, 16)
    # 10-bit input needs 16-bit samples, not bytes.
    with pytest.raises(TypeError):
        lukisan.encode_libaom(rgb_image(), 16, 16, bit_depth=10)


def test_out_of_range_samples_are_rejected() -> None:
    samples = array("H", [1024] * (16 * 16 * 3))
    with pytest.raises(ValueError, match=r"0\.\.=1023"):
        lukisan.encode_libaom(samples, 16, 16, bit_depth=10)


def test_error_hierarchy() -> None:
    assert issubclass(lukisan.LibaomError, lukisan.EncodeError)


def test_tune_defaults_to_iq() -> None:
    data = smooth_rgb_image()
    default = lukisan.encode_libaom(data, 32, 32, threads=1)
    assert default == lukisan.encode_libaom(data, 32, 32, threads=1, tune="iq")
    assert default != lukisan.encode_libaom(data, 32, 32, threads=1, tune="psnr")


def test_tiling_options() -> None:
    data = smooth_rgb_image(64, 64)
    one = lukisan.encode_libaom(data, 64, 64, threads=2)
    assert one == lukisan.encode_libaom(data, 64, 64, threads=2, tiling="none")
    for mode in ("libavif", "libaom"):
        assert lukisan.encode_libaom(data, 64, 64, threads=2, tiling=mode)[4:12] == b"ftypavif"


def test_libavif_tiling_splits_a_large_frame() -> None:
    # 1500x1500 is 4 by 2 tiles in libavif's rule, so the stream differs from one tile.
    data = bytes(v for i in range(1500 * 1500) for v in ((i * 7) % 251, (i * 3) % 241, 90))
    single = lukisan.encode_libaom(data, 1500, 1500, speed=9, threads=1)
    tiled = lukisan.encode_libaom(data, 1500, 1500, speed=9, threads=1, tiling="libavif")
    assert single != tiled


def test_tiling_conflicts_with_explicit_tiles() -> None:
    with pytest.raises(ValueError, match="tiling"):
        lukisan.encode_libaom(rgb_image(), 16, 16, tiling="libavif", tile_columns_log2=1)
    with pytest.raises(ValueError, match="tiling"):
        lukisan.encode_libaom(rgb_image(), 16, 16, tiling="turbo")
