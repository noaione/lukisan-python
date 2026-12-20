"""JPEG XL encoding through the pure-Rust jixel encoder.

The entry points take an interleaved pixel buffer (anything supporting the
buffer protocol: bytes, bytearray, memoryview or a NumPy array) and return
the encoded bytes. Option objects mirror jixel's EncodeConfig; a value of
None means "leave the field untouched", so the encoder default -- including
whatever the chosen speed tier enables -- applies.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from lukisan._lukisan import (
    encode_fast_lossless as _encode_fast_lossless,
)
from lukisan._lukisan import (
    encode_jxl as _encode_jxl,
)
from lukisan._lukisan import (
    transcode_jpeg_lossless as _transcode_jpeg_lossless,
)
from lukisan._util import native, resolve
from lukisan.enums import (
    Arbiter,
    CodingTransform,
    ColorSpacePreset,
    DecodingSpeed,
    Grain,
    GroupOrder,
    InkConvention,
    LossyModular,
    Orientation,
    PixelFormat,
    Primaries,
    RenderingIntent,
    Speed,
    TransferFunction,
    WhitePoint,
)

__all__ = [
    "FastLosslessOptions",
    "GainMap",
    "GainMapMetadata",
    "JxlOptions",
    "TranscodeOptions",
    "encode",
    "encode_fast_lossless",
    "transcode_jpeg_lossless",
]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, bytearray, memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class GainMapMetadata:
    """ISO 21496-1 gain map metadata.

    Per-channel arrays are ordered R, G, B. Values follow the Ultra HDR
    conventions: min/max are log2 of the smallest/largest gain, headrooms are
    log2 of each rendition's headroom, offsets are normalised 0..1.
    """

    min: tuple[float, float, float] = (0.0, 0.0, 0.0)
    """Smallest gain per channel, stored as log2."""
    max: tuple[float, float, float] = (0.0, 0.0, 0.0)
    """Largest gain per channel, stored as log2."""
    gamma: tuple[float, float, float] = (1.0, 1.0, 1.0)
    """Gamma applied to the stored gain map samples per channel."""
    base_offset: tuple[float, float, float] = (1 / 64, 1 / 64, 1 / 64)
    """Offset added to the base rendition before applying the gain."""
    alternate_offset: tuple[float, float, float] = (1 / 64, 1 / 64, 1 / 64)
    """Offset added to the alternate rendition."""
    base_hdr_headroom: float = 0.0
    """Base rendition's HDR headroom, stored as log2."""
    alternate_hdr_headroom: float = 0.0
    """Alternate rendition's HDR headroom, stored as log2."""
    backward_direction: bool = False
    """Apply the map base-to-alternate instead of the reverse."""
    use_base_color_space: bool = True
    """Store the gain map samples in the base rendition's colour space."""
    raw: bytes | None = None
    """Complete ISO 21496-1 metadata blob; overrides the float fields above."""


@dataclass(frozen=True, slots=True, kw_only=True)
class GainMap:
    """HDR gain map attached to an encode.

    The primary image is the base rendition; the map is written as a second
    codestream in a jhgm box, which forces the output into the JXL container
    form.
    """

    pixels: PixelBuffer
    """Gain map samples: width * height, or width * height * 3 for RGB."""
    width: int
    """Gain map width in pixels."""
    height: int
    """Gain map height in pixels."""
    format: str = "gray8"
    """Sample layout: gray8, rgb8, gray10/12/16 or rgb10/12/16."""
    metadata: GainMapMetadata | None = None
    """ISO 21496-1 metadata; None writes the identity map metadata."""
    distance: float | None = None
    """Butteraugli distance for the map; None inherits the primary image's."""
    lossless: bool = False
    """Encode the gain map losslessly."""
    color_space: ColorSpacePreset | str | None = None
    """Colour encoding of the gain map samples."""
    alternate_color_space: ColorSpacePreset | str | None = None
    """Colour encoding of the alternate (usually HDR) rendition."""
    alternate_icc_profile: bytes | None = None
    """ICC profile of the alternate rendition."""


