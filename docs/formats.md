# Pixel formats

Every encoder takes one flat, interleaved buffer. The `format` option describes how
those samples are laid out; the length is always

    width * height * channels * bytes_per_sample

with no padding, no stride and row-major order. Any other length raises
`ValueError`.

## JPEG XL formats

Channels are ordered R, G, B (and A last) for RGB layouts, or C, M, Y, K for CMYK.

| Format | Channels | Bytes/sample | Notes |
| --- | --- | --- | --- |
| `rgb8` | 3 | 1 | |
| `rgba8` | 4 | 1 | straight alpha, alpha encoded as an extra channel |
| `gray8` | 1 | 1 | |
| `graya8` | 2 | 1 | |
| `rgb10` | 3 | 2 | samples in 0..1023 |
| `rgba10` | 4 | 2 | |
| `gray10` | 1 | 2 | |
| `graya10` | 2 | 2 | |
| `rgb12` | 3 | 2 | samples in 0..4095 |
| `rgba12` | 4 | 2 | |
| `gray12` | 1 | 2 | |
| `graya12` | 2 | 2 | |
| `rgb16` | 3 | 2 | full 16-bit range |
| `rgba16` | 4 | 2 | |
| `gray16` | 1 | 2 | |
| `graya16` | 2 | 2 | |
| `rgb_f32` | 3 | 4 | 0.0..=1.0 |
| `rgba_f32` | 4 | 4 | |
| `gray_f32` | 1 | 4 | |
| `rgb_f16` | 3 | 4 | float32 input, stored as half floats |
| `rgba_f16` | 4 | 4 | float32 input, stored as half floats |
| `gray_f16` | 1 | 4 | float32 input, stored as half floats |
| `cmyk8` | 4 | 1 | requires `icc_profile` |
| `cmyk16` | 4 | 2 | requires `icc_profile` |

There is no float gray-alpha format: jixel has no `graya_f32`/`graya_f16` entry
point, so those two layouts are not exposed.

### Building buffers

```python
import array

import numpy as np

import lukisan

width = height = 16

# 8-bit: bytes is the cheapest (read in place, no copy)
rgb8 = bytes([0] * (width * height * 3))
lukisan.encode_jxl(rgb8, width, height)

# 16-bit: an array with the right typecode
rgb16 = array("H", [0] * (width * height * 3))
lukisan.encode_jxl(rgb16, width, height, format="rgb16")

# float: 0.0..=1.0
rgb_f32 = np.zeros((height, width, 3), dtype=np.float32)
lukisan.encode_jxl(rgb_f32, width, height, format="rgb_f32")
```

A NumPy array of shape `(height, width, channels)` is already contiguous and has
the right length; a `bytes` object only satisfies the 8-bit formats.

## JPEG formats

These mirror libjpeg-turbo's colour spaces, so the same names appear in
`jpegli`'s documentation.

| Format | Channels | Bytes/sample | Notes |
| --- | --- | --- | --- |
| `gray` | 1 | 1 | |
| `rgb` | 3 | 1 | converted to YCbCr unless `rgb=True` |
| `ycbcr` | 3 | 1 | already converted, no colour transform |
| `cmyk` | 4 | 1 | Adobe APP14 written |
| `ycck` | 4 | 1 | Adobe APP14 written |
| `ext_rgb` | 3 | 1 | libjpeg-turbo extended RGB |
| `ext_rgbx` | 4 | 1 | X ignored |
| `ext_bgr` | 3 | 1 | |
| `ext_bgrx` | 4 | 1 | |
| `ext_xbgr` | 4 | 1 | |
| `ext_xrgb` | 4 | 1 | |
| `ext_rgba` | 4 | 1 | alpha ignored |
| `ext_bgra` | 4 | 1 | alpha ignored |
| `ext_abgr` | 4 | 1 | alpha ignored |
| `ext_argb` | 4 | 1 | alpha ignored |
| `gray16` | 1 | 2 | converted to 8 bits |
| `rgb16` | 3 | 2 | |
| `rgba16` | 4 | 2 | alpha ignored |
| `gray_f32` | 1 | 4 | 0.0..=1.0 |
| `rgb_f32` | 3 | 4 | |
| `rgba_f32` | 4 | 4 | alpha ignored |

