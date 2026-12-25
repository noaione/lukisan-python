# How it works

The package is two encoders, two languages, one Python module.

## Repository layout

    crates/
      jpegli-bridge/          Rust wrapper around the vendored jpegli
        build.rs              CMake for jpegli/highway, cc for the bridge
        ffi/bridge.h          the C ABI (plain structs only)
        ffi/bridge.cc         all libjpeg-specific logic
        src/                  safe Rust API, config, errors
      libaom-bridge/          C bridge, colour conversion, AVIF writer
      libwebp-bridge/         safe libwebp wrapper
      lukisan/                pure-Rust encoding library (no pyo3)
        src/
          jxl/                jixel-specific: formats, config, gain maps, ...
          jpegli/             jpegli-specific: formats, config, encode, optimize
          jhm17/              jhm17-specific: formats, config, encode
          maroontree/         AVIF-specific: config, encode
          libaom/             libaom AVIF: config, encode, estimate
          png/                PNG encoding
          tiff/               TIFF encoding
          webp/               WebP encoding and estimate
          error.rs            unified Error and Result
          pixels.rs           SampleType and Pixels slice wrapper
          yuv.rs              YuvDescriptor and validation
          gambaran.rs         optional gambaran_dasar Raster/Picture adapter
          optimize.rs         oxipng PNG optimizer and JPEG re-exports
          metrics.rs          ssimulacra2 over decoded RGB or gray
      lukisan-python/         thin pyo3 extension exposing the `lukisan` Python package
        src/                  dict/buffer parsing delegating to `lukisan`
        src-maturin/lukisan/  the Python package (dataclasses, enums, stubs)
        tests/                pytest suite, decodes with djxl when available
    third_party/jpegli-redux  git submodule (with its own submodules)
    third_party/libaom        git submodule (AV1 encoder, pinned to v3.15.3)
    scripts/                  release tooling
    docs/                     this documentation

## JPEG XL: jixel

`jixel` is pure Rust, so the JPEG XL side is a direct call:

1. `src/jxl/formats.rs` maps a format name to jixel's image type: 8/10/12/16-bit
   integer, float, half float, CMYK.
2. `src/jxl/config.rs` parses the option dict into a `jixel::EncodeConfig`. The
   config starts from `EncodeConfig::default()`, the speed tier is applied first and
   explicit fields afterwards, so naming a speed never re-enables a field you set.
3. `src/jxl/encode.rs` reads the pixels and calls the matching jixel entry point
   (`encode_image_with_alpha_16bit` and friends), producing a `Vec<u8>` that becomes
   `bytes`.

Brotli metadata is not vendored twice: `src/jxl/brotli.rs` implements jixel's
`BrotliCompression` trait with the `brotli` crate, and jixel calls back into it when
`brotli_metadata=True`.

## JPEG: jpegli-redux through a C bridge

jpegli speaks libjpeg: a `jpeg_compress_struct`, function calls, and errors delivered
through a longjmp handler. Keeping that in C++ keeps the Rust side small and safe.

```text
Python -> Rust (pyo3) -> jpegli-bridge (Rust) -> bridge.cc (C++) -> jpegli-static (C++)
```

- `crates/jpegli-bridge/build.rs` runs CMake on the submodule with the
  `JPEGLI_ENABLE_*` options: static libraries, tests off, SkCMS off, hardware targets
  on. It produces `jpegli-static` and `hwy`, links them statically and compiles
  `ffi/bridge.cc` with C++20.
- `ffi/bridge.cc` mirrors libjxl's own reference CLI encoder: create the compressor,
  set defaults, map our options, write markers, encode rows, finish. The error manager
  catches every jpegli longjmp and turns it into an error code plus a message, so a
  bad input never unwinds into Rust.
- Only plain C structs cross the boundary (`lukisan_jpeg_config`,
  `lukisan_jpeg_result`); the Rust side mirrors them with `#[repr(C)]` and validates
  everything before the call.


## JPEG: jhm17 in pure Rust

`jhm17` is a Rust JPEG encoder with rate-distortion optimized quantization,
so it needs no C bridge: the options are applied to an `Encoder` builder and the
encode writes into a `Vec<u8>` with the GIL released.

