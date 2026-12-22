"""Lossless optimization of existing PNG and JPEG files."""

from __future__ import annotations

import io
from typing import Any

import pytest
from helpers import count_scans, frame_info, jpeg_segments, rgb_image, smooth_rgb_image
from PIL import Image

import lukisan


def png_bytes(image: Image.Image) -> bytes:
    buffer = io.BytesIO()
    image.save(buffer, "PNG")
    return buffer.getvalue()


def jpeg_bytes(image: Image.Image, **kwargs) -> bytes:
    buffer = io.BytesIO()
    image.save(buffer, "JPEG", **kwargs)
    return buffer.getvalue()


def test_png_shrinks_and_preserves_pixels() -> None:
    image = Image.frombytes("RGB", (96, 96), smooth_rgb_image(96, 96))
    source = png_bytes(image)
    optimized = lukisan.optimize_png(source)
    assert len(optimized) <= len(source)
    assert Image.open(io.BytesIO(optimized)).tobytes() == image.tobytes()


def test_png_is_deterministic() -> None:
    source = png_bytes(Image.frombytes("RGB", (64, 64), rgb_image(64, 64)))
    assert lukisan.optimize_png(source) == lukisan.optimize_png(source)


def test_png_level_zero_is_accepted() -> None:
    source = png_bytes(Image.frombytes("RGB", (32, 32), rgb_image(32, 32)))
    assert lukisan.optimize_png(source, level=0)[:8] == b"\x89PNG\r\n\x1a\n"


def test_png_level_out_of_range() -> None:
    source = png_bytes(Image.frombytes("RGB", (32, 32), rgb_image(32, 32)))
    with pytest.raises(ValueError, match=r"0\.\.=6"):
        lukisan.optimize_png(source, level=7)


def test_png_rejects_invalid_data() -> None:
    with pytest.raises(ValueError):
        lukisan.optimize_png(b"not a png")


def test_jpeg_shrinks_baseline_and_preserves_pixels() -> None:
    pixels = smooth_rgb_image(96, 96)
    image = Image.frombytes("RGB", (96, 96), pixels)
    source = jpeg_bytes(image, quality=90)
    optimized = lukisan.optimize_jpeg(source)
    assert len(optimized) <= len(source)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()
    marker, *_ = frame_info(optimized)
    assert marker == 0xC2
    assert count_scans(optimized) >= 1


def test_jpeg_never_grows_our_own_output() -> None:
    source = lukisan.encode_jpeg(smooth_rgb_image(64, 64), 64, 64, quality=90)
    optimized = lukisan.optimize_jpeg(source)
    assert len(optimized) <= len(source)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


@pytest.mark.parametrize("pixels", [smooth_rgb_image(49, 35), rgb_image(49, 35)])
def test_jpeg_convert_rgb_to_ycbcr(pixels: bytes) -> None:
    source = lukisan.encode_jpeg(pixels, 49, 35, quality=100, rgb=True, jfif=False)
    with pytest.raises(lukisan.JpegliError, match="Only YCbCr"):
        lukisan.optimize_jpeg(source)
    converted = lukisan.optimize_jpeg(source, convert_rgb=True, threads=1)
    assert frame_info(converted)[1:] == (49, 35, 3, [(1, 1)] * 3)
    reference = Image.open(io.BytesIO(source)).convert("RGB").tobytes()
    decoded = Image.open(io.BytesIO(converted)).convert("RGB").tobytes()
    assert lukisan.ssimulacra2(reference, decoded, 49, 35) > 90
    assert len(lukisan.optimize_jpeg(converted, threads=1)) <= len(converted)


