"""Shared helpers for the lukisan test suite."""

from __future__ import annotations

import shutil
import struct
import subprocess
import tempfile
from array import array
from pathlib import Path

from PIL import Image

DJXL = shutil.which("djxl")

JXL_CODESTREAM = b"\xff\x0a"
JXL_CONTAINER = b"\x00\x00\x00\x0cJXL \x0d\x0a\x87\x0a"

JXL_FORMAT_LAYOUT: dict[str, tuple[int, int]] = {
    "rgb8": (1, 3),
    "rgba8": (1, 4),
    "gray8": (1, 1),
    "graya8": (1, 2),
    "rgb10": (2, 3),
    "rgba10": (2, 4),
    "gray10": (2, 1),
    "graya10": (2, 2),
    "rgb12": (2, 3),
    "rgba12": (2, 4),
    "gray12": (2, 1),
    "graya12": (2, 2),
    "rgb16": (2, 3),
    "rgba16": (2, 4),
    "gray16": (2, 1),
    "graya16": (2, 2),
    "rgb_f32": (4, 3),
    "rgba_f32": (4, 4),
    "gray_f32": (4, 1),
    "rgb_f16": (4, 3),
    "rgba_f16": (4, 4),
    "gray_f16": (4, 1),
    "cmyk8": (1, 4),
    "cmyk16": (2, 4),
}

JPEG_FORMAT_CHANNELS: dict[str, int] = {
    "gray": 1,
    "rgb": 3,
    "ycbcr": 3,
    "cmyk": 4,
    "ycck": 4,
    "ext_rgb": 3,
    "ext_rgbx": 4,
    "ext_bgr": 3,
    "ext_bgrx": 4,
    "ext_xbgr": 4,
    "ext_xrgb": 4,
    "ext_rgba": 4,
    "ext_bgra": 4,
    "ext_abgr": 4,
    "ext_argb": 4,
    "gray16": 1,
    "rgb16": 3,
    "rgba16": 4,
    "gray_f32": 1,
    "rgb_f32": 3,
    "rgba_f32": 4,
}


def rgb_image(width: int = 16, height: int = 16) -> bytes:
    return bytes(
        value
        for y in range(height)
        for x in range(width)
        for value in ((x * 7) % 256, (y * 11) % 256, (x * y * 3) % 256)
    )


def smooth_rgb_image(width: int = 32, height: int = 32) -> bytes:
    """A smooth gradient, suitable for meaningful PSNR comparisons."""
    return bytes(
        value
        for y in range(height)
        for x in range(width)
        for value in (
            40 + (x * 6) % 160,
            40 + (y * 6) % 160,
            40 + ((x + y) * 3) % 160,
        )
    )


def rgba_image(width: int = 16, height: int = 16) -> bytes:
    return bytes(
        value
        for y in range(height)
        for x in range(width)
        for value in ((x * 9) % 256, (y * 5) % 256, ((x + y) * 3) % 256, (x * 16) % 256)
    )


def gray_image(width: int = 16, height: int = 16) -> bytes:
    return bytes((x * 7 + y * 3) % 256 for y in range(height) for x in range(width))


def rgb16_image(width: int = 8, height: int = 8) -> array:
    values: list[int] = []
    for y in range(height):
        for x in range(width):
            values.extend([
                (x * 4000) % 65536,
                (y * 4000) % 65536,
                (x * y * 977) % 65536,
            ])
    return array("H", values)


def jxl_payload(format_name: str, width: int = 4, height: int = 4):
    """Builds a zero-filled buffer matching the given JXL pixel format."""
    item_size, channels = JXL_FORMAT_LAYOUT[format_name]
    count = width * height * channels
    if item_size == 1:
        return bytes(count)
    if item_size == 2:
        return array("H", [0] * count)
    return array("f", [0.5] * count)


def jpeg_payload(format_name: str, width: int = 4, height: int = 4):
    """Builds a mid-gray buffer matching the given JPEG pixel format."""
    channels = JPEG_FORMAT_CHANNELS[format_name]
    count = width * height * channels
    if format_name.endswith("_f32"):
        return array("f", [0.5] * count)
    if format_name.endswith("16"):
        return array("H", [32768] * count)
    return bytes([128] * count)