- `crates/lukisan/src/jhm17/` holds the formats, the options and the entry
  point, next to the jpegli binding.
- The `polish` feature pulls `ssimu2-lite` and `cvvdp-lite`, the same metric
  crates `jixel` already uses, and decodes its own output to judge coefficient
  moves.
- Input is 8-bit only and the dimensions are 16-bit, so at most 65535 pixels per
  side, one less than the 65500 limit the jpegli bridge enforces.

jpegli-redux has one rough edge: it allocates its compressor master structure without
running a constructor, so `chroma_subsampling_set_by_cli` is uninitialised and jpegli's
"4:2:0 at medium quality" heuristic randomly does nothing. The bridge applies that
documented rule itself, which makes automatic subsampling deterministic.

## AVIF: maroontree in pure Rust

`maroontree` is a Rust AV1 still-image encoder that also writes the AVIF
container, so there is no C bridge and no muxer here.

- `crates/lukisan/src/maroontree/` holds the config and the entry point.
- It is a git dependency pinned to one commit in the workspace `Cargo.toml`;
  bump the `rev` deliberately because the API changes between commits.
- `codec="av2"` calls the same entry points through `maroontree::av2_image`;
  the macro in `config.rs` expands one dispatch table for both modules.
- The encoder wants planar input in G, B, R (then A) order, so the interleaved
  buffer is split once inside the encode, after the GIL is released.

## AVIF: libaom

`crates/libaom-bridge` builds libaom with CMake (encoder only: no decoder,
tools, tests or examples, position-independent, static) and wraps it with a
small C bridge (`ffi/bridge.c`). libaom has no AVIF container and no colour
conversion, so both live in Rust:

- `csc.rs` converts the interleaved RGB(A) or gray(A) buffer straight into
  planar YCbCr (BT.601, BT.709 or BT.2020, full range) through yuvutils-rs
  (`yuv`), which is SIMD on x86-64 and arm64. On a 12 MP image it measured 19x
  faster than a scalar fixed-point loop at 8-bit and 5x at 10-bit, within one
  level of it. The identity matrix, gray and the alpha plane are plain copies
  done in `csc.rs`.
- `quality` becomes a libaom quantizer the way libavif does it: its own lookup table for `tune=iq` (the default) and
  a linear map for other tunes. Alpha is always tuned for psnr.
- libaom codes the planes as one all-intra frame with a constant quantizer;
  alpha is a second, monochrome encode.
- `isobmff.rs` writes the AVIF boxes (`ftyp`, `meta` with `iloc`, `iinf`,
  `iref`, `iprp`, then `mdat`) from the HEIF and AVIF specs, including `colr`
  (nclx or ICC), `irot`/`imir`, `clli`, Exif and the alpha auxiliary item. The
  `av1C` level and tier are read from the sequence header libaom emits.
- The AV1 profile follows from the sampling and depth (0 for 4:2:0, 1 for
  4:4:4, 2 for 4:2:2 and 12-bit), so the bridge picks it.
- libaom drops its packet queue at the start of each encode call, so the bridge
  collects the frame after the encode and again after the flush.
- x86-64 builds pass `ENABLE_NASM=ON` so libaom builds its assembly kernels,
  which means nasm has to be installed there.

## Rust layers in `crates/lukisan` and `crates/lukisan-python`

`crates/lukisan` holds all pure-Rust encoder options, validation, encoding,
optimization, metrics, quality estimation, and the optional `gambaran` adapter
(`#![forbid(unsafe_code)]`, zero PyO3 dependency). `crates/lukisan-python` is a
thin PyO3 layer that maps Python buffers and option dicts into `lukisan` calls.

