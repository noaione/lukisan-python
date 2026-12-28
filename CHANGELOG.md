# Changelog

All notable changes to this project are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/), and the
project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- **Grayscale `ssimulacra2`:** `format="gray8"`, `"gray16"` and `"gray_f32"` score single-channel
  images directly, roughly 3-4 times faster than repeating the channel into RGB. Rust callers use
  `ssimulacra2_gray`.
- **Sub-byte grayscale PNG packing (`pack_gray`):** `PngOptions(pack_gray=True)` (and
  `PngOptions::with_pack_gray(true)` in Rust) losslessly packs 8-bit `gray` buffers with at most 16
  distinct shades into native 1/2/4-bit grayscale PNG when all shades are exact uniform levels, or a
  luminance-sorted 1/2/4-bit indexed (`PLTE`) PNG otherwise.

### Changed

- **TIFF writer:** TIFF encoding is now written in-tree instead of through `image-tiff`,
  keeping LZW on `weezl` 0.2 so it matches gambaran. Options and decoded pixels are
  unchanged.
- **Crate split:** split into `crates/lukisan` (a pure-Rust library crate with no PyO3
  dependency and an optional `gambaran` feature supporting `Raster`, `Picture`, and
  `ImageInfo`) and `crates/lukisan-python` (a thin PyO3 wrapper). The Python package name,
  wheel distribution name, and `import lukisan` API are unchanged.

### Fixed

- **RGB JPEGs have the right colours:** `encode_jpeg` with `rgb=True`, or with `yuv=False` at quality
  100, no longer writes the JFIF marker, which made decoders read the RGB samples as YCbCr. `jfif=True`
  is ignored for RGB output.
- **JPEG scan search under resource limits:** `progressive_search` and `optimize_jpeg` no longer abort the
  process when a thread cannot be started or memory runs out. Trials without a thread run on the calling
  one, with the same output, and running out of memory raises `JpegliError`.
- **`optimize_jpeg` rejects truncated files:** a JPEG that ends before its EOI marker raises `JpegliError`
  instead of coming back as an intact-looking file with the missing part blanked out.
- **libaom on more than 64 cores:** `threads` is capped at libaom's limit of 64, so the default no longer
  fails with "encoder initialisation failed" on such machines.
- **`optimize_jpeg` always drops what you ask it to:** `keep_exif=False` and the other `keep_*` options now
  hold when the rewrite cannot shrink the file, which used to return the source with its metadata, and
  `keep_xmp=False` also removes extended XMP.

### Build

- **JXL**: Bump `jixel` to 0.6.0
- **JPEG**: Bump `jhm17` to 0.1.2
- **AVIF**: Bump `maroontree` to 0.1.19
- Re-pin `gambaran-dasar`.
- Bump `flate2` to 1.2.0.

## [0.0.8] - 2026-12-17

### Added

- **AVIF `estimate_avif_quality`:** reads the AV1 `base_q_idx` from an AVIF's first frame header and
  returns an `AvifQualityEstimate` with the libaom quantizer and the libavif quality (a range and its
  middle). Exact for libaom and libavif output; other encoders give `base_q_idx` plus a nearest guess.
  `tune` picks the libaom quality curve and `encoder="maroontree"` reads maroontree's own, exactly. `libaom-bridge` exposes `estimate_avif`.
- **WebP `estimate_webp_quality`:** reads a lossy WebP's VP8 frame header and returns a
  `WebpQualityEstimate` with the quality, the base quantizer and the per-segment quantizers; lossless
  files report `lossless` and no quality. `libwebp-bridge` exposes `estimate_webp`.
- **Signed and 32-bit integer samples:** `lukisan.gambaran` accepts gambaran's new `I;16`,
  `I;16S`, `I;32` and `I;32S` modes plus unsigned 32-bit RGB/RGBA. `encode_tiff` writes
  signed samples with `SampleFormat=2` and 32-bit integer samples at their real width,
  reading `int8`/`int16`/`int32`/`uint32` buffers without converting them. Every other
  encoder raises `ValueError` instead of reinterpreting the buffer and points at
  `image.convert()`. `lukisan.encode_tiff` now picks float, unsigned or signed from the
  buffer dtype at `bit_depth` 32.
