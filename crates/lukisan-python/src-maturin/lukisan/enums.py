"""Enumerated option values accepted by the JPEG XL, JPEG and AVIF encoders."""

from __future__ import annotations

from enum import StrEnum

__all__ = [
    "Arbiter",
    "ChromaSubsampling",
    "CodingTransform",
    "ColorSpacePreset",
    "DecodingSpeed",
    "DensityUnit",
    "Grain",
    "GroupOrder",
    "InkConvention",
    "Jhm17ChromaSubsampling",
    "Jhm17PixelFormat",
    "Jhm17Polish",
    "Jhm17Progressive",
    "Jhm17QuantizationTable",
    "JpegPixelFormat",
    "LibaomChroma",
    "LibaomColor",
    "LibaomPixelFormat",
    "LibaomTiling",
    "LibaomTune",
    "LossyModular",
    "MaroontreeChroma",
    "MaroontreeCodec",
    "MaroontreeColor",
    "MaroontreePixelFormat",
    "MaroontreeSpeed",
    "Orientation",
    "PixelFormat",
    "PngColor",
    "PngFilter",
    "PngIntent",
    "PngPixelFormat",
    "Primaries",
    "RenderingIntent",
    "Speed",
    "TiffCompression",
    "TiffLevel",
    "TiffPixelFormat",
    "TransferFunction",
    "WebpAlphaFiltering",
    "WebpFilterType",
    "WebpImageHint",
    "WebpPixelFormat",
    "WebpPreset",
    "WhitePoint",
]


class PixelFormat(StrEnum):
    """Interleaved pixel layouts accepted by the JPEG XL encoder."""

    RGB8 = "rgb8"
    RGBA8 = "rgba8"
    GRAY8 = "gray8"
    GRAYA8 = "graya8"
    RGB10 = "rgb10"
    RGBA10 = "rgba10"
    GRAY10 = "gray10"
    GRAYA10 = "graya10"
    RGB12 = "rgb12"
    RGBA12 = "rgba12"
    GRAY12 = "gray12"
    GRAYA12 = "graya12"
    RGB16 = "rgb16"
    RGBA16 = "rgba16"
    GRAY16 = "gray16"
    GRAYA16 = "graya16"
    RGB_F32 = "rgb_f32"
    RGBA_F32 = "rgba_f32"
    GRAY_F32 = "gray_f32"
    RGB_F16 = "rgb_f16"
    RGBA_F16 = "rgba_f16"
    GRAY_F16 = "gray_f16"
    CMYK8 = "cmyk8"
    CMYK16 = "cmyk16"


class Speed(StrEnum):
    """Encoder effort tiers, from fastest to densest.

    They map roughly onto cjxl's -e scale:
    ultra_fast ~ e1, fastest ~ e2, fast ~ e3-4, medium ~ e5,
    medium_slow ~ e6, slow ~ e7-8, extra_slow ~ e9-10.
    """

    ULTRA_FAST = "ultra_fast"
    FASTEST = "fastest"
    FAST = "fast"
    MEDIUM = "medium"
    MEDIUM_SLOW = "medium_slow"
    SLOW = "slow"
    EXTRA_SLOW = "extra_slow"


class LossyModular(StrEnum):
    """Which arm the lossy encoder uses."""

    OFF = "off"
    AUTO = "auto"
    FORCE = "force"


class GroupOrder(StrEnum):
    """Codestream order of the lossy VarDCT groups."""

    SCANLINE = "scanline"
    CENTER_FIRST = "center_first"
    DIAGONALS = "diagonals"


class Arbiter(StrEnum):
    """Perceptual metric that settles disagreements between metrics."""

    SSIMULACRA2 = "ssimulacra2"
    CVVDP = "cvvdp"


class DecodingSpeed(StrEnum):
    """Decode-speed/density tradeoff for lossless encoding."""

    FASTEST = "fastest"
    FAST = "fast"
    SLOW = "slow"


