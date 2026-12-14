"""Type stubs for the lukisan native extension module."""

import os
from typing import Any

__version__: str
__build_info__: dict[str, Any]

class EncodeError(Exception): ...
class JxlEncodeError(EncodeError): ...

class JpegliError(EncodeError):
    code: int
    message: str

class Jhm17Error(EncodeError): ...
class MaroontreeError(EncodeError): ...
class LibaomError(EncodeError): ...
class PngError(EncodeError): ...
class TiffError(EncodeError): ...
class WebpError(EncodeError): ...

def encode_jxl(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def encode_jpeg(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def encode_jhm17(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def encode_maroontree(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def encode_maroontree_yuv(
    image: object,
    options: dict[str, Any],
) -> bytes: ...
def encode_libaom(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def encode_libaom_yuv(
    image: object,
    options: dict[str, Any],
) -> bytes: ...
def libaom_version() -> str: ...
def estimate_avif_quality(data: bytes, encoder: str, tune: str) -> tuple[int, int, tuple[int, int]]: ...
def estimate_avif_quality_path(
    path: str | os.PathLike[str], encoder: str, tune: str
) -> tuple[int, int, tuple[int, int]]: ...
def estimate_webp_quantizers(data: bytes) -> tuple[bool, int, bytes, float | None]: ...
def estimate_webp_quantizers_path(path: str | os.PathLike[str]) -> tuple[bool, int, bytes, float | None]: ...
def optimize_jpeg(data: bytes, options: dict[str, Any]) -> bytes: ...
def optimize_png(data: bytes, options: dict[str, Any]) -> bytes: ...
def encode_fast_lossless(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def transcode_jpeg_lossless(jpeg: Any, options: dict[str, Any]) -> bytes: ...
def jpegli_version() -> tuple[str, int, str | None]: ...
def quality_to_distance(quality: int) -> float: ...
def estimate_jpeg_quality(data: bytes) -> tuple[int | None, str, float | None, bool]: ...
def estimate_jpeg_quality_path(
    path: str | os.PathLike[str],
) -> tuple[int | None, str, float | None, bool]: ...
def ssimulacra2(
    reference: Any,
    distorted: Any,
    width: int,
    height: int,
    *,
    format: str = "rgb8",
) -> float: ...
def encode_png(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def encode_tiff(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def encode_webp_yuv(
    image: object,
    options: dict[str, Any],
) -> bytes: ...
def encode_webp(
    data: Any,
    width: int,
    height: int,
    options: dict[str, Any],
) -> bytes: ...
def gambaran_layout(
    image: object,
    /,
) -> tuple[int, int, str, int, bool, bool, bytes | None, bytes | None]: ...
