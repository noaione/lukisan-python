"""Quality estimation for AVIF and WebP files."""

from __future__ import annotations

import random
from pathlib import Path

import pytest
from helpers import rgb_image, rgba_image

import lukisan

QUALITIES = list(range(0, 101, 5))


def noisy_rgb(width: int = 48, height: int = 32) -> bytes:
    rng = random.Random(7)  # ruff: ignore[suspicious-non-cryptographic-random-usage]
    return bytes(
        (x * 5 + y * 3 + rng.randrange(40)) % 256 for y in range(height) for x in range(width) for _ in range(3)
    )


@pytest.mark.parametrize("tune", ["iq", "ssim"])
@pytest.mark.parametrize("quality", [1, *QUALITIES[1:]])
def test_avif_quality_round_trips_for_libaom(quality: int, tune: str) -> None:
    data = lukisan.encode_libaom(noisy_rgb(), 48, 32, quality=quality, tune=tune, speed=9)
    estimate = lukisan.estimate_avif_quality(data, tune)
    low, high = estimate.quality_range
    assert low <= quality <= high
    assert low <= estimate.quality <= high
    assert estimate.base_q_idx % 4 == 0 or estimate.base_q_idx in (249, 255)


def test_avif_defaults_to_the_iq_curve_and_reads_alpha_files() -> None:
    data = lukisan.encode_libaom(rgba_image(), 16, 16, format="rgba", quality=60)
    estimate = lukisan.estimate_avif_quality(data)
    assert estimate.quantizer == 30
    assert estimate.base_q_idx == 120
    assert estimate.quality_range[0] <= 60 <= estimate.quality_range[1]
    assert lukisan.estimate_avif_quality(data, "psnr").quality != estimate.quality


@pytest.mark.parametrize("quality", range(1, 101))
def test_avif_quality_round_trips_for_maroontree(quality: int) -> None:
    # also guards the copied quality curve against a maroontree update
    data = lukisan.encode_maroontree(noisy_rgb(), 48, 32, quality=quality)
    estimate = lukisan.estimate_avif_quality(data, encoder="maroontree")
    assert estimate.quality == quality
    assert estimate.quality_range == (quality, quality)
    assert 0 <= estimate.quantizer <= 63


def test_avif_reads_maroontree_files_as_libaom_by_default() -> None:
    data = lukisan.encode_maroontree(rgb_image(), 16, 16, quality=50)
    estimate = lukisan.estimate_avif_quality(data)
    assert estimate.base_q_idx == 91
    assert 0 <= estimate.quantizer <= 63


def test_avif_rejects_other_data() -> None:
    with pytest.raises(ValueError):
        lukisan.estimate_avif_quality(b"hello")
    data = lukisan.encode_libaom(rgb_image(), 16, 16)
    with pytest.raises(ValueError):
        lukisan.estimate_avif_quality(data[:60])
    with pytest.raises(ValueError):
        lukisan.estimate_avif_quality(data, "nope")
    with pytest.raises(ValueError):
        lukisan.estimate_avif_quality(data, encoder="svt")  # pyrefly: ignore[bad-argument-type] -- intentional


@pytest.mark.parametrize("sns_strength", [0, 50, 100])
@pytest.mark.parametrize("quality", QUALITIES)
def test_webp_quality_round_trips(quality: int, sns_strength: int) -> None:
    data = lukisan.encode_webp(noisy_rgb(192, 128), 192, 128, quality=quality, sns_strength=sns_strength)
    estimate = lukisan.estimate_webp_quality(data)
    assert estimate.quality is not None
    assert abs(estimate.quality - quality) <= 3
    assert not estimate.lossless
    assert len(estimate.segments) in (1, 4)


def test_webp_without_segments_gives_the_exact_quantizer() -> None:
    data = lukisan.encode_webp(rgb_image(), 16, 16, quality=75, segments=1)
    estimate = lukisan.estimate_webp_quality(data)
    assert estimate.segments == (estimate.quantizer,)
    assert estimate.quality is not None
    assert abs(estimate.quality - 75) <= 1


def test_webp_lossless_and_alpha_and_invalid() -> None:
    lossless = lukisan.estimate_webp_quality(lukisan.encode_webp(rgb_image(), 16, 16, lossless=True))
    assert lossless.lossless
    assert lossless.quality is None

    alpha = lukisan.encode_webp(rgba_image(), 16, 16, format="rgba", quality=40)
    assert lukisan.estimate_webp_quality(alpha).quality is not None

    with pytest.raises(ValueError):
        lukisan.estimate_webp_quality(b"hello")
    with pytest.raises(ValueError):
        lukisan.estimate_webp_quality(alpha[:30])


def test_estimates_read_a_path(tmp_path: Path) -> None:
    avif = lukisan.encode_libaom(rgba_image(), 16, 16, format="rgba", quality=60)
    avif_path = tmp_path / "image.avif"
    avif_path.write_bytes(avif)
    assert lukisan.estimate_avif_quality(avif_path) == lukisan.estimate_avif_quality(avif)
    assert lukisan.estimate_avif_quality(str(avif_path)) == lukisan.estimate_avif_quality(avif)

    webp = lukisan.encode_webp(rgb_image(), 16, 16, quality=75, exif=b"Exif\0\0test", xmp=b"<xmp/>")
    webp_path = tmp_path / "image.webp"
    webp_path.write_bytes(webp)
    assert lukisan.estimate_webp_quality(webp_path) == lukisan.estimate_webp_quality(webp)
    assert lukisan.estimate_webp_quality(str(webp_path)) == lukisan.estimate_webp_quality(webp)


def test_estimate_paths_raise_file_not_found(tmp_path: Path) -> None:
    missing = tmp_path / "missing"
    with pytest.raises(FileNotFoundError):
        lukisan.estimate_avif_quality(missing)
    with pytest.raises(FileNotFoundError):
        lukisan.estimate_webp_quality(missing)


def test_estimate_paths_still_reject_invalid_files(tmp_path: Path) -> None:
    path = tmp_path / "image"
    path.write_bytes(b"hello")
    with pytest.raises(ValueError):
        lukisan.estimate_avif_quality(path)
    with pytest.raises(ValueError):
        lukisan.estimate_webp_quality(path)