class CodingTransform(StrEnum):
    """Colour transform applied to lossy frames."""

    XYB = "xyb"
    YCBCR = "ycbcr"
    RGB = "rgb"


class Orientation(StrEnum):
    """EXIF orientation written into the codestream."""

    NORMAL = "normal"
    FLIP_H = "flip_h"
    ROTATE_180 = "rotate_180"
    FLIP_V = "flip_v"
    TRANSPOSE = "transpose"
    ROTATE_90 = "rotate_90"
    TRANSVERSE = "transverse"
    ROTATE_270 = "rotate_270"


class ColorSpacePreset(StrEnum):
    """Named colour encodings for the codestream's colour description."""

    SRGB = "srgb"
    SRGB_LINEAR = "srgb_linear"
    DISPLAY_P3 = "display_p3"
    BT2020_PQ = "bt2020_pq"
    BT2020_HLG = "bt2020_hlg"


class Primaries(StrEnum):
    """Colour primaries (JXL enumeration)."""

    RESERVED = "reserved"
    BT709 = "bt709"
    UNSPECIFIED = "unspecified"
    BT470M = "bt470m"
    BT470BG = "bt470bg"
    BT601 = "bt601"
    SMPTE240 = "smpte240"
    GENERIC_FILM = "generic_film"
    BT2020 = "bt2020"
    XYZ = "xyz"
    SMPTE431 = "smpte431"
    SMPTE432 = "smpte432"
    EBU3213 = "ebu3213"


class TransferFunction(StrEnum):
    """Transfer characteristics (JXL enumeration)."""

    RESERVED = "reserved"
    BT709 = "bt709"
    UNSPECIFIED = "unspecified"
    BT470M = "bt470m"
    BT470BG = "bt470bg"
    BT601 = "bt601"
    SMPTE240 = "smpte240"
    LINEAR = "linear"
    LOG100 = "log100"
    LOG100_SQRT10 = "log100_sqrt10"
    IEC61966 = "iec61966"
    BT1361 = "bt1361"
    SRGB = "srgb"
    BT2020_10BIT = "bt2020_10bit"
    BT2020_12BIT = "bt2020_12bit"
    SMPTE2084 = "smpte2084"
    SMPTE428 = "smpte428"
    HLG = "hlg"


class WhitePoint(StrEnum):
    """White point of the colour encoding."""

    D65 = "d65"
    CUSTOM = "custom"
    E = "e"
    DCI = "dci"


class RenderingIntent(StrEnum):
    """Rendering intent of the colour encoding."""

    PERCEPTUAL = "perceptual"
    RELATIVE = "relative"
    SATURATION = "saturation"
    ABSOLUTE = "absolute"


class Grain(StrEnum):
    """Decoder-side film grain synthesis for lossy VarDCT frames."""

    OFF = "off"
    AUTO = "auto"
    MEASURED = "measured"


class InkConvention(StrEnum):
    """How CMYK samples encode ink amount."""

    AMOUNT = "amount"
    INVERTED = "inverted"


class JpegPixelFormat(StrEnum):
    """Interleaved pixel layouts accepted by the JPEG encoder."""

    GRAY = "gray"
    RGB = "rgb"
    YCBCR = "ycbcr"
    CMYK = "cmyk"
    YCCK = "ycck"
    EXT_RGB = "ext_rgb"
    EXT_RGBX = "ext_rgbx"
    EXT_BGR = "ext_bgr"
    EXT_BGRX = "ext_bgrx"
    EXT_XBGR = "ext_xbgr"
    EXT_XRGB = "ext_xrgb"
    EXT_RGBA = "ext_rgba"
    EXT_BGRA = "ext_bgra"
    EXT_ABGR = "ext_abgr"
    EXT_ARGB = "ext_argb"
    GRAY16 = "gray16"
    RGB16 = "rgb16"
    RGBA16 = "rgba16"
    GRAY_F32 = "gray_f32"
    RGB_F32 = "rgb_f32"
    RGBA_F32 = "rgba_f32"


