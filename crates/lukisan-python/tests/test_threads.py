"""Concurrency and determinism."""

from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor

from helpers import rgb_image

import lukisan


def test_jxl_is_deterministic() -> None:
    pixels = rgb_image(24, 24)
    first = lukisan.encode_jxl(pixels, 24, 24, distance=1.0, speed="fast")
    second = lukisan.encode_jxl(pixels, 24, 24, distance=1.0, speed="fast")
    assert first == second


def test_jpeg_is_deterministic() -> None:
    pixels = rgb_image(24, 24)
    first = lukisan.encode_jpeg(pixels, 24, 24, quality=88)
    second = lukisan.encode_jpeg(pixels, 24, 24, quality=88)
    assert first == second


def test_jxl_concurrent_matches_sequential() -> None:
    pixels = rgb_image(32, 32)
    expected = lukisan.encode_jxl(pixels, 32, 32, distance=1.0, speed="fast")
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(
            pool.map(
                lambda _: lukisan.encode_jxl(pixels, 32, 32, distance=1.0, speed="fast"),
                range(8),
            )
        )
    assert all(result == expected for result in results)


def test_jpeg_concurrent_matches_sequential() -> None:
    pixels = rgb_image(32, 32)
    expected = lukisan.encode_jpeg(pixels, 32, 32, quality=85)
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(lambda _: lukisan.encode_jpeg(pixels, 32, 32, quality=85), range(8)))
    assert all(result == expected for result in results)