def test_jpeg_convert_rgb_preserves_selected_markers() -> None:
    icc = b"test ICC profile"
    source = lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, rgb=True, jfif=False, icc_profile=icc)
    exif = b"Exif\x00\x00test"
    comment = b"test comment"
    markers = b"\xff\xe1" + (len(exif) + 2).to_bytes(2, "big") + exif
    markers += b"\xff\xfe" + (len(comment) + 2).to_bytes(2, "big") + comment
    source = source[:2] + markers + source[2:]
    converted = lukisan.optimize_jpeg(source, convert_rgb=True, threads=1)
    segments = jpeg_segments(converted)
    assert any(m == 0xE2 and icc in payload for m, payload in segments)
    assert any(m == 0xE1 and payload == exif for m, payload in segments)
    assert any(m == 0xFE and payload == comment for m, payload in segments)
    assert not any(m == 0xEE and payload.startswith(b"Adobe") for m, payload in segments)
    stripped = lukisan.optimize_jpeg(
        source, convert_rgb=True, keep_icc=False, keep_exif=False, keep_comments=False, threads=1
    )
    assert not any(m in (0xE1, 0xE2, 0xFE) for m, _ in jpeg_segments(stripped))


def test_jpeg_convert_rgb_leaves_ycbcr_lossless() -> None:
    source = lukisan.encode_jpeg(smooth_rgb_image(32, 32), 32, 32, quality=90)
    result = lukisan.optimize_jpeg(source, convert_rgb=True, threads=1)
    assert len(result) <= len(source)
    assert Image.open(io.BytesIO(result)).tobytes() == Image.open(io.BytesIO(source)).tobytes()
    with pytest.raises(ValueError, match="cannot be combined"):
        lukisan.optimize_jpeg(source, convert_rgb=True, grayscale=True)


def test_jpeg_preserves_markers() -> None:
    pixels = smooth_rgb_image(64, 64)
    image = Image.frombytes("RGB", (64, 64), pixels)
    icc = b"lukisan-test-icc" * 8
    comment = b"lukisan test comment"
    source = jpeg_bytes(image, quality=88, icc_profile=icc, comment=comment)
    optimized = lukisan.optimize_jpeg(source)
    segments = list(jpeg_segments(optimized))
    assert any(marker == 0xE2 and icc in payload for marker, payload in segments)
    assert any(marker == 0xFE and comment in payload for marker, payload in segments)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_rejects_invalid_data() -> None:
    with pytest.raises(lukisan.JpegliError):
        lukisan.optimize_jpeg(b"not a jpeg")


@pytest.mark.parametrize("progressive", [False, True])
def test_jpeg_rejects_truncated_data(progressive: bool) -> None:
    source = jpeg_bytes(Image.frombytes("RGB", (64, 48), smooth_rgb_image(64, 48)), progressive=progressive)
    last_scan = source.rindex(b"\xff\xda")
    # Inside a scan, without the EOI marker, and (progressive) between two scans.
    for cut in (last_scan + 20, len(source) - 2, last_scan):
        with pytest.raises(lukisan.JpegliError):
            lukisan.optimize_jpeg(source[:cut])
    assert lukisan.optimize_jpeg(source)
    assert lukisan.optimize_jpeg(source + b"trailing data")


def test_jpeg_rejects_arithmetic() -> None:
    source = lukisan.encode_jhm17(rgb_image(16, 16), 16, 16, arithmetic_coding=True)
    with pytest.raises(lukisan.JpegliError):
        lukisan.optimize_jpeg(source)


def png_chunks(data: bytes) -> list[tuple[bytes, bytes]]:
    """Splits a PNG into (chunk type, payload) pairs."""
    chunks: list[tuple[bytes, bytes]] = []
    position = 8
    while position < len(data):
        length = int.from_bytes(data[position : position + 4], "big")
        kind = data[position + 4 : position + 8]
        chunks.append((kind, data[position + 8 : position + 8 + length]))
        position += 12 + length
    return chunks