class ChromaSubsampling(StrEnum):
    """Chroma subsampling for the JPEG encoder."""

    AUTO = "auto"
    S444 = "444"
    S440 = "440"
    S422 = "422"
    S420 = "420"


class DensityUnit(StrEnum):
    """Unit of the JFIF density fields."""

    ASPECT = "aspect"
    INCH = "inch"
    CM = "cm"


class Jhm17ChromaSubsampling(StrEnum):
    """Chroma subsampling for the jhm17 encoder.

    4:x factors other than 4:2:2 and 4:2:0 are not decodable by every reader.
    """

    AUTO = "auto"
    S444 = "444"
    S440 = "440"
    S422 = "422"
    S420 = "420"
    S411 = "411"
    S410 = "410"


class Jhm17PixelFormat(StrEnum):
    """Interleaved pixel layouts accepted by the jhm17 encoder (all 8-bit)."""

    GRAY = "gray"
    RGB = "rgb"
    RGBA = "rgba"
    BGR = "bgr"
    BGRA = "bgra"
    YCBCR = "ycbcr"
    CMYK = "cmyk"
    CMYK_AS_YCCK = "cmyk_as_ycck"
    YCCK = "ycck"


class Jhm17Polish(StrEnum):
    """Decoder-feedback coefficient polish for the jhm17 encoder."""

    OFF = "off"
    GREEDY = "greedy"
    TRELLIS = "trellis"
    TRELLIS_GREEDY = "trellis_greedy"


class Jhm17Progressive(StrEnum):
    """Progressive scan layout of the jhm17 encoder."""

    OFF = "off"
    STANDARD = "standard"
    OPTIMIZED = "optimized"
    SPECTRAL = "spectral"


class Jhm17QuantizationTable(StrEnum):
    """Quantization table presets shipped by jhm17."""

    DEFAULT = "default"
    FLAT = "flat"
    MS_SSIM = "ms_ssim"
    PSNR_HVS = "psnr_hvs"
    IMAGEMAGICK = "imagemagick"
    KLEIN_SILVERSTEIN_CARNEY = "klein_silverstein_carney"
    DENTAL_XRAYS = "dental_xrays"
    VISUAL_DETECTION_MODEL = "visual_detection_model"
    IMPROVED_DETECTION_MODEL = "improved_detection_model"


class MaroontreePixelFormat(StrEnum):
    """Interleaved pixel layouts accepted by the maroontree AVIF encoder.

    8-bit input is bytes; 10 and 12-bit input is 16-bit samples.
    """

    GRAY = "gray"
    GRAYA = "graya"
    RGB = "rgb"
    RGBA = "rgba"


class MaroontreeCodec(StrEnum):
    """Bitstream written by the maroontree encoder."""

    AV1 = "av1"
    AV2 = "av2"


class MaroontreeChroma(StrEnum):
    """Chroma subsampling of the AV1 image; ignored for gray input."""

    S420 = "420"
    S422 = "422"
    S444 = "444"


class MaroontreeSpeed(StrEnum):
    """Rate-distortion effort of the maroontree mode search."""

    EXTRA_SLOW = "extra_slow"
    SLOW = "slow"
    MEDIUM = "medium"
    FAST = "fast"


class MaroontreeColor(StrEnum):
    """Colour signalling written to the AVIF container."""

    SRGB_YCBCR = "srgb_ycbcr"
    SRGB = "srgb"
    BT709 = "bt709"
    BT2020_PQ = "bt2020_pq"
    UNSPECIFIED = "unspecified"
    NONE = "none"


class LibaomPixelFormat(StrEnum):
    """Interleaved pixel layouts accepted by the libaom AVIF encoder.

    8-bit input is bytes; 10 and 12-bit input is 16-bit samples.
    """

    GRAY = "gray"
    GRAYA = "graya"
    RGB = "rgb"
    RGBA = "rgba"


