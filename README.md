# lukisan

![rust powered](https://img.shields.io/badge/_-rust_powered-%23F74C00?logo=rust&labelColor=%23000)
![python minimum](https://img.shields.io/python/required-version-toml?tomlFilePath=https%3A%2F%2Fraw.githubusercontent.com%2Fnoaione%2Flukisan-python%2Frefs%2Fheads%2Fmaster%2Fcrates%2Flukisan%2Fpyproject.toml)
![version](https://img.shields.io/endpoint?url=https%3A%2F%2Fpypi.serik.at%2Fapi%2Fbadges%2Fversion%2Flukisan)
[![License](https://img.shields.io/github/license/noaione/lukisan-python)](https://github.com/noaione/lukisan-python/blob/master/LICENSE)
[![CI](https://github.com/noaione/lukisan-python/actions/workflows/ci.yml/badge.svg)](https://github.com/noaione/lukisan-python/actions/workflows/ci.yml)

Encode **JPEG XL**, **JPEG**, **AVIF**, **PNG**, **TIFF**, and **WebP** images
directly from Python pixel buffers — fast, deterministic, and self-contained.

`lukisan` wraps eight still-image encoders, lossless PNG/JPEG optimizers, and
SSIMULACRA2 scoring in a single typed Python package:

| Format | Encoder | Upstream |
| --- | --- | --- |
| JPEG XL (`.jxl`) | [jixel](https://github.com/awxkee/jixel) | Pure-Rust JPEG XL encoder |
| JPEG (`.jpg`) | [jpegli-redux](https://github.com/Galaxy4594/jpegli-redux) | Maintained C++ fork of Google's jpegli |
| JPEG (`.jpg`) | [jhm17](https://github.com/awxkee/jhm17) | Pure-Rust JPEG encoder with RDO |
| AVIF (`.avif`) | [maroontree](https://github.com/awxkee/maroontree) | Pure-Rust AV1 (and experimental AV2) still-image encoder |
| AVIF (`.avif`) | [libaom](https://aomedia.googlesource.com/aom) | Reference AV1 encoder, with Rust colour conversion and AVIF container |
| PNG (`.png`) | [image-png](https://github.com/image-rs/image-png) | Pure-Rust PNG writer on `zlib-rs` |
| TIFF (`.tif`) | in-tree | Pure-Rust TIFF writer on `weezl` and `zlib-rs` |
| WebP (`.webp`) | [libwebp](https://chromium.googlesource.com/webm/libwebp) | Google's reference WebP encoder |

Everything is **encoding only**: you pass an interleaved pixel buffer, a
`gambaran.Image`, or a Pillow `Image` and get `bytes` back. If you need
decoding, pair it with [gambaran](https://github.com/noaione/gambaran-python),
Pillow, `libjxl`, or any decoder you already use.

> **serik.at image toolkit**
>
> part of the `serik.at image toolkit`:
> - [gambaran](https://github.com/noaione/gambaran-python) — image decoding, conversion, resizing, colour management, and HDR mapping
> - [goresan](https://github.com/noaione/goresan-python) — manga page analysis, filtering, and optional Vulkan acceleration
> - [pemulih-gambar-rt](https://github.com/noaione/pemulih-gambar-rt) — upscaling and restoration inference with CUDA/HIP/Metal/Vulkan backends
> - [cetak-buku](https://github.com/noaione/cetak-buku) — EPUB pages to images, for manga and novels
> - [lukisan](https://github.com/noaione/lukisan-python) *(this project)* — still-image encoding, optimization, and SSIMULACRA2 scoring
> - [prasasti-gambar](https://github.com/noaione/prasasti-gambar) — (*experimental*) exiftool-like image metadata reader and writer in pure Rust

## Installation

`lukisan` is published on the [serik.at package index](https://pypi.serik.at/simple/):

```bash
pip install --index-url https://pypi.serik.at/simple/ lukisan
```

To encode `PIL.Image.Image` objects directly without converting pixel buffers by
hand, install the `pillow` extra (which pulls in Pillow and NumPy):

```bash
pip install --index-url https://pypi.serik.at/simple/ "lukisan[pillow]"
```

**Supported environments:**
- **Python:** CPython 3.12+ (including free-threaded 3.14t and 3.15+)
- **Platforms:** Linux `x86_64` (glibc and musl), macOS `arm64`, and Windows `x64`

## Quickstart

### With raw buffers or NumPy

Pass any contiguous row-major buffer (`bytes`, `bytearray`, `memoryview`,
`array.array`, or a NumPy `ndarray`) along with `width` and `height`:

```python
from pathlib import Path
import lukisan

width, height = 64, 64
# Interleaved 8-bit RGB, row-major, no padding
pixels = bytes([128, 64, 32] * (width * height))

# JPEG XL (lossy via quality or distance, and modular lossless)
Path("out.jxl").write_bytes(lukisan.encode_jxl(pixels, width, height, quality=90))
Path("lossless.jxl").write_bytes(lukisan.encode_jxl(pixels, width, height, lossless=True))

# JPEG (jpegli with 4:2:0 subsampling, or pure-Rust jhm17 with RDO/polish)
Path("jpegli.jpg").write_bytes(lukisan.encode_jpeg(pixels, width, height, quality=85, chroma_subsampling="420"))
Path("jhm17.jpg").write_bytes(lukisan.encode_jhm17(pixels, width, height, quality=90, polish="trellis_greedy"))

# AVIF (maroontree or reference libaom; tune defaults to "iq" for libaom)
Path("maroontree.avif").write_bytes(lukisan.encode_maroontree(pixels, width, height, quality=60))
Path("libaom.avif").write_bytes(lukisan.encode_libaom(pixels, width, height, quality=60, speed=6))

# PNG, TIFF, and WebP
Path("out.png").write_bytes(lukisan.encode_png(pixels, width, height, compression=9))
Path("out.tif").write_bytes(lukisan.encode_tiff(pixels, width, height, compression="deflate"))
Path("out.webp").write_bytes(lukisan.encode_webp(pixels, width, height, quality=85))
```

For `encode_jxl` and `encode_jpeg`, specify either `quality=` (libjpeg-style) or
`distance=` (butteraugli distance, where lower means higher fidelity) — never
both.

### With `gambaran`

`lukisan.gambaran` encodes `gambaran.Image` objects across all eight encoders,
borrowing the pixels without copying and carrying over `icc_profile`, `exif`,
and wide-gamut/HDR colour tags automatically. `encode_libaom` and
`encode_maroontree` also encode `YUV` and `YUVA` planes directly without RGB
conversion:

```python
from pathlib import Path
import gambaran
import lukisan

image = gambaran.open("photo.avif")
Path("photo.jxl").write_bytes(lukisan.gambaran.encode_jxl(image.convert("RGB"), distance=1.0))
Path("photo-reencoded.avif").write_bytes(lukisan.gambaran.encode_libaom(image, quality=60))
```

Importing `lukisan` or `lukisan.gambaran` never imports `gambaran` itself.
`encode_tiff` keeps signed and 32-bit integer samples as they are; the other
encoders raise `ValueError` instead of reinterpreting them and point at
`image.convert()`.

### With Pillow

With `lukisan[pillow]`, `lukisan.pillow` infers the pixel format from the
`PIL.Image.Image` mode for JPEG XL and both JPEG encoders:

```python
from pathlib import Path
from PIL import Image
import lukisan

image = Image.open("photo.png").convert("RGB")

Path("photo.jxl").write_bytes(lukisan.pillow.encode_jxl(image, distance=1.0))
Path("photo.jpg").write_bytes(lukisan.pillow.encode_jpeg(image, quality=90))
Path("photo-jhm17.jpg").write_bytes(lukisan.pillow.encode_jhm17(image, quality=90))
```

Importing `lukisan` never imports Pillow or NumPy until you access
`lukisan.pillow`.

### Reusable options and JPEG transcoding

Every entry point accepts either keyword arguments or a reusable dataclass
(`JxlOptions`, `JpegOptions`, `Jhm17Options`, `MaroontreeOptions`,
`LibaomOptions`, `PngOptions`, `TiffOptions`, `WebpOptions`,
`FastLosslessOptions`, `TranscodeOptions`):

```python
import lukisan

opts = lukisan.JxlOptions(distance=1.0, speed=lukisan.Speed.SLOW, progressive=True)
jxl_bytes = lukisan.encode_jxl(pixels, width, height, options=opts)

# Losslessly recompress an existing JPEG into JPEG XL (reversible back to identical JPEG)
jpeg_bytes = lukisan.encode_jpeg(pixels, width, height, quality=90)
transcoded = lukisan.transcode_jpeg_lossless(jpeg_bytes, jpeg_reconstruction=True)
```

## Features

### JPEG XL (`jixel`)

- **Wide format support:** 24 interleaved layouts — RGB, RGBA, grayscale, and
  gray-alpha at 8, 10, 12, and 16 bits, `float32`, and half-float (`f16`), plus
  8/16-bit CMYK.
- **Lossy & lossless modes:** VarDCT lossy, modular lossless, near-lossless,
  and `encode_fast_lossless`.
- **Coding & effort controls:** All seven `jixel` speed tiers (`ultra_fast` to
  `extra_slow`), progressive passes, patches, glyph templates, splines, dots,
  ink/vector layers, and learned rate modelling.
- **Metadata & HDR:** EXIF, XMP, and ICC profiles (with optional Brotli
  `brob` box compression), PQ/HLG HDR signalling, film grain / photon noise
  synthesis, and ISO 21496-1 HDR gain maps (`jhgm`).
- **JPEG transcoding:** Lossless JPEG-to-JXL transcoding with optional
  byte-exact reconstruction data.

### JPEG (`jpegli-redux`)

- **Flexible inputs:** 21 input layouts matching `libjpeg-turbo` colour spaces
  at 8-bit, 16-bit, and `float32` (JPEG output is always 8-bit; alpha channels
  are dropped).
- **Rate control:** Aim for a libjpeg `quality`, a butteraugli `distance`, a
  `target_size` in bytes, or a `psnr_target`.
- **Compression tuning:** `444`, `440`, `422`, `420`, or automatic chroma
  subsampling; progressive scan levels; mozjpeg `progressive_search` with
  configurable worker `threads`; sharp YUV; adaptive quantization; Wasserstein
  quantization; and standard Annex K tables.
- **Markers & profiles:** ICC profiles, CICP transfer function detection, DPI
  and density units, restart intervals, JFIF/Adobe markers, and custom `APPn`
  segments.

### JPEG (`jhm17`)

- **Pure-Rust encoder:** No C bridge; 8-bit interleaved input in nine layouts
  (RGB, RGBA, BGR, BGRA, grayscale, YCbCr, CMYK, CMYK-as-YCCK, YCbCrK).
- **Rate-distortion tuning:** Rate-distortion optimized quantization (on by
  default), a choice of nine quantization tables, per-component step tuning,
  deadzone, and adaptive chroma scaling.
- **Entropy and scans:** Optimized Huffman tables, arithmetic coding
  (SOF9/SOF10), sequential or standard/optimized/spectral progressive layouts,
  and restart markers.
- **Coefficient polish:** Optional decoder-feedback polish judged by
  SSIMULACRA2 and ColorVideoVDP for smaller files, at a large time cost.

### AVIF (`maroontree` & `libaom`)

- **Shared buffer contract:** Both encoders take 8-bit, 10-bit, and 12-bit
  interleaved `gray`, `graya`, `rgb`, and `rgba` buffers (plus zero-copy `YUV`
  and `YUVA` planes through `lukisan.gambaran`), with `420`, `422`, and `444`
  chroma subsampling.
- **Pure-Rust `maroontree`:** Supports AV1 and experimental AV2 bitstreams,
  four speed tiers (`extra_slow` to `fast`), variance boost, dark AQ, CDEF,
  Wiener restoration, quantization matrices, and screen-content tools.
- **Reference `libaom`:** Uses Rust colour conversion (`yuvutils-rs`) and AVIF
  container muxing alongside vendored `libaom` v3.15.3, matching `libavif`'s
  `tune="iq"` quality curve by default, plus `tune="ssimulacra2"` and
  automatic tiling (`none`, `libavif`, `libaom`).
- **Alpha & metadata:** Auxiliary alpha item with separate `alpha_quality`,
  ICC profiles, EXIF, container orientation, CICP colour signalling, and HDR
  content light levels.

### PNG (`image-png`)

- **Bit depths & palettes:** 8, 10, 12, and 16-bit `gray`, `graya`, `rgb`, and
  `rgba` (10/12-bit images write 16-bit PNG with an `sBIT` chunk), plus 1/2/4-bit
  `gray` and 1/2/4/8-bit `indexed` palette images.
- **Speed & filtering:** `zlib-rs` deflate (`compression` 0..9) or `ultra_fast`
  `fdeflate`, with row filters (`adaptive`, `min_entropy`, `paeth`, etc.).
- **Chunks & metadata:** Single-colour transparency (`tRNS`), DPI (`pHYs`),
  gamma (`gAMA`), chromaticities (`cHRM`), `sRGB` intent, `cICP`, ICC, EXIF,
  and uncompressed or compressed text chunks.

### TIFF

- **Sample depths:** unsigned and signed 8/16-bit and 32-bit `uint32`,
  `int32` or `float32` across `gray`, `graya`, `rgb`, `rgba`, and `cmyk`;
  the buffer dtype selects the sample format.
- **Compression & layout:** `deflate` (with `fast`/`balanced`/`best` effort),
  `lzw`, `packbits`, or `none`; horizontal differencing `predictor`; and
  configurable `rows_per_strip`.
- **Large images & metadata:** Automatic BigTIFF switching above 2.5 GiB of
  raw pixel data, DPI, ICC profiles, and XMP packets.

### WebP (`libwebp`)

- **Lossy & lossless:** 8-bit `gray`, `graya`, `rgb`, and `rgba` via Google's
  reference `libwebp`, with presets (`photo`, `picture`, `drawing`, `icon`,
  `text`), `lossless_level`, and `near_lossless`.
- **Quality & rate control:** `quality`, `target_size`, `target_psnr`,
  `sharp_yuv`, deblocking filter tuning, and alpha plane quality/filtering.
- **Metadata:** ICC profiles, EXIF, and XMP packets.

### Optimizers

- **`optimize_png(data, options=None, **overrides)`:** Losslessly recompresses
  an existing PNG with [oxipng](https://github.com/oxipng/oxipng). Exposes
  `level`, `filters`, `interlace`, the four reductions, `strip`, `deflate`
  (`libdeflater`/`zopfli`), `compression`, `timeout`, and more. Never returns a
  larger file.
- **`optimize_jpeg(data, options=None, **overrides)`:** The
  `jpegtran -optimize` equivalent built on the jpegli coefficient transcoder:
  optimized Huffman tables and progressive scan search, with per-category marker
  copying (`keep_icc`, `keep_exif`, `keep_xmp`, `keep_comments`),
  `restart_interval`, `progressive_level`, and custom `scan_script`. Opt in to
  lossy RGB-to-YCbCr conversion with `convert_rgb=True`.
- **`estimate_jpeg_quality(data)`:** Reads a JPEG's quantization tables and
  returns the quality (and jpegli distance) that produced them; tables from other
  tools come back as `"unknown"` with a guessed quality. Pass a path instead of
  bytes to have Rust read only the header segments. `estimate_webp_quality` and
  `estimate_avif_quality` take paths the same way.
- Both take an options object (`PngOptimizeOptions` / `JpegOptimizeOptions`)
  or keyword arguments, like the encoders.

See [docs/optimize.md](https://github.com/noaione/lukisan-python/blob/master/docs/optimize.md).

### Python ergonomics

- **Zero-copy & GIL-free:** Read-only buffers (`bytes`, read-only NumPy arrays,
  `gambaran.Image`) are read in place without copying; writable buffers are
  copied once. The GIL is released during encoding, scaling across threads and
  free-threaded Python.
- **Deterministic:** Identical inputs and options always produce byte-for-byte
  identical output.
- **Typed API:** Frozen dataclasses, `StrEnum` choices, structured exceptions
  (`EncodeError` and per-encoder subclasses such as `JxlEncodeError`,
  `JpegliError`, `Jhm17Error`, `MaroontreeError`, `LibaomError`, `PngError`,
  `TiffError`, `WebpError`), and complete `.pyi` stubs.

## Metrics

`lukisan.ssimulacra2` scores two decoded RGB or grayscale images with
[SSIMULACRA2](https://github.com/awxkee/ssimu2-lite) — the same metric `jixel`
tunes for when `arbiter="ssimulacra2"`. It is encoder agnostic, so it scores
any decoded image regardless of format:

```python
import lukisan

score = lukisan.ssimulacra2(reference, distorted, width, height)  # rgb8
score = lukisan.ssimulacra2(ref16, dist16, width, height, format="rgb16")  # or rgb_f32
score = lukisan.ssimulacra2(gray_ref, gray_dist, width, height, format="gray8")  # or gray16, gray_f32
```

100 is identical, ~90 visually lossless, ~70 high quality. Both images need
the same size, at least 8x8 pixels, and three interleaved channels or one gray
channel (composite alpha first).

## Options at a glance

| Option | Encoder | Default | What it does |
| --- | --- | --- | --- |
| `quality` | JXL, jpegli, jhm17, AVIF, WebP | Varies | Quality scale (mutually exclusive with `distance` on JXL/jpegli) |
| `distance` | JXL, jpegli | `1.0` (JXL) | Butteraugli distance; lower means higher fidelity |
| `lossless` | JXL, WebP | `False` | Lossless encoding |
| `speed` | JXL, maroontree, libaom | `"fast"` / `"slow"` / `6` | Speed/compression effort tier |
| `chroma_subsampling` | jpegli, jhm17 | `"auto"` | `444`, `440`, `422`, `420`, or automatic |
| `chroma` | maroontree, libaom | `"420"` | AVIF chroma subsampling (`420`, `422`, `444`) |
| `progressive_level` | jpegli | `2` | `0` for sequential baseline, `1` or `2` for progressive scans |
| `progressive_search` | jpegli | `False` | Run mozjpeg's scan-script search on quantized DCT coefficients |
| `rdo` | jhm17 | `True` | Rate-distortion optimized quantization |
| `polish` | jhm17 | `"off"` | Decoder-feedback polish (`greedy`/`trellis`/`trellis_greedy`) |
| `compression` | PNG, TIFF | `6` (PNG) / `"deflate"` (TIFF) | Deflate level (PNG) or compression algorithm (TIFF) |
| `grain` | JXL | `"off"` | Film grain synthesis (`off`, `auto`, or `measured`) |
| `brotli_metadata` | JXL | `False` | Compress EXIF/XMP boxes with Brotli (`brob`) |

See [docs/options.md](https://github.com/noaione/lukisan-python/blob/master/docs/options.md)
for the complete option reference.

## Documentation

| Guide | What's inside |
| --- | --- |
| [Quickstart](https://github.com/noaione/lukisan-python/blob/master/docs/quickstart.md) | Installation, the buffer contract, `gambaran` & Pillow integration, error handling, and threading |
| [Options](https://github.com/noaione/lukisan-python/blob/master/docs/options.md) | Every option across all eight encoders with types, defaults, and CLI equivalents |
| [Pixel formats](https://github.com/noaione/lukisan-python/blob/master/docs/formats.md) | All supported layouts across every encoder and buffer sizing |
| [Metadata & HDR](https://github.com/noaione/lukisan-python/blob/master/docs/metadata.md) | EXIF, XMP, ICC, Brotli boxes, HDR signalling, and gain maps |
| [Optimizers](https://github.com/noaione/lukisan-python/blob/master/docs/optimize.md) | Lossless PNG (`oxipng`) and JPEG (`jpegli`) optimization |
| [Metrics](https://github.com/noaione/lukisan-python/blob/master/docs/metrics.md) | SSIMULACRA2 scoring of decoded images |
| [How it works](https://github.com/noaione/lukisan-python/blob/master/docs/how-it-works.md) | Crate architecture, native bridges, GIL handling, and wheel flavours |
| [Releasing](https://github.com/noaione/lukisan-python/blob/master/docs/releasing.md) | CI workflows, index configuration, and release checklist |

## Good to know

- **Encoding only:** Decoding is out of scope; use `gambaran`, Pillow,
  `libjxl` (`djxl`), or another decoder.
- **JPEG XYB is niche:** `xyb=True` writes the same files as `cjpegli --xyb`,
  but most decoders (Pillow, browsers) ignore its ICC profile and show wrong
  colours. Only jpegli's decoder and XYB-aware colour management get it right.
- **No float gray-alpha:** `jixel` has no `graya_f32` or `graya_f16` entry
  points.
- **8-bit JPEG output:** JPEG output is always 8 bits per sample; 16-bit and
  float inputs are converted internally by `jpegli`.
- **CMYK requirements:** CMYK JPEG XL requires an `icc_profile`; CMYK/YCCK
  JPEG always writes an Adobe APP14 marker by default.
- **`jfif=True` by default:** Unlike `cjpegli`, JPEG output includes the JFIF
  APP0 marker by default unless disabled (`jfif=False`) or replaced with
  `app_markers`.
- **Wheels only (no sdist):** `jpegli-redux` (and its nested submodules) and
  `libaom` live in git submodules, so only prebuilt wheels are published.
- **x86-64 requires AVX2:** x86-64 wheels and local x86-64 builds target the
  AVX2 baseline (Haswell, 2013+), configured in `.cargo/config.toml`. The
  SIMD paths in `jixel` and `ssimu2-lite` still dispatch at runtime; drop the
  flags to build for older CPUs.
- **libaom needs nasm on x86-64:** Vendored `libaom` assembles its x86
  kernels with `nasm` (arm64 needs nothing). Install it before building from
  source on x86-64 Linux or Windows.
- **jhm17 is 8-bit only:** The pure-Rust JPEG encoder takes byte buffers and
  dimensions up to 65535; use `encode_jpeg` for 16-bit and float input.
- **Arithmetic JPEG is picky:** `arithmetic_coding=True` produces valid
  SOF9/SOF10 files that `djpeg` and ImageMagick read, but Pillow's bundled
  decoder fails once the image no longer fits its read buffer.
- **Polish is slow:** `polish` decodes the image inside the encoder to judge
  coefficient moves, around 6-9 seconds per megapixel versus milliseconds.
- **WebP limits:** `encode_webp` is 8-bit only and capped at 16383 pixels per
  side; WebP has no gray mode, so gray input is stored as colour.
- **Integration scope:** `lukisan.gambaran` supports all eight encoders
  (including zero-copy YUV for AVIF); `lukisan.pillow` covers `encode_jxl`,
  `encode_jpeg`, and `encode_jhm17`.

## Building from source

**Prerequisites:** CMake 3.20+, a C++20 compiler, Rust 1.95+, and Python 3.12+; `nasm` on x86-64.

```bash
git clone --recurse-submodules https://github.com/noaione/lukisan-python
cd lukisan-python

# If you cloned without --recurse-submodules, pull jpegli-redux, highway, lcms, libjpeg-turbo, and libaom:
git submodule update --init --recursive

uv venv .venv --python 3.12
uv pip install --python .venv maturin pytest numpy pillow

cd crates/lukisan-python
VIRTUAL_ENV="$PWD/../../.venv" \
  uv run --no-project --python "$PWD/../../.venv" maturin develop
uv run --no-project --python ../../.venv python -m pytest -q
```

The first build compiles Highway, `jpegli-redux`, and `libaom` via CMake, so
expect it to take a few minutes.

### Using from Rust

The pure-Rust `lukisan` crate (`crates/lukisan`, no PyO3 dependency, `#![forbid(unsafe_code)]`)
can be used directly with interleaved pixel slices or (with the default `gambaran` feature)
`gambaran_dasar` `Raster` / `Picture` values:

```rust
use lukisan::{jxl, png};

let rgb = vec![128u8; 16 * 16 * 3];
let png_bytes = png::encode(&rgb, 16, 16, &png::PngOptions::default())?;
let jxl_bytes = jxl::encode(&rgb, 16, 16, &jxl::JxlOptions::default().with_distance(1.5))?;
```

Code formatting and checks use `cargo fmt` and `cargo clippy` for Rust,
`.clang-format` for C/C++, and `ruff` + `pyrefly` for Python (configured in
`crates/lukisan-python/pyproject.toml`).

## License

`lukisan` is licensed under **MPL-2.0** (see `LICENSE`). Third-party licenses
for the bundled libraries are collected in `licenses/` (and inside every
wheel's `.dist-info/licenses/` directory):

- `jixel`, `jhm17`, `maroontree`, `yuv` (`yuvutils-rs`), `ssimu2-lite`, `cvvdp-lite`, `msssim-lite`: **BSD-3-Clause OR Apache-2.0**
- `libaom`: **BSD-2-Clause** with the AOM patent license (see `licenses/libaom.txt`)
- `jpegli-redux`: **BSD-3-Clause** (see `licenses/jpegli-redux.txt`)
- `highway`: **Apache-2.0 OR BSD-3-Clause** (see `licenses/highway.txt`)
- `libjpeg-turbo`: **IJG / Modified BSD-3-Clause** (this software is based in part on the work of the Independent JPEG Group)
- `brotli`: **BSD-3-Clause OR MIT** (see `licenses/brotli.txt`)
- `png` (`image-png`): **MIT OR Apache-2.0** (see `licenses/image-png.txt`)
- `libwebp`: **BSD-3-Clause** with a patent grant (see `licenses/libwebp.txt`), built through `libwebp-sys` (**MIT**)
- `oxipng`: **MIT**
- `gambaran-dasar`: **MPL-2.0**
