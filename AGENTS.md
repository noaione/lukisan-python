# agents

## project

`lukisan` is the Python front end for eight encoders:

- `jixel` (pure Rust) writes JPEG XL.
- `jpegli-redux` (a C++ maintained fork of Google jpegli) writes JPEG.
- `jhm17` (pure Rust) writes JPEG with rate-distortion optimized quantization.
- `maroontree` (pure Rust, a git dependency pinned to one commit) writes AVIF.
- `libaom` (C, vendored) writes AVIF; colour conversion and the AVIF container
  are done in Rust in `crates/libaom-bridge`.
- `png` (pure Rust, `zlib-rs` backend) writes PNG.
- `tiff` (pure Rust) writes TIFF.
- `libwebp` (C, built by `libwebp-sys`) writes WebP; the safe wrapper is
  `crates/libwebp-bridge`.

everything is encoding only. the input is an interleaved pixel buffer through the
buffer protocol, the output is `bytes`. decoding belongs to the caller (libjxl,
pillow, anything else).

- rust workspace: `crates/jpegli-bridge` (C++ bridge and CMake build),
  `crates/libaom-bridge` (C bridge, CMake build, colour conversion and the
  AVIF writer), `crates/libwebp-bridge` (safe libwebp wrapper),
  `crates/lukisan` (pure-Rust encoding library, `#![forbid(unsafe_code)]`,
  optional `gambaran` feature), and `crates/lukisan-python` (thin pyo3 module
  exposing the `lukisan` Python package).
- python distribution: `lukisan`, sources in `crates/lukisan-python/src-maturin/lukisan`.
- vendored encoder: `third_party/jpegli-redux` as a git submodule with its own
  submodules (highway, lcms, libjpeg-turbo), and `third_party/libaom` (v3.15.3).
- python 3.12 or newer. the module is stable-ABI (`abi3-py312`) plus a
  free-threaded `abi3t-py315` build, so a wheel is version independent.

## rules i was given

these are direct instructions from the maintainer. follow them literally.

- **commit as you go, never push.** commit your own work without asking, one
  topic per commit, but leave pushing to the maintainer. do not run
  `git push`; they review and push.
- **no conventional commits.** the subject is `stuff: changed thing` or
  `stuff/specific: changed thing`, lowercase words, no type prefixes like `feat:`.
  no body unless the change needs an explanation.
- **no co-author.** no need for that, just commit as usual.
- **split by encoder.** jxl specific code goes in `crates/lukisan/src/jxl/`, jpegli
  specific code in `crates/lukisan/src/jpegli/`, jhm17 specific code in
  `crates/lukisan/src/jhm17/`, maroontree in `crates/lukisan/src/maroontree/`,
  libaom in `crates/lukisan/src/libaom/`,
  png in `crates/lukisan/src/png/`,
  tiff in `crates/lukisan/src/tiff/`,
  webp in `crates/lukisan/src/webp/`. shared helpers (error, pixels, yuv, metrics, optimize, gambaran)
  live directly in `crates/lukisan/src/`. thin pyo3 dict/buffer wrappers mirror
  the same per-encoder split under `crates/lukisan-python/src/`.
- **format with the project tools.** clang-format for C/C++ (`.clang-format` at the
  root, `third_party/*` ignored), `cargo fmt --all` for Rust, `ruff check` and
  `ruff format` for Python, `pyrefly` for types. install them into `.venv` at the
  repository root instead of using global installs.
- **optional groups are extras.** `pillow` is a `[project.optional-dependencies]` extra, not a dev
  dependency group. keep new optional features that way.
- **pillow must stay lazy.** importing `lukisan` or `lukisan.pillow` must never import
  PIL or NumPy. import them inside functions, through the cached getters.
- **deliberate defaults.** the `jfif=True` default and the absence of an sdist are on
  purpose; ask before changing them.
- **licences.** this project is MPL-2.0. the bridge approach mirrors the
  `simple-jpegli-enc` crate in `../npdf`, but that crate is GPL-3.0: reuse the
  idea, never the code, and keep the bundled encoders' own licences intact.

## source layout