class LibaomChroma(StrEnum):
    """Chroma subsampling of the AV1 image; ignored for gray input."""

    S420 = "420"
    S422 = "422"
    S444 = "444"


class LibaomTiling(StrEnum):
    """How libaom splits the frame into tiles.

    Tiles help threading but cost compression, because prediction cannot cross their
    edges. "libavif" reproduces what avifenc does by default.
    """

    NONE = "none"
    LIBAVIF = "libavif"
    LIBAOM = "libaom"


class LibaomTune(StrEnum):
    """libaom tuning mode; "iq" and "ssimulacra2" are meant for still images."""

    PSNR = "psnr"
    SSIM = "ssim"
    BUTTERAUGLI = "butteraugli"
    IQ = "iq"
    SSIMULACRA2 = "ssimulacra2"


class LibaomColor(StrEnum):
    """Colour signalling written to the AVIF container.

    "srgb" stores G, B, R planes and needs 4:4:4 colour input.
    """

    SRGB_YCBCR = "srgb_ycbcr"
    SRGB = "srgb"
    BT709 = "bt709"
    BT2020_PQ = "bt2020_pq"


class PngPixelFormat(StrEnum):
    """Interleaved pixel layouts accepted by the PNG encoder."""

    GRAY = "gray"
    GRAYA = "graya"
    RGB = "rgb"
    RGBA = "rgba"
    INDEXED = "indexed"


class PngFilter(StrEnum):
    """Row filter applied before compression."""

    NONE = "none"
    SUB = "sub"
    UP = "up"
    AVG = "avg"
    PAETH = "paeth"
    ADAPTIVE = "adaptive"
    MIN_ENTROPY = "min_entropy"


class PngIntent(StrEnum):
    """Rendering intent of the sRGB chunk."""

    PERCEPTUAL = "perceptual"
    RELATIVE = "relative"
    SATURATION = "saturation"
    ABSOLUTE = "absolute"


class PngColor(StrEnum):
    """cICP colour signalling of a PNG."""

    SRGB = "srgb"
    BT709 = "bt709"
    DISPLAY_P3 = "display_p3"
    BT2020_PQ = "bt2020_pq"
    BT2020_HLG = "bt2020_hlg"


class TiffPixelFormat(StrEnum):
    """Interleaved pixel layouts accepted by the TIFF encoder."""

    GRAY = "gray"
    GRAYA = "graya"
    RGB = "rgb"
    RGBA = "rgba"
    CMYK = "cmyk"


class TiffCompression(StrEnum):
    """Lossless compression of a TIFF."""

    NONE = "none"
    LZW = "lzw"
    DEFLATE = "deflate"
    PACKBITS = "packbits"


class TiffLevel(StrEnum):
    """Deflate effort of a TIFF."""

    FAST = "fast"
    BALANCED = "balanced"
    BEST = "best"


class WebpPixelFormat(StrEnum):
    """Interleaved pixel layouts accepted by the WebP encoder."""

    GRAY = "gray"
    GRAYA = "graya"
    RGB = "rgb"
    RGBA = "rgba"


class WebpPreset(StrEnum):
    """Lossy tuning presets of libwebp."""

    DEFAULT = "default"
    PICTURE = "picture"
    PHOTO = "photo"
    DRAWING = "drawing"
    ICON = "icon"
    TEXT = "text"


class WebpImageHint(StrEnum):
    """Kind of image, for lossless WebP."""

    DEFAULT = "default"
    PICTURE = "picture"
    PHOTO = "photo"
    GRAPH = "graph"


class WebpFilterType(StrEnum):
    """Deblocking filter of lossy WebP."""

    SIMPLE = "simple"
    STRONG = "strong"


class WebpAlphaFiltering(StrEnum):
    """Predictive filter of the WebP alpha plane."""

    NONE = "none"
    FAST = "fast"
    BEST = "best"