@dataclass(frozen=True, slots=True, kw_only=True)
class JxlOptions:
    """Every option accepted by the JPEG XL encoder."""

    format: PixelFormat | str = PixelFormat.RGB8
    """Interleaved pixel layout of the input buffer."""
    distance: float | None = None
    """Butteraugli distance, lower is better; mutually exclusive with quality."""
    quality: float | None = None
    """libjpeg-style quality mapped onto a distance; mutually exclusive with distance."""
    lossless: bool = False
    """Encode losslessly through the modular path; distance is then ignored."""
    near_lossless: int = 0
    """Near-lossless bound for lossless encodes, in code values."""
    speed: Speed | str | None = None
    """Encoder effort tier."""
    progressive: bool | None = None
    """Shortcut for cjxl's -p: qprogressive_ac, progressive_dc, group_order="center_first" and patches=False.

    Each of those four keeps its own value when you set it explicitly. For lossless it
    selects the progressive Squeeze transform.
    """
    qprogressive_ac: bool | None = None
    """Split the lossy AC data into coefficient-shift passes (two by default, see progressive_passes).

    This is the shift-quantized progressive AC of cjxl's --qprogressive_ac and what progressive
    did before it became the -p shortcut. For lossless it selects the progressive Squeeze transform.
    """
    progressive_passes: int | None = None
    """Number of lossy VarDCT passes, 1 to 4."""
    progressive_shifts: list[int] | None = None
    """Explicit per-pass coefficient shift schedule: 1 to 4 values in 0 to 3."""
    progressive_dc: bool | None = None
    """Code the lossy DC image as its own squeezed modular frame."""
    progressive_dc_levels: int | None = None
    """Cap the progressive DC frame to its N finest squeeze levels."""
    patches: bool | None = None
    """Repeated-content patch dictionary."""
    patch_epf: bool | None = None
    """Fit the edge-preserving filter together with glyph patches."""
    glyph_templates: bool | None = None
    """Glyph templates for text screenshots."""
    splines: bool | None = None
    """Thin-curvilinear-structure spline coding (experimental)."""
    edge_splines: bool | None = None
    """Coherent edge spline coding (experimental)."""
    dots: bool | None = None
    """Isolated bright/dark dot coding (experimental)."""
    ink_layer: bool | None = None
    """Palette-plus-coverage ink layer for line art (experimental)."""
    vector_layers: bool | None = None
    """Flat-colour vector layers (experimental)."""
    crop_frames: bool | None = None
    """Crop frames over a VarDCT base (experimental)."""
    upsampling: bool | None = None
    """Nearest-neighbour decoder upsampling of integer-upscaled content."""
    function_fields: bool | None = None
    """Function-like extra-channel coding."""
    function_fields_portable: bool | None = None
    """Restrict function fields to the syntax older decoders read."""
    learned_rate: bool | None = None
    """Price transform candidates from the image's own coefficient statistics."""
    lossy_modular: LossyModular | str | None = None
    """Lossy encoding arm: off, auto (race both) or force (modular)."""
    modular_vertical_first: bool | None = None
    """Start the shared Squeeze pyramid vertically in forced modular frames."""
    group_order: GroupOrder | str | None = None
    """Order in which lossy groups are stored."""
    alpha_distance: float | None = None
    """Distance of the alpha channel; 0 keeps alpha lossless."""
    fill_invisible: bool | None = None
    """Smooth colours underneath fully transparent pixels before lossy coding."""
    num_threads: int | None = None
    """Worker thread count."""
    arbiter: Arbiter | str | None = None
    """Perceptual metric the lossy encoder tunes for."""
    decoding_speed: DecodingSpeed | str | None = None
    """Decode-speed/density tradeoff for lossless encodes."""
    orientation: Orientation | str | None = None
    """EXIF orientation signalled in the codestream."""
    color_space: ColorSpacePreset | str | None = None
    """Named colour encoding preset."""
    white_point: WhitePoint | str | None = None
    """White point override for the granular colour encoding."""
    primaries: Primaries | str | None = None
    """Colour primaries override for the granular colour encoding."""
    transfer_function: TransferFunction | str | None = None
    """Transfer function override for the granular colour encoding."""
    rendering_intent: RenderingIntent | str | None = None
    """Rendering intent override for the granular colour encoding."""
    icc_profile: bytes | None = None
    """Source ICC profile embedded in the codestream."""
    exif: bytes | None = None
    """Raw TIFF metadata, without the Exif prefix."""
    xmp: bytes | None = None
    """XMP packet."""
    brotli_metadata: bool = False
    """Compress EXIF/XMP with Brotli (brob boxes)."""
    brotli_quality: int = 9
    """Brotli quality, 0 to 11."""
    brotli_lgwin: int = 22
    """Brotli window size, 10 to 24."""
    intensity_target: float | None = None
    """HDR peak display luminance in nits."""
    min_nits: float | None = None
    """HDR mastering black level in nits."""
    relative_to_max_display: bool | None = None
    """ToneMapping `relative_to_max_display` flag."""
    linear_below: float | None = None
    """ToneMapping `linear_below` value."""
    coding_transform: CodingTransform | str | None = None
    """Colour transform of lossy frames."""
    grain: Grain | str | None = "off"
    """Grain synthesis mode."""
    grain_multiplier: float = 1.0
    """Grain multiplier used with the measured mode."""
    grain_lut: list[float] | None = None
    """Explicit 8-point grain strength LUT with values in 0 to 1."""
    photon_noise_iso: float | None = None
    """Photon-noise ISO; overrides grain when set."""
    ink_convention: InkConvention | str | None = None
    """How CMYK samples encode ink amount."""
    gain_map: GainMap | None = None
    """HDR gain map to attach."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def encode(self, data: PixelBuffer, width: int, height: int) -> bytes:
        """Encodes one image with these options."""
        return _encode_jxl(data, width, height, self.to_native())


@dataclass(frozen=True, slots=True, kw_only=True)
class FastLosslessOptions:
    """Options for jixel's fast-lossless encoder."""

    format: str = "rgb8"
    """Pixel layout: rgb8, rgba8, gray8, graya8 or a 10/12/16-bit variant."""
    alpha_premultiplied: bool = False
    """Whether the colour channels are premultiplied by alpha."""
    orientation: Orientation | str | None = None
    """EXIF orientation signalled in the codestream."""
    color_space: ColorSpacePreset | str | None = None
    """Named colour encoding preset."""
    white_point: WhitePoint | str | None = None
    """White point override for the granular colour encoding."""
    primaries: Primaries | str | None = None
    """Colour primaries override for the granular colour encoding."""
    transfer_function: TransferFunction | str | None = None
    """Transfer function override for the granular colour encoding."""
    rendering_intent: RenderingIntent | str | None = None
    """Rendering intent override for the granular colour encoding."""
    intrinsic_size: tuple[int, int] | None = None
    """Intrinsic (display) size hint, as width and height."""
    icc_profile: bytes | None = None
    """Embedded ICC profile."""
    exif: bytes | None = None
    """Raw TIFF metadata, without the Exif prefix."""
    xmp: bytes | None = None
    """XMP packet."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def encode(self, data: PixelBuffer, width: int, height: int) -> bytes:
        """Encodes one image with these options."""
        return _encode_fast_lossless(data, width, height, self.to_native())


@dataclass(frozen=True, slots=True, kw_only=True)
class TranscodeOptions:
    """Options for lossless JPEG to JPEG XL transcoding."""

    jpeg_reconstruction: bool = True
    """Embed the data needed to rebuild the original JPEG bytes."""
    num_threads: int = 1
    """Worker threads used while building the codestream."""
    speed: Speed | str | None = None
    """Entropy-coding effort."""
    brotli_metadata: bool = False
    """Compress the reconstruction data and metadata with Brotli."""
    brotli_quality: int = 9
    """Brotli quality, 0 to 11."""
    brotli_lgwin: int = 22
    """Brotli window size, 10 to 24."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def transcode(self, jpeg: bytes) -> bytes:
        """Losslessly transcodes a JPEG with these options."""
        return _transcode_jpeg_lossless(jpeg, self.to_native())


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: JxlOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into a JPEG XL codestream.

    Pass either a prebuilt JxlOptions or keyword options such as
    quality=90 or speed="slow".
    """
    resolved = resolve(options, overrides, JxlOptions, "options")
    return _encode_jxl(data, width, height, resolved.to_native())


def encode_fast_lossless(
    data: PixelBuffer,
    width: int,
    height: int,
    options: FastLosslessOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an image with jixel's fast lossless path."""
    resolved = resolve(options, overrides, FastLosslessOptions, "options")
    return _encode_fast_lossless(data, width, height, resolved.to_native())


def transcode_jpeg_lossless(
    jpeg: bytes,
    options: TranscodeOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Losslessly transcodes JPEG bytes into JPEG XL."""
    resolved = resolve(options, overrides, TranscodeOptions, "options")
    return _transcode_jpeg_lossless(jpeg, resolved.to_native())
