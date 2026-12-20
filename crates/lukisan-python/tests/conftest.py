"""pytest configuration for the lukisan test suite."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).parent))

from helpers import DJXL

requires_djxl = pytest.mark.skipif(DJXL is None, reason="djxl (libjxl) is not installed")


@pytest.fixture
def small_rgb() -> bytes:
    from helpers import rgb_image

    return rgb_image()


@pytest.fixture
def small_gray() -> bytes:
    from helpers import gray_image

    return gray_image()