def jpeg_segments(data: bytes) -> list[tuple[int, bytes]]:
    """Returns (marker, payload) pairs up to and including the first SOS."""
    if not data.startswith(b"\xff\xd8"):
        raise AssertionError("not a JPEG")
    segments: list[tuple[int, bytes]] = []
    pos = 2
    while pos + 1 < len(data):
        if data[pos] != 0xFF:
            break
        marker = data[pos + 1]
        pos += 2
        if marker in (0xD8, 0x01) or 0xD0 <= marker <= 0xD7:
            continue
        if marker == 0xD9:
            break
        length = struct.unpack(">H", data[pos : pos + 2])[0]
        segments.append((marker, data[pos + 2 : pos + length]))
        pos += length
        if marker == 0xDA:
            break
    return segments


ZIGZAG = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
]  # fmt: skip


def quant_tables(data: bytes) -> dict[int, list[int]]:
    """Returns the 8-bit DQT tables by id, in natural (row-major) order."""
    tables: dict[int, list[int]] = {}
    for marker, payload in jpeg_segments(data):
        if marker != 0xDB:
            continue
        for start in range(0, len(payload), 65):
            assert payload[start] >> 4 == 0, "expected 8-bit tables"
            natural = [0] * 64
            for index, value in enumerate(payload[start + 1 : start + 65]):
                natural[ZIGZAG[index]] = value
            tables[payload[start] & 0x0F] = natural
    return tables


def frame_info(data: bytes) -> tuple[int, int, int, int, list[tuple[int, int]]]:
    """Returns (sof_marker, width, height, components, sampling pairs)."""
    for marker, payload in jpeg_segments(data):
        if marker not in (0xC0, 0xC1, 0xC2, 0xC9, 0xCA):
            continue
        height = struct.unpack(">H", payload[1:3])[0]
        width = struct.unpack(">H", payload[3:5])[0]
        components = payload[5]
        sampling = []
        for index in range(components):
            base = 6 + 3 * index
            factor = payload[base + 1]
            sampling.append((factor >> 4, factor & 0x0F))
        return marker, width, height, components, sampling
    raise AssertionError("no SOF marker")


def count_scans(data: bytes) -> int:
    """Counts SOS markers; byte stuffing prevents false positives."""
    return data.count(b"\xff\xda")


def has_marker(data: bytes, marker: int) -> bool:
    return any(current == marker for current, _ in jpeg_segments(data))


def decode_jxl(data: bytes) -> Image.Image:
    """Decodes JPEG XL bytes with libjxl's djxl."""
    if DJXL is None:
        raise RuntimeError("djxl is not installed")
    with tempfile.TemporaryDirectory() as directory:
        source = Path(directory) / "input.jxl"
        target = Path(directory) / "output.png"
        source.write_bytes(data)
        subprocess.run([DJXL, str(source), str(target)], check=True, capture_output=True)
        return Image.open(target).convert("RGB")


def decode_jxl_gray(data: bytes) -> bytes:
    """Decodes JPEG XL bytes to 8-bit grayscale samples."""
    if DJXL is None:
        raise RuntimeError("djxl is not installed")
    with tempfile.TemporaryDirectory() as directory:
        source = Path(directory) / "input.jxl"
        target = Path(directory) / "output.png"
        source.write_bytes(data)
        subprocess.run([DJXL, str(source), str(target)], check=True, capture_output=True)
        return Image.open(target).convert("L").tobytes()


def psnr(expected: bytes, actual: bytes) -> float:
    import numpy as np

    left = np.frombuffer(expected, dtype=np.uint8).astype(np.float64)
    right = np.frombuffer(actual, dtype=np.uint8).astype(np.float64)
    mse = float(((left - right) ** 2).mean())
    if mse == 0:
        return float("inf")
    return 10.0 * float(np.log10(255.0**2 / mse))
