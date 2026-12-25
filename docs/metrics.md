# Metrics

`lukisan.ssimulacra2` scores how close two decoded RGB or grayscale images are, using the
SSIMULACRA2 metric from [ssimu2-lite](https://github.com/awxkee/ssimu2-lite) - the
same metric jixel tunes for when `arbiter="ssimulacra2"`.

It is encoder agnostic: score JPEG XL output, JPEG output, or anything else you
decoded with libjxl, Pillow or another decoder.

## Score

100 means identical, and anything below is progressively worse:

| Score | Meaning |
| --- | --- |
| 100 | identical |
| ~90 | visually lossless |
| ~70 | high quality |
| ~50 | medium quality |
| < 30 | low quality; very bad images go below zero |

## Signature

```python
lukisan.ssimulacra2(reference, distorted, width, height, *, format="rgb8") -> float
```

| Parameter | Meaning |
| --- | --- |
| `reference` | original image, interleaved RGB or single-channel gray |
| `distorted` | image to score |
| `width`, `height` | dimensions of both images |
| `format` | `rgb8` (default), `rgb16`, `rgb_f32`, `gray8`, `gray16` or `gray_f32` |

Both buffers follow the usual contract: flat, row-major, C contiguous,
`width * height * 3` samples for RGB or `width * height` for gray. `bytes` works
for `rgb8` and `gray8`, while the 16-bit and float formats need an
`array("H")`/`array("f")` or the matching NumPy dtype. The metric
needs at least 8x8 pixels and both images must have the same size; alpha is not
accepted, composite it first.

## Grayscale

For grayscale images pass the single channel directly instead of repeating it:

```python
score = lukisan.ssimulacra2(gray_reference, gray_distorted, width, height, format="gray8")
```

The gray formats use lukisan's own scorer. With equal channels only the luma plane
can differ, so it skips the other two and is roughly 3-4 times faster than the
RGB path. The scale is the same. It also rounds less, so near 100 the score can differ
from the RGB one by a few tenths; use one path consistently when comparing.

## Example

```python
import io

import lukisan
from PIL import Image

pixels = bytes(
    value for y in range(64) for x in range(64) for value in ((x * 4) % 256, (y * 4) % 256, ((x + y) * 2) % 256)
)

for quality in (95, 85, 60, 30):
    encoded = lukisan.encode_jpeg(pixels, 64, 64, quality=quality)
    decoded = Image.open(io.BytesIO(encoded)).convert("RGB").tobytes()
    score = lukisan.ssimulacra2(pixels, decoded, 64, 64)
    print(f"q{quality}: {score:.2f}")
```

The same works for JPEG XL:

```python
for distance in (0.5, 1.0, 2.0):
    encoded = lukisan.encode_jxl(pixels, 64, 64, distance=distance)
    # decode with djxl or any libjxl binding first
    decoded = decode_with_libjxl(encoded)
    print(distance, lukisan.ssimulacra2(pixels, decoded, 64, 64))
```

## Picking a quality target

A common loop is to encode, decode and score, and stop when the score crosses a
threshold:

```python
for distance in (0.5, 1.0, 1.5, 2.0, 3.0):
    encoded = lukisan.encode_jxl(pixels, 64, 64, distance=distance)
    score = lukisan.ssimulacra2(pixels, decode_with_libjxl(encoded), 64, 64)
    if score >= 80.0:
        break
```

The metric is single threaded and dependency free, so it is fine to call it from
a worker thread. It reads read-only buffers in place and copies writable ones,
like the encoders.