def test_png_strip_all_drops_ancillary_chunks() -> None:
    from PIL.PngImagePlugin import PngInfo

    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    info = PngInfo()
    info.add_text("Comment", "lukisan")
    buffer = io.BytesIO()
    image.save(buffer, "PNG", pnginfo=info, compress_level=0)
    source = buffer.getvalue()
    assert any(kind == b"tEXt" for kind, _ in png_chunks(source))
    stripped = lukisan.optimize_png(source, strip="all")
    assert not any(kind == b"tEXt" for kind, _ in png_chunks(stripped))
    assert Image.open(io.BytesIO(stripped)).tobytes() == image.tobytes()


def test_png_filters_and_deflate_options() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = png_bytes(image)
    for optimized in (
        lukisan.optimize_png(source, filters=("none", "sub")),
        lukisan.optimize_png(source, filters=("entropy", "bigrams")),
        lukisan.optimize_png(source, deflate="zopfli", zopfli_iterations=1),
        lukisan.optimize_png(source, compression=12),
        lukisan.optimize_png(source, interlace=True),
    ):
        assert Image.open(io.BytesIO(optimized)).tobytes() == image.tobytes()


def test_png_interlace_option_sets_adam7() -> None:
    # Store without compression: any optimized rewrite is smaller, so the
    # never-grow rule cannot return the input and swallow the interlace request.
    image = Image.frombytes("RGB", (256, 256), smooth_rgb_image(256, 256))
    buffer = io.BytesIO()
    image.save(buffer, "PNG", compress_level=0)
    source = buffer.getvalue()
    optimized = lukisan.optimize_png(source, interlace=True)
    assert len(optimized) < len(source)
    ihdr = next(payload for kind, payload in png_chunks(optimized) if kind == b"IHDR")
    assert ihdr[12] == 1


def test_png_rejects_unknown_and_out_of_range_options() -> None:
    source = png_bytes(Image.frombytes("RGB", (32, 32), rgb_image(32, 32)))
    with pytest.raises(TypeError):
        lukisan.optimize_png(source, bogus=1)
    with pytest.raises(ValueError):
        lukisan.optimize_png(source, compression=13)
    with pytest.raises(ValueError):
        lukisan.optimize_png(source, filters=("bogus",))


def test_png_options_object() -> None:
    image = Image.frombytes("RGB", (32, 32), smooth_rgb_image(32, 32))
    source = png_bytes(image)
    options = lukisan.PngOptimizeOptions(level=1)
    assert Image.open(io.BytesIO(options.optimize(source))).tobytes() == image.tobytes()
    with pytest.raises(TypeError):
        lukisan.optimize_png(source, options, level=3)


def test_jpeg_sequential_layout() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = jpeg_bytes(image, quality=90)
    optimized = lukisan.optimize_jpeg(source, progressive_search=False, progressive_level=0)
    marker, *_ = frame_info(optimized)
    assert marker == 0xC0
    assert count_scans(optimized) == 1
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_fixed_progressive_level() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = jpeg_bytes(image, quality=90)
    optimized = lukisan.optimize_jpeg(source, progressive_search=False, progressive_level=1)
    marker, *_ = frame_info(optimized)
    assert marker == 0xC2
    assert count_scans(optimized) >= 3


def test_jpeg_custom_scan_script() -> None:
    # A Pillow baseline leaves the Huffman tables unoptimised, so the
    # sequential rewrite is guaranteed to be smaller and therefore kept.
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = jpeg_bytes(image, quality=90)
    optimized = lukisan.optimize_jpeg(source, scan_script=(((0, 1, 2), 0, 63, 0, 0),))
    marker, *_ = frame_info(optimized)
    assert marker == 0xC0
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()
    forced = lukisan.optimize_jpeg(source, scan_script=(((0, 1, 2), 0, 63, 0, 0),), progressive_search=True)
    marker, *_ = frame_info(forced)
    assert marker == 0xC0


