"""Lossless JPEG to JPEG XL transcoding."""

from __future__ import annotations

import pytest
from conftest import requires_djxl
from helpers import rgb_image

import lukisan


def _jpeg_bytes() -> bytes:
    return lukisan.encode_jpeg(rgb_image(32, 32), 32, 32, quality=92, progressive_level=0)


def test_transcode_produces_container() -> None:
    encoded = lukisan.transcode_jpeg_lossless(_jpeg_bytes())
    assert encoded.startswith(b"\x00\x00\x00\x0c")


def test_transcode_with_brotli() -> None:
    encoded = lukisan.transcode_jpeg_lossless(_jpeg_bytes(), brotli_metadata=True)
    assert encoded.startswith(b"\x00\x00\x00\x0c")


def test_transcode_options_object() -> None:
    options = lukisan.TranscodeOptions(jpeg_reconstruction=False, num_threads=2)
    assert options.transcode(_jpeg_bytes())


def test_transcode_rejects_garbage() -> None:
    with pytest.raises(lukisan.JxlEncodeError):
        lukisan.transcode_jpeg_lossless(b"not a jpeg")


@requires_djxl
def test_transcode_reconstructs_jpeg() -> None:
    import subprocess
    import tempfile
    from pathlib import Path

    from helpers import DJXL

    assert DJXL is not None
    source = _jpeg_bytes()
    with tempfile.TemporaryDirectory() as directory:
        jxl = Path(directory) / "image.jxl"
        out = Path(directory) / "image.jpg"
        jxl.write_bytes(lukisan.transcode_jpeg_lossless(source))
        subprocess.run([DJXL, str(jxl), str(out)], check=True, capture_output=True)
        assert out.read_bytes() == source