| File | Role |
| --- | --- |
| `lib.rs` | the `#[pymodule]` entry point, registers the JXL, JPEG, metric, error and version items |
| `buffer.rs` | `with_u8`/`with_u16`/`with_f32`: length, contiguity and dtype checks, then the encode |
| `options.rs` | dict accessors, unknown-option detection, choice tables |
| `errors.rs` | `EncodeError`, `JxlEncodeError`, `JpegliError`, `Jhm17Error`, `MaroontreeError`, `LibaomError` |
| `sample.rs` | sample type enum |
| `jxl/` | formats, config, encode, gain maps, Brotli, transcoding, fast lossless |
| `jpegli/` | jpegli formats, config and the C bridge encode |
| `jhm17/` | jhm17 formats, config and encode |
| `maroontree/` | AVIF config and encode |
| `libaom/` | libaom AVIF config and encode |
| `metrics.rs` | `ssimulacra2` over two decoded RGB or gray buffers |
| `jpegli/` | formats, config, encode, version |

Everything the native module accepts is a dict plus explicit width and height. That
keeps the C boundary to plain data and makes the option surface table-driven.

## Python layer in `src-maturin/lukisan`

- `jxl.py` and `jpeg.py` hold the keyword-only dataclasses, enums and the
  `encode` wrappers.
- `_util.native` converts a dataclass to a plain dict field by field. It never uses
  `dataclasses.asdict`, which deep-copies values and would duplicate pixel buffers,
  ICC profiles and gain maps.
- `enums.py` defines `StrEnum` values; the Rust side accepts the string form, so the
  enums are only a typing convenience.
- `pillow.py` maps image modes to formats and imports Pillow and NumPy lazily
  through cached getters; the package `__getattr__` exposes the module without
  importing it.
- `_lukisan.pyi` and `py.typed` ship type information.

## Optimizers

Two lossless post-processors live next to the encoders:

- `src/optimize.rs` wraps oxipng with `default-features = false` and the
  `parallel`/`zopfli` features, so PNGs are re-compressed without the CLI
  dependency and without touching the pixel data.
- `jpegli/optimize.rs` calls `jpegli_bridge::optimize_jpeg`, which reads the
  quantized coefficients and markers of an existing file, copies them into a
  fresh jpegli compressor with optimized Huffman tables and the smallest
  progressive script from the scan search, and returns the smaller of the two
  files. Arithmetic-coded and 12-bit JPEGs are rejected because jpegli's
  decoder does not read them.

## Buffers, GIL and threads

The buffer protocol is used with two paths:

- read-only buffers (`bytes`, and NumPy arrays that are not writable) are read in
  place: the slice pointer is valid for the duration of the call, so nothing is
  copied, and the GIL is released for the encode;
- writable buffers (`bytearray`, writable NumPy arrays) are copied once into a Rust
  `Vec` before the GIL is released, because the caller could otherwise mutate them
  while the encoder reads.

Encodes are independent: there is no global encoder state in either wrapper, so
concurrent calls from threads are safe, and the free-threaded wheels run them truly
in parallel. `num_threads` is separate: it is handed to the encoder itself.

## Wheels

pyo3 is built with `abi3-py312` and `abi3t-py315`, which yields three flavours:

| Interpreter used to build | Wheel tag | Loads on |
| --- | --- | --- |
| CPython 3.12+ (GIL) | `cp312-abi3` | CPython 3.12 and newer, GIL builds |
| free-threaded 3.14 | `cp314-cp314t` | free-threaded 3.14 only |
| free-threaded 3.15 | `cp315-abi3.abi3t` | CPython 3.15+, GIL and free-threaded |

The release workflow builds all three for manylinux_2_28, musllinux_1_2, macOS arm64
and Windows x64, installs every wheel into a clean environment, runs the pytest
suite against it, and only then publishes. No sdist is produced: the encoder
sources live in a git submodule that a source distribution would not carry.

## Build and test

```bash
git submodule update --init --recursive
cd crates/lukisan-python
VIRTUAL_ENV="$PWD/../../.venv" \
  uv run --no-project --python "$PWD/../../.venv" maturin develop
uv run --no-project --python ../../.venv python -m pytest -q
```

The pytest suite never requires libjxl: tests that decode their own output are
skipped when `djxl` is not on `PATH`. `cargo test -p jpegli-bridge` runs the
bridge crate's own Rust-side checks.

Quality gates used by CI: `cargo fmt`, `cargo clippy -D warnings`, `ruff check`,
`ruff format --check` and `pyrefly check`.