- `crates/jpegli-bridge/build.rs`: CMake configuration for jpegli/highway with the
  `JPEGLI_ENABLE_*` options, static linking, and the `cc` build of
  `ffi/bridge.cc` with C++20. the sanitizer features (`asan`, `lsan`, `tsan`,
  `ubsan`) switch the CMake build flags.
- `crates/jpegli-bridge/ffi/bridge.h`: the C ABI. plain structs and C enums only.
- `crates/jpegli-bridge/ffi/bridge.cc`: every libjpeg detail. it mirrors
  `lib/extras/enc/jpegli.cc` from libjxl: create, defaults, distance or quality,
  markers, ICC, rows, finish. errors go through a `setjmp` error manager and come back as
  a code plus a message. nothing throws across the boundary.
- `crates/jpegli-bridge/src/`: the safe Rust side. `ffi.rs` mirrors the C structs
  with `#[repr(C)]`, `config.rs` validates and drives the encode.
- `crates/lukisan/src/lib.rs`: pure-Rust library root (`#![forbid(unsafe_code)]`, zero pyo3),
  re-exports errors, pixels, yuv, encoders, optimizers, metrics, and estimators.
- `crates/lukisan/src/gambaran.rs`: optional `gambaran` feature (`gambaran-dasar` without
  `python` feature) wrapping `Raster`, `Picture`, and `ImageInfo` across all eight encoders.
- `crates/lukisan-python/src/lib.rs`: the `#[pymodule]`, registers the thin pyo3 wrappers
  for jxl, jpegli, jhm17, maroontree, libaom, png, tiff, webp, metrics, errors, and version items.
- `crates/lukisan-python/src/gambaran.rs`: reads a `gambaran.Image` through
  `gambaran-dasar` (`features = ["python"]`); the python side is `lukisan/gambaran.py`.
- `crates/lukisan/src/metrics.rs`: `ssimulacra2` over decoded RGB via
  `ssimu2-lite`; encoder agnostic. `metrics/gray.rs` is our own single-channel
  scorer (Y plane only) and must stay on the same scale.
- `crates/lukisan/src/optimize.rs`: `optimize_png` through oxipng (workspace
  dependency, no CLI features); returns the original bytes when it cannot
  shrink the file.
- `crates/lukisan/src/jpegli/optimize.rs`: `optimize_jpeg` through
  `jpegli_bridge::optimize_jpeg` (coefficient transcode + scan search).
- `.cargo/config.toml`: per-target `rustflags`. x86-64 builds use the AVX2
  baseline (see the pitfalls).
- `crates/lukisan-python/src/buffer.rs`: `with_u8`/`with_u16`/`with_f32`. checks length,
  contiguity and dtype, then runs the encode outside the GIL. read-only buffers are
  read in place, writable ones are copied once.
- `crates/lukisan-python/src/options.rs`: dict accessors, unknown-key detection and choice
  tables. every option name lives in `*_KEYS` in the matching `config.rs`.
- `crates/lukisan/src/jxl/`, `crates/lukisan/src/jpegli/`, `crates/lukisan/src/jhm17/`, etc.:
  options, validated encoders, encode, and the jxl-only extras (gain maps, brotli, transcoding,
  fast lossless).
- `crates/lukisan-python/src-maturin/lukisan/`: the python package. dataclasses in
  `jxl.py`/`jpeg.py`, enums in `enums.py`, exceptions re-exported in `errors.py`,
  lazy helpers in `_util.py`, the pillow facade in `pillow.py`, the native stub in
  `_lukisan.pyi`.

## python conventions

- every module starts with `from __future__ import annotations` (ruff enforces it).
- typing-only imports go under `if TYPE_CHECKING:`. annotate cross-module types with
  quoted strings, for example `def encode_jxl(image: "Image.Image", ...)`. this keeps the
  module importable when the dependency is missing.
- import optional dependencies lazily and cache the import:

  ```python
  @functools.lru_cache(maxsize=1)
  def get_pillow() -> Any:
      try:
          from PIL import Image
      except ImportError as exc:
          raise ImportError("Pillow is required ... lukisan[pillow]") from exc
      return Image
  ```