def test_jpeg_restart_interval() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = jpeg_bytes(image, quality=90)
    optimized = lukisan.optimize_jpeg(source, restart_interval=2)
    segments = list(jpeg_segments(optimized))
    assert any(marker == 0xDD for marker, _ in segments)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_drops_selected_markers() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    icc = b"lukisan-test-icc" * 8
    comment = b"lukisan test comment"
    source = jpeg_bytes(image, quality=88, icc_profile=icc, comment=comment)
    optimized = lukisan.optimize_jpeg(source, keep_icc=False, keep_comments=False)
    segments = list(jpeg_segments(optimized))
    assert not any(marker == 0xE2 for marker, _ in segments)
    assert not any(marker == 0xFE for marker, _ in segments)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


@pytest.mark.parametrize(
    "options",
    [{}, {"progressive_search": False, "progressive_level": 0}, {"convert_rgb": True}],
    ids=["search", "larger-rewrite", "convert-rgb"],
)
def test_jpeg_drops_markers_from_every_result(options: dict[str, Any]) -> None:
    pixels = Image.frombytes("RGB", (64, 64), rgb_image(64, 64))
    plain = lukisan.optimize_jpeg(jpeg_bytes(pixels, quality=90))
    payloads = {
        "keep_exif": (0xE1, b"Exif\0\0secret-exif"),
        "keep_xmp": (0xE1, b"http://ns.adobe.com/xap/1.0/\0secret-xmp"),
        "keep_icc": (0xE2, b"ICC_PROFILE\0\1\1secret-icc"),
        "keep_comments": (0xFE, b"secret-comment"),
    }
    extended = (0xE1, b"http://ns.adobe.com/xmp/extension/\0" + bytes(40) + b"secret-extended")
    segments = b"".join(
        bytes([0xFF, marker]) + (len(payload) + 2).to_bytes(2, "big") + payload
        for marker, payload in [*payloads.values(), extended]
    )
    source = plain[:2] + segments + plain[2:]
    for option, (_, payload) in payloads.items():
        kwargs: dict[str, Any] = {**options, option: False}
        result = lukisan.optimize_jpeg(source, **kwargs)
        assert payload not in result
        assert (extended[1] in result) == (option != "keep_xmp")
        for other, (_, kept) in payloads.items():
            assert (kept in result) == (other != option), other
        assert len(result) < len(source)
        assert Image.open(io.BytesIO(result)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_optimize_huffman_off_and_unknown_option() -> None:
    pixels = smooth_rgb_image(48, 48)
    source = lukisan.encode_jpeg(pixels, 48, 48, quality=90)
    plain = lukisan.optimize_jpeg(source, optimize_huffman=False)
    optimized = lukisan.optimize_jpeg(source)
    assert len(optimized) <= len(plain)
    with pytest.raises(TypeError):
        lukisan.optimize_jpeg(source, bogus=True)


def test_jpeg_options_object() -> None:
    image = Image.frombytes("RGB", (32, 32), smooth_rgb_image(32, 32))
    source = jpeg_bytes(image, quality=88)
    options = lukisan.JpegOptimizeOptions(keep_comments=False)
    assert Image.open(io.BytesIO(options.optimize(source))).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_optimize_threads_match_serial() -> None:
    image = Image.frombytes("RGB", (256, 256), smooth_rgb_image(256, 256))
    source = jpeg_bytes(image, quality=90)
    serial = lukisan.optimize_jpeg(source, threads=1)
    two = lukisan.optimize_jpeg(source, threads=2)
    auto_zero = lukisan.optimize_jpeg(source, threads=0)
    auto_none = lukisan.optimize_jpeg(source, threads=None)
    assert two == serial
    assert auto_zero == serial
    assert auto_none == serial
    assert len(serial) <= len(source)


def test_jpeg_grayscale_drops_chroma_and_rgb_icc() -> None:
    pixels = smooth_rgb_image(49, 35)
    image = Image.frombytes("RGB", (49, 35), pixels)
    icc = b"lukisan-test-icc" * 8
    comment = b"lukisan test comment"
    exif_obj = Image.Exif()
    exif_obj[0x010E] = "lukisan"
    exif = exif_obj.tobytes()
    for subsampling in (0, 2):
        source = jpeg_bytes(
            image,
            quality=90,
            subsampling=subsampling,
            icc_profile=icc,
            exif=exif,
            comment=comment,
        )
        optimized = lukisan.optimize_jpeg(source, grayscale=True)
        marker, width, height, components, sampling = frame_info(optimized)
        assert (width, height, components) == (49, 35, 1)
        assert sampling == [(1, 1)]
        assert marker == 0xC2

        segments = list(jpeg_segments(optimized))
        assert not any(m == 0xE2 and b"ICC_PROFILE\x00" in payload for m, payload in segments)
        assert any(m == 0xFE and comment in payload for m, payload in segments)
        assert any(m == 0xE1 and payload.startswith(b"Exif\x00\x00") for m, payload in segments)

        decoded = Image.open(io.BytesIO(optimized))
        assert decoded.mode == "L"
        src_luma = Image.open(io.BytesIO(source))
        src_luma.draft("L", src_luma.size)
        assert decoded.tobytes() == src_luma.tobytes()


def test_jpeg_grayscale_on_already_grayscale_keeps_icc() -> None:
    image = Image.frombytes("L", (48, 48), bytes((x * 5 + y * 3) % 256 for y in range(48) for x in range(48)))
    icc = b"lukisan-gray-icc" * 4
    source = jpeg_bytes(image, quality=88, icc_profile=icc)
    optimized = lukisan.optimize_jpeg(source, grayscale=True)
    segments = list(jpeg_segments(optimized))
    assert any(m == 0xE2 and icc in payload for m, payload in segments)
    decoded = Image.open(io.BytesIO(optimized))
    assert decoded.mode == "L"
    assert decoded.tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_grayscale_sequential_and_parallel() -> None:
    image = Image.frombytes("RGB", (256, 256), smooth_rgb_image(256, 256))
    source = jpeg_bytes(image, quality=90)
    seq = lukisan.optimize_jpeg(
        source,
        lukisan.JpegOptimizeOptions(grayscale=True, progressive_search=False, progressive_level=0),
    )
    marker, _, _, components, sampling = frame_info(seq)
    assert marker == 0xC0
    assert components == 1
    assert sampling == [(1, 1)]

    serial = lukisan.optimize_jpeg(source, grayscale=True, threads=1)
    parallel = lukisan.optimize_jpeg(source, grayscale=True, threads=2)
    assert parallel == serial
    assert frame_info(serial)[3] == 1


def test_jpeg_convert_rgb_honours_sequential_layout() -> None:
    rgb_jpeg = lukisan.encode_jpeg(smooth_rgb_image(32, 32), 32, 32, quality=100, yuv=False)
    seq = lukisan.optimize_jpeg(rgb_jpeg, convert_rgb=True, progressive_search=False, progressive_level=0)
    marker, *_ = frame_info(seq)
    assert marker == 0xC0


def test_jpeg_optimize_validates_scan_script() -> None:
    source = jpeg_bytes(Image.frombytes("RGB", (32, 32), smooth_rgb_image(32, 32)), quality=90)
    with pytest.raises(ValueError, match="1 and 128"):
        lukisan.optimize_jpeg(source, scan_script=())
    with pytest.raises(ValueError, match="spectral"):
        lukisan.optimize_jpeg(source, scan_script=(((0,), 10, 5, 0, 0),))
    with pytest.raises(ValueError, match="ascend"):
        lukisan.optimize_jpeg(source, scan_script=(((1, 0), 0, 0, 0, 0),))
    with pytest.raises(ValueError, match="component"):
        lukisan.optimize_jpeg(source, grayscale=True, scan_script=(((0, 1, 2), 0, 63, 0, 0),))