- **Paths for the quality estimates:** `estimate_jpeg_quality`, `estimate_webp_quality` and
  `estimate_avif_quality` accept a `str` or `os.PathLike` path as `data`. Rust reads the file
  directly: the JPEG reader stops at the first scan, the WebP reader loads only the VP8 first
  partition, and the AVIF reader seeks to the primary item and stops at its frame header, so the
  compressed pixels never pass through a Python buffer. Missing paths raise the matching `OSError`.

## [0.0.7] - 2026-12-10

### Added

- **JPEG `xyb`:** `encode_jpeg(..., xyb=True)` writes jpegli's XYB colour space and embeds the
  XYB ICC profile, byte for byte what `cjpegli --xyb` produces. sRGB 3-channel input only, and
  most decoders (Pillow, browsers) show wrong colours because they ignore the profile.
  `optimize_jpeg(convert_rgb=True)` refuses XYB files instead of converting them as RGB.
- **JPEG `estimate_jpeg_quality`:** reads a JPEG's quantization tables and returns a
  `JpegQualityEstimate` with the quality, the table family (`jpegli`, including XYB, a
  `quant_table` preset or `unknown`) and, for jpegli, the distance. Unknown tables get an
  ImageMagick-style quality guess. `xyb` tells jpegli XYB files apart. `jpegli-bridge` exposes
  `estimate_quality`.
- **JPEG `quant_table`:** `encode_jpeg` accepts base quantisation tables, either one of the
  nine mozjpeg presets by name or a `(luma, chroma)` pair of 64 entries. They replace jpegli's
  tables and are scaled by the distance the way `std_quant` is. Not usable with `std_quant`,
  `wasserstein_quant` or `psnr_target`.
- **JPEG `convert_rgb`:** `optimize_jpeg` can opt into lossy RGB JPEG to
  YCbCr conversion at quality 100 and 4:4:4 before optimizing. The converted
  result may be larger than the original.
- **JPEG `grayscale`:** `jpegli-bridge`'s `OptimizeConfig` and `lukisan`'s `optimize_jpeg` /
  `JpegOptimizeOptions` now accept `grayscale` (default `False`), equivalent to
  `jpegtran -grayscale`: drops chroma losslessly from YCbCr JPEGs while keeping Y at 1x1
  sampling and drops any RGB ICC profile.

### Changed

- **JPEG:** 4:2:0 output (explicit or automatic) now uses jpegli's 4:2:0 quantization tables.
  Before, the sampling factors were set after the tables were built, so 4:2:0 files carried
  4:4:4 tables. Output bytes and sizes change for 4:2:0.
- **JPEG:** `encode_jpeg` now defaults to YCbCr at quality 100. Set `yuv=False`
  to retain jpegli's automatic RGB choice, or `rgb=True` to request RGB.
  The Rust bridge also defaults `yuv` to true; set it to false when enabling `rgb`.
- **PNG:** `lukisan.pillow.encode_png` and `lukisan.gambaran.encode_png` write `P` images
  as indexed PNG, at the smallest depth that holds the palette, instead of RGB or RGBA.
  `lukisan.gambaran.encode_png` used to refuse them.

### Build

- Re-pin `gambaran-dasar` which should remove the extra dependencies pulled.
- **JXL**: Bump `jixel` to 0.5.16

## [0.0.6] - 2026-12-08

### Fixed

- `lukisan.pillow` encoders, including the existing JPEG XL and JPEG ones, keep
  the image's ICC profile and Exif instead of dropping them.
- `lukisan.pillow.encode_jpeg` no longer writes CMYK images as negatives.

### Added

- `lukisan.encode(source, output)` takes gambaran images, Pillow images, shaped
  arrays and raw buffers, for every encoder.
- **Pillow:** `lukisan.pillow` also has PNG, TIFF, WebP and both AVIF encoders.
- **gambaran:** `lukisan.gambaran` saves `gambaran.Image` objects with every encoder.
- **gambaran:** `encode_libaom` and `encode_maroontree` code YUV images without converting them.
- **gambaran:** `encode_webp` does the same for planes in lossy WebP's own layout.
- **PNG:** `encode_png` / `PngOptions` write 8, 10, 12 and 16-bit PNG, plus
  palette and 1, 2 and 4-bit images, with a transparent colour, filter, speed, resolution, colour and text settings.
