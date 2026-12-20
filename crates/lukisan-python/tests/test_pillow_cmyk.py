from __future__ import annotations

import io
from typing import TYPE_CHECKING

import pytest
from PIL import Image

from lukisan import pillow

if TYPE_CHECKING:
    from collections.abc import Callable


@pytest.mark.parametrize("encode", [pillow.encode_jpeg, pillow.encode_jhm17])
def test_cmyk_jpeg_keeps_its_inks(encode: Callable[[Image.Image], bytes]) -> None:
    source = Image.new("CMYK", (16, 16), (200, 40, 0, 10))
    decoded = Image.open(io.BytesIO(encode(source)))
    assert decoded.getpixel((0, 0)) == pytest.approx((200, 40, 0, 10), abs=3)