JPEG output is always 8 bits per sample: 16-bit and float inputs are converted by
jpegli before encoding. Alpha is never encoded, it is simply dropped.

### Building buffers

```python
import array

from PIL import Image

import lukisan

image = Image.open("photo.jpg").convert("RGB")
pixels = image.tobytes()  # rgb
data = lukisan.encode_jpeg(pixels, *image.size, quality=90)

wide = array("H", [32768] * (8 * 8 * 3))  # rgb16, mid grey
data = lukisan.encode_jpeg(wide, 8, 8, format="rgb16", quality=90)
```

## jhm17 formats

The second JPEG encoder takes nine 8-bit layouts. Alpha is ignored, and
`cmyk_as_ycck` converts CMYK to YCCK inside the encoder.

| Format | Channels | Notes |
| --- | --- | --- |
| `gray` | 1 | grayscale |
| `rgb` | 3 | converted to YCbCr |
| `rgba` | 4 | alpha dropped |
| `bgr` | 3 | channel order reversed on input |
| `bgra` | 4 | alpha dropped |
| `ycbcr` | 3 | already converted, no colour transform |
| `cmyk` | 4 | Adobe APP14 written |
| `cmyk_as_ycck` | 4 | converted to YCbCrK |
| `ycck` | 4 | YCbCrK, Adobe APP14 written |

There are no 16-bit or float layouts: jhm17 is byte only, use
`lukisan.encode_jpeg` for those.


## maroontree formats

The AVIF encoder takes four layouts, picked with `format` and `bit_depth`.
8-bit input is bytes; 10 and 12-bit input is 16-bit samples (`array("H")` or
NumPy `uint16`) with values below `2**bit_depth`.

| Format | Channels | Notes |
| --- | --- | --- |
| `gray` | 1 | monochrome |
| `graya` | 2 | monochrome with a separate alpha item |
| `rgb` | 3 | converted to YCbCr |
| `rgba` | 4 | alpha kept as a separate auxiliary item |

The buffer holds `width * height * channels` samples.

## libaom formats

The second AVIF encoder takes the same four layouts as maroontree (`gray`,
`graya`, `rgb`, `rgba`) with `bit_depth` 8, 10 or 12. 8-bit input is bytes;
10 and 12-bit input is 16-bit samples (`array("H")` or NumPy `uint16`) with
values below `2**bit_depth`, and anything larger raises `ValueError`.

## PNG formats

`gray`, `graya`, `rgb`, `rgba` and `indexed`, picked with `format`. Depths up to 8
are bytes, one per sample; `indexed` takes one palette index per pixel and the
1, 2 and 4-bit samples are packed for you. Higher depths are 16-bit samples
(`array("H")` or NumPy `uint16`) with values below `2**bit_depth`: 10, 12 or 16.

## TIFF formats

`gray`, `graya`, `rgb`, `rgba` and `cmyk`, picked with `format`. `bit_depth` 8 is
bytes, 16 is 16-bit samples and 32 is float, unsigned integer or signed integer
samples (`array("f")`, `array("I")` or `array("i")`); the buffer dtype picks
which, and the samples are stored as they are. Signed samples get `SampleFormat=2`,
unsigned `1` and float `3`.

## WebP formats

`gray`, `graya`, `rgb` and `rgba`, 8-bit only. WebP has no gray mode, so gray
input is stored as colour and decodes as RGB or RGBA.

## 10-bit and 12-bit samples

The 10-bit and 12-bit formats still use 16-bit words; the encoder reads the low
bits, so pass values in 0..1023 or 0..4095.

## CMYK

CMYK is an ink space, so the encoder needs to know how to describe it:

- JPEG XL: pass a real ICC profile (`icc_profile=`); an empty or missing profile
  raises `ValueError`. `ink_convention` says whether samples store ink amount
  (default) or its inverse.
- JPEG: CMYK and YCCK write the Adobe APP14 marker so decoders know the transform.