- **TIFF:** `encode_tiff` / `TiffOptions` write 8-bit, 16-bit and float TIFF, including CMYK, with
  strip size control and automatic BigTIFF.
- **WebP:** `encode_webp` / `WebpOptions` write lossy and lossless WebP through libwebp,
  with its presets and tuning settings.

### Changed

- **Project rename:** renamed the package, crate, and native module from `jixelli` (`_jixelli`) to `lukisan` (`_lukisan`).

### Build

- **JXL**: Bump jixel to 0.5.15

## [0.0.5] - 2026-12-01

### Added

- **JPEG `threads`:** `encode_jpeg` / `JpegOptions` and `optimize_jpeg` / `JpegOptimizeOptions`
  now accept `threads` (`None` or `0` for auto, `1` for serial) to cap worker threads used when
  `progressive_search` evaluates scan scripts in parallel, producing bit-identical output faster
  on multi-core CPUs.

### Build

- **JPEG**: Bump jpegli-redux to 0.2.0 pin.
  This version has way more speed-up for some stuff which should encode faster (around 1.3-1.6x)

## [0.0.4] - 2026-11-30

### Added

- **JPEG `yuv`:** with RGB input, jpegli writes an RGB JPEG (component ids R, G, B) at
  `quality=100` on its own. `yuv=True` keeps YCbCr there, like cjpegli's `--yuv`. It cannot
  be combined with `rgb=True`.

### Changed

- **JPEG XL `progressive`:** it is now the shortcut for cjxl's `-p`: `qprogressive_ac`,
  `progressive_dc`, `group_order="center_first"` and `patches=False`, each of which still
  yields to an explicit value. The old meaning (shift-split AC passes, or the Squeeze
  transform for lossless) is the new `qprogressive_ac` option, so
  `progressive=True` now also writes a progressive DC frame and center-first groups.
- **jpegli:** Re-pin to commit `4f4283de4c8a9fa18069017cf5e0b96a7534d78a`

### Added