- convert option dataclasses with `lukisan._util.native`, never with
  `dataclasses.asdict`: asdict deep-copies and would duplicate pixel buffers, ICC
  profiles and gain maps.
- expose lazy modules through `__getattr__` with `importlib.import_module`, not
  `from lukisan import x`. the latter recurses through the import machinery and blows
  the stack.
- enums subclass `StrEnum`. the native layer accepts the string, so enums are only a
  typing convenience.
- errors: `TypeError` for unknown options or wrong types, `ValueError` for ranges and
  buffer mismatches, `JxlEncodeError`/`JpegliError` for encoder failures. keep that
  split.
- public functions take `options: XxxOptions | None = None, **overrides`; passing both
  is a `TypeError`.

## rust conventions

- no `unsafe` outside `crates/jpegli-bridge/src/ffi.rs`, `crates/libwebp-bridge` and the small bindings that read
  buffers. keep the FFI structs field-for-field identical to `ffi/bridge.h`.
- fix clippy findings instead of allowing them. `cargo clippy -- -D warnings` must stay
  clean on linux, macos and windows.
- options parse from a `PyDict` and reject unknown keys before anything else runs.
  `None` means "leave the encoder default", which is why a speed tier is applied
  before explicit fields in `jxl/config.rs`.
- keep the encoder calls deterministic: same input and options, same bytes. no
  uninitialised state, no ambient time or randomness.

## c++ conventions

- clang-format with `.clang-format`; never reformat `third_party/` (submodule,
  excluded by `.clang-format-ignore`).
- `bridge.cc` must not throw, must not use C++ exceptions across the ABI, and must
  always fill `result.error_message` on failure.
- the automatic subsampling in `apply_auto_subsampling` is a workaround, not a
  mistake: jpegli-redux allocates its master struct without a constructor, so
  `chroma_subsampling_set_by_cli` is uninitialised and the upstream 4:2:0
  heuristic becomes random. the bridge now writes that flag through
  `encode_internal.h` before `jpegli_set_distance` and still sets the factors
  itself; do not remove either, and keep the 1x1 reset for RGB output (the
  quality-100 heuristic switches the colours space after the factors are
  chosen).

## testing

```console
cd crates/lukisan-python
../../.venv/bin/python -m pytest -q
```

- tests live in `crates/lukisan-python/tests`. shared image builders, jpeg marker parsing
  and the `djxl` helper are in `tests/helpers.py`.
- anything that decodes our output uses libjxl's `djxl` and is marked with
  `@requires_djxl`, so the suite passes without it.
- tests must not depend on ordering or on previous encodes. jpegli's state lives in
  the compressor, not in globals, and the suite has to hold that true.
- add a regression test for every bug you fix. the pillow `__getattr__` recursion and
  the nondeterministic subsampling were both found by running the examples.
- rust side: `cargo test -p lukisan -p jpegli-bridge -p libaom-bridge` (plus
  `cargo test -p lukisan --no-default-features`), and the pytest suite for the python surface.

## docs

- `README.md` is for users: what the package is, install, quickstart, limits,
  building from source.
- `docs/` holds the guides: `quickstart.md`, `options.md`, `formats.md`,
  `metadata.md`, `metrics.md`, `optimize.md`, `how-it-works.md`, `releasing.md`.
- `docs/options.md` must list every key in `JXL_KEYS` and `JPEG_KEYS`. when you add
  an option, add the row, the dataclass field and, if it changes output, a changelog line.
- verify code from the docs by running it. the examples are part of the contract.
- update `CHANGELOG.md` for anything a user can see: a new option, a default, an
  error message or wheel content. internal refactors do not need an entry.
- writing style: lowercase headings, direct sentences, list items end with a full
  stop or nothing, and comments explain why.

## ci and releasing

- `.github/workflows/rust-tests.yml` is the reusable matrix: fmt, clippy and bridge
  tests on linux, macos and windows.
- `.github/workflows/ci.yml` adds ruff and pyrefly, then builds the extension and runs
  pytest on all three platforms.
