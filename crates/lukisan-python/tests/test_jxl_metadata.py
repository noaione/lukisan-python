"""Metadata boxes in JPEG XL output."""

from __future__ import annotations

from helpers import JXL_CONTAINER, rgb_image

import lukisan


def test_exif_and_xmp_force_container() -> None:
    encoded = lukisan.encode_jxl(
        rgb_image(),
        16,
        16,
        exif=b"II*\x00\x08\x00\x00\x00",
        xmp=b"<x:xmpmeta/>",
    )
    assert encoded.startswith(JXL_CONTAINER)
    assert b"Exif" in encoded
    assert b"xml " in encoded


def test_brotli_metadata_uses_brob() -> None:
    plain = lukisan.encode_jxl(rgb_image(), 16, 16, xmp=b"<x:xmpmeta/>" * 8)
    compressed = lukisan.encode_jxl(
        rgb_image(),
        16,
        16,
        xmp=b"<x:xmpmeta/>" * 8,
        brotli_metadata=True,
        brotli_quality=9,
    )
    assert compressed.startswith(JXL_CONTAINER)
    assert b"brobxml " in compressed
    assert len(compressed) < len(plain)


def test_icc_profile_embedded() -> None:
    encoded = lukisan.encode_jxl(
        rgb_image(),
        16,
        16,
        icc_profile=b"\x00" * 128,
        distance=1.0,
    )
    assert encoded


def test_hdr_metadata() -> None:
    encoded = lukisan.encode_jxl(
        rgb_image(),
        16,
        16,
        intensity_target=1000.0,
        min_nits=0.02,
        relative_to_max_display=True,
        linear_below=0.0,
        color_space="bt2020_pq",
    )
    assert encoded