- **AVIF encoding (`libaom`):**
  - `quality` follows libavif 1.4.2: its `tune=iq` lookup table by default (60 is
    quantizer 30) and the linear map for other tunes, so the same quality gives
    the same size and score as `avifenc` (within about 1% on one photo).
  - `tiling` picks an automatic tile layout: `none` (default, best compression),
    `libavif` (what avifenc does by default) or `libaom` (libaom's auto tiles).
  - `encode_libaom(...)` and `LibaomOptions` encode through the vendored libaom
    v3.15.3 (`jixelli.__build_info__["libaom"]` reports the version). Colour
    conversion (BT.601, BT.709, BT.2020 or identity, full range) and the AVIF
    container are done in Rust (colour conversion through yuvutils-rs), with alpha, ICC, Exif, orientation and light
    level.
  - 8, 10 and 12-bit input in 4:2:0, 4:2:2 and 4:4:4 with `quality`, `speed`,
    `tune` (default `iq`, as in libavif; also `ssimulacra2`) and the main
    libaom tuning controls.
  - `LibaomError` is raised on encoder failure; unknown options raise
    `TypeError` and out-of-range values raise `ValueError`.
  - Building on x86-64 needs nasm.
- **AVIF encoding (`maroontree`):**
  - `encode_maroontree(...)` and `MaroontreeOptions` write AVIF from gray,
    gray+alpha, RGB and RGBA buffers at 8, 10 or 12 bits, with alpha, ICC,
    Exif, orientation, light level and colour signalling.
  - `codec="av2"` writes an experimental AV2 bitstream; the AV1-only options
    raise `ValueError` with it.
  - `MaroontreeError` is raised on encoder failure; unknown options raise
    `TypeError` and out-of-range values raise `ValueError`.
  - maroontree is pinned to a git revision.
  - Documentation in `docs/options.md`, `docs/formats.md`, `docs/quickstart.md`
    and `docs/how-it-works.md`.

## [0.0.3] - 2026-11-29

### Added

- **Lossless optimizers:**
  - `optimize_png(data, options=None, **overrides)` re-compresses an existing
    PNG with oxipng and returns the original when it cannot shrink. Every
    oxipng knob is available: `level`, `filters`, `interlace`,
    `optimize_alpha`, the four reductions, `idat_recoding`, `scale_16`,
    `strip`, `deflate` (`libdeflater` or `zopfli`), `compression`,
    `zopfli_iterations`, `fast_evaluation`, `timeout`,
    `max_decompressed_size` and `fix_errors`.
  - `optimize_jpeg(data, options=None, **overrides)` is the `jpegtran
    -optimize` equivalent: the quantized coefficients of an existing JPEG are
    rewritten with optimized Huffman tables and the smallest progressive
    script, so the decoded pixels do not change. Options cover
    `progressive_search`, `progressive_level`, `scan_script`,
    `optimize_huffman`, `restart_interval` and per-category marker copying
    (`keep_icc`, `keep_exif`, `keep_xmp`, `keep_comments`). Arithmetic-coded,
    12-bit and CMYK files are rejected.

## [0.0.2] - 2026-11-29

### Added

- **Metrics (`ssimu2-lite`):**
  - `ssimulacra2(reference, distorted, width, height, format=...)` scores two
    decoded RGB images (8-bit, 16-bit, or float) on the same scale `jixel`
    tunes for with `arbiter="ssimulacra2"`.
  - Documentation guide under `docs/metrics.md`.
- **JPEG encoding (`jhm17`):**
  - Pure-Rust JPEG encoder with rate-distortion optimized quantization,
    optional decoder-feedback polish (`greedy`, `trellis`, `trellis_greedy`),
    arithmetic coding (SOF9/SOF10), and standard/optimized/spectral
    progressive layouts.
  - Nine quantization table presets, per-component step tuning, adaptive
    chroma scaling, restart markers, and the usual JPEG marker set (ICC,
    Exif, custom APP segments, DPI).
  - `encode_jhm17(...)` and `Jhm17Options` with measured defaults: quality 90,
    the optimized progressive script, the improved detection model tables
    and RDO on.
  - `jixelli.pillow.encode_jhm17(image, ...)` derives the 8-bit layout from the
    image mode, and `format_from_image(image, jhm17=True)` reports it.
  - Documentation in `docs/options.md`, `docs/formats.md` and
    `docs/how-it-works.md`.
- **JPEG progressive scripts (`jpegli`):**
  - `scan_script` accepts a custom scan list (`(components, ss, se, ah, al)`
    tuples) and validates it before the encoder sees it.
  - `progressive_search` (`bool`, default `False`) runs mozjpeg's progressive
    scan-script search over the quantized DCT coefficients in the C++ bridge
    and keeps the smallest output, preserving identical pixels.

- **The JPEG encoder no longer reads uninitialised jpegli state.**
  jpegli-redux allocates its master struct without a constructor, so
  `chroma_subsampling_set_by_cli` held allocator garbage and
  `jpegli_set_distance` read it as a `bool` (undefined behaviour, caught by
  UBSan). The bridge now initialises the flag, and the quality-100 RGB switch
  resets the sampling factors to 1x1 instead of depending on that garbage
  value.

### Fixed

- **Automatic JPEG chroma subsampling is deterministic again.** jpegli-redux
  reads an uninitialised `chroma_subsampling_set_by_cli` flag, so the auto
  path could pick 4:2:0 or 4:4:4 per call (Windows was failing the pixel
  equality check in the scan-script search test). The bridge now always sets
  the sampling factors itself: 4:2:0 at distance 1.9 and above, 4:4:4 below.

### Changed

- **x86-64 builds use the AVX2 baseline** (Haswell, 2013+) through
  `.cargo/config.toml` (`-C target-feature=+avx2,+bmi1,+bmi2,+popcnt`).
  Wheels and local x86-64 builds therefore require AVX2; `jixel` and
  `ssimu2-lite` still dispatch their SIMD paths at runtime. `fma` stays out of
  the baseline because `jixel` 0.5.14 does not compile with it as a global
  target feature.
- **The `adobe_marker` option is gone.** The bridge now derives the APP14
  marker from the final colour space exactly like jpegli: CMYK, YCCK and
  RGB output write it, YCbCr and grayscale do not. `app_markers` still
  suppresses it because the caller owns the segment list.
- **jhm17 defaults now follow the q90-q100 measurements**: automatic chroma
  subsampling switches at quality 98 (4:2:0 up to q98, 4:4:4 above), and the
  quantization table switches at q98 too (improved detection tables below,
  `psnr_hvs` above, about 10% smaller at the same SSIMULACRA2).

## [0.0.1] - 2026-11-29

Initial release.

### Added

- **JPEG XL encoding (`jixel`):**
  - 24 interleaved pixel layouts: RGB, RGBA, grayscale, and gray-alpha at 8, 10,
    12, and 16 bits, `float32`, and half-float (`f16`), plus 8/16-bit CMYK.
  - Lossy VarDCT, modular lossless, near-lossless, and `encode_fast_lossless`
    modes, with quality specified via `quality` or butteraugli `distance`.
  - All seven `jixel` effort tiers (`ultra_fast` to `extra_slow`), progressive
    encoding, and coding tools (patches, glyph templates, splines, dots,
    ink/vector layers, crop frames, and learned rate modelling).
  - EXIF, XMP, and ICC metadata support with optional Brotli (`brob`) box
    compression, HDR signalling, film grain / photon noise synthesis, and
    ISO 21496-1 HDR gain maps (`jhgm`).
  - Lossless JPEG-to-JPEG XL transcoding (`transcode_jpeg_lossless`) with
    optional byte-exact reconstruction data.
- **JPEG encoding (`jpegli-redux`):**
  - 21 input layouts matching `libjpeg-turbo` colour spaces at 8-bit, 16-bit,
    and `float32` (alpha channels are accepted and dropped).
  - Rate control by libjpeg `quality`, butteraugli `distance`, `target_size` in
    bytes, or `psnr_target` search.
  - Chroma subsampling (`444`, `440`, `422`, `420`, or `auto`), high-quality RGB
    output, progressive scan levels, Huffman optimization, adaptive quantization,
    sharp YUV, Wasserstein quantization, and Annex K tables.
  - ICC profiles, CICP transfer function detection, custom `APPn` segments,
    DPI/density units, restart intervals, and JFIF/Adobe markers.
- **Python package & Pillow integration:**
  - Dict-based native extension (`jixelli._jixelli`) paired with a typed Python
    layer (`JxlOptions`, `JpegOptions`, `FastLosslessOptions`, `TranscodeOptions`,
    `GainMap`, `GainMapMetadata`, `StrEnum` choices, structured `EncodeError`
    subclasses, and `.pyi` stubs).
  - Optional `jixelli[pillow]` extra (`jixelli.pillow`) that infers pixel
    formats from `PIL.Image.Image` modes while keeping Pillow and NumPy imports
    lazy.
  - Zero-copy reads on read-only buffers (`bytes`, read-only NumPy arrays),
    single-copy handling for writable buffers, and GIL release during encoding
    for safe multithreading.
- **Wheels, documentation & CI:**
  - Prebuilt wheels (`cp312-abi3`, `cp314-cp314t`, `cp315-abi3.abi3t`) for
    Linux (`manylinux_2_28` and `musllinux_1_2`), macOS `arm64`, and Windows
    `x64`.
  - README and documentation guides under `docs/` (`quickstart`, `options`,
    `formats`, `metadata`, `how-it-works`, `releasing`).
  - Pytest suite (with optional `djxl` round-trip verification), `ruff` and
    `pyrefly` checks, and GitHub Actions CI and release workflows.

### Notes

- `jfif` defaults to `True`, unlike `cjpegli` which only writes the JFIF marker
  when requested.
- JPEG XYB (`cjpegli --xyb`) is not supported because `jpegli-redux` never
  writes the XYB ICC profile.
- No source distribution (`sdist`) is published because the vendored encoders
  live in git submodules.