- `.github/workflows/release.yml` builds wheels for manylinux_2_28, musllinux_1_2,
  macos arm64 and windows x64 for three interpreters (3.12, 3.14t, 3.15), installs each
  wheel in a clean environment and runs the suite before publishing.
- wheels only, no sdist: the encoder sources are a submodule that a source
  distribution would not carry.
- the private index has two URLs and they are not interchangeable: uploads go to
  `https://pypi.serik.at/legacy`, installs use `https://pypi.serik.at/simple/`. publishing
  needs `PYPI_REPOSITORY_URL`, `PYPI_INDEX_URL`, the `PYPI_PASSWORD` secret and the
  `pypi` environment.
- a tag `vX.Y.Z` must match the workspace version in `Cargo.toml` and have a
  `## [X.Y.Z]` section in `CHANGELOG.md`, or the preflight job stops the release.
- the release body is generated by `scripts/create_changelog.py`. test it with
  `VERSION=refs/tags/vX.Y.Z python scripts/create_changelog.py --dry-run`.

## pitfalls

- `bytes` is only valid for 8-bit formats. 16-bit needs `array("H")` or a NumPy
  `uint16` array, float needs `array("f")` or `float32`. the buffer format code is
  part of the check, not just the length.
- `rgb_f16`/`rgba_f16`/`gray_f16` take float32 input and store half floats.
  there is no `graya_f32`/`graya_f16` because jixel has no such entry point.
- the jxl output is a bare codestream (`FF 0A`) unless metadata, a gain map or a wide
  bit depth path needs the container (`00 00 00 0C JXL `). both are valid files.
- the user edits files while you work (workflows, pyproject, gitignore). re-read a file
  right before editing it and never revert their changes.
- the sandbox may block uv's default cache. set `UV_CACHE_DIR` inside the workspace
  when a command fails on cache permissions.
- x86-64 builds get the AVX2 baseline from `.cargo/config.toml`
  (`-C target-feature=+avx2,+bmi1,+bmi2,+popcnt`). that makes the wheels
  AVX2-only. aarch64 needs nothing because NEON is its baseline. the SIMD
  kernels in `jixel` and `ssimu2-lite` still dispatch at runtime.
- never add `+fma` to the x86-64 rustflags: jixel 0.5.14's
  `#[cfg(target_feature = "fma")]` branch calls the fma intrinsics outside an
  unsafe block, so a global `+fma` fails to compile with E0133 on linux and
  windows (it only builds on arm64 hosts, which is why local mac builds hide
  it). drop it from the flags, not the dependency.
- metrics: both images need the same size, at least 8x8, and three channels or one gray channel.
  `ssimulacra2` returns 100 for identical images; never clip or round it before
  comparing thresholds.
- jhm17 takes 8-bit buffers only and dimensions up to 65535; its `quality` is
  a different scale from jpegli's (q90 sits near jpegli q92). arithmetic JPEG
  is opt-in because Pillow's bundled decoder fails on larger arithmetic images,
  and `polish` costs 6-9 seconds per megapixel.
- the JPEG optimizer copies quantized coefficients and markers, so it is
  lossless by construction; never re-encode from pixels there. arithmetic
  (SOF9/SOF10) and 12-bit JPEGs cannot be read by jpegli's decoder and must
  stay unsupported; the optimizer never returns a larger file than it got.
- jpegli `xyb=True` is `cjpegli --xyb` re-implemented in the bridge: the row transform is
  `lib/extras/xyb_transform.cc`, compiled by `build.rs` because it is not in `jpegli-static`,
  and the 720-byte XYB ICC profile is a constant in `ffi/xyb_icc.h` (identical for every
  image). `crates/jpegli-bridge/tests/data/xyb_*.jpg` come from a real `cjpegli` build of the
  submodule and the tests demand identical bytes; regenerate them if the submodule moves.
  `optimize_jpeg` must keep refusing to convert XYB as if it were RGB.
- jhm17 defaults were measured on the sandbox photograph with `ssimulacra2`
  and `butteraugli_main`: quality 90, optimized progressive script, improved
  detection model tables, RDO on. re-measure before changing them.
