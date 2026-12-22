# Optimizing existing files

lukisan also ships optimizers for files you already have. By default both
preserve decoded pixels and return the original bytes when the rewrite would
be larger. The JPEG optimizer also has an opt-in lossy RGB conversion.

```python
import lukisan

with open("photo.jpg", "rb") as handle:
    optimized = lukisan.optimize_jpeg(handle.read())

with open("scan.png", "rb") as handle:
    optimized = lukisan.optimize_png(handle.read(), level=2)
```

Every entry point takes either an options object or keywords:

```python
options = lukisan.JpegOptimizeOptions(progressive_search=False, progressive_level=1)
lukisan.optimize_jpeg(data, options)
lukisan.optimize_jpeg(data, progressive_level=1)
```

Passing both an options object and keywords is a `TypeError`, and so is an
unknown option name.

## PNG: `optimize_png(data, options=None, **overrides)`

Wraps [oxipng](https://github.com/oxipng/oxipng) and re-compresses the image
chunks without touching the pixel data. `level` applies an oxipng preset
first; every other option left as `None` keeps the preset's value.

| Option | Default | Effect |
| --- | --- | --- |
| `level` | `2` | oxipng preset, 0 (fastest) to 6 (smallest). |
| `filters` | preset | Filter strategies: `none`, `sub`, `up`, `average`, `paeth`, `min_sum`, `entropy`, `bigrams`, `big_entropy`, `brute_force`. |
| `interlace` | preset | Force Adam7 on or off; `None` keeps the source layout. |
| `optimize_alpha` | preset | Allow rewriting fully transparent pixels. |
| `bit_depth_reduction` | preset | Try 16-bit to 8-bit reduction. |
| `color_type_reduction` | preset | Try dropping the alpha or palette channel. |
| `palette_reduction` | preset | Try converting to a palette. |
| `grayscale_reduction` | preset | Try converting to grayscale. |
| `idat_recoding` | preset | Recode the compressed image data. |
| `scale_16` | preset | Forcibly scale 16-bit channels to 8-bit. |
| `strip` | `"none"` | Chunks to drop: `"none"`, `"safe"`, `"all"` or a tuple of chunk names. |
| `deflate` | `"libdeflater"` | Backend: `"libdeflater"` (fast) or `"zopfli"` (smallest). |
| `compression` | preset | libdeflater level, 0 to 12. |
| `zopfli_iterations` | `15` | Zopfli iteration count. |
| `fast_evaluation` | preset | Use the fast filter heuristic instead of trying every filter. |
| `timeout` | none | Seconds before further optimizations are skipped. |
| `max_decompressed_size` | none | Reject inputs whose IDAT would expand past this size. |
| `fix_errors` | preset | Try to repair malformed PNGs. |

An invalid PNG raises `ValueError`.

## JPEG: `optimize_jpeg(data, options=None, **overrides)`

The equivalent of `jpegtran -optimize`, implemented with the jpegli
coefficient transcoder that the encoder already uses:

1. the quantized DCT coefficients and the selected markers are read from the
   source,
2. the coefficients are written back with optimized Huffman tables and a scan
   script chosen by the same search as `progressive_search=True`,
3. markers are copied byte-for-byte.

Because the coefficients are copied instead of re-quantized, decoding the
result yields exactly the same pixels.

| Option | Default | Effect |
| --- | --- | --- |
| `progressive_search` | `True` | Search for the smallest progressive scan script. |
| `progressive_level` | `2` | Layout used when the search is off: 0 sequential, 1 or 2 progressive. |
| `scan_script` | none | Custom `(components, ss, se, ah, al)` list; disables the search. |
| `optimize_huffman` | `True` | Rewrite the Huffman tables. |
| `restart_interval` | `0` | MCU restart interval; 0 disables restart markers. |
| `keep_icc` | `True` | Copy the ICC profile (APP2 `ICC_PROFILE`). |
| `keep_exif` | `True` | Copy the Exif payload (APP1 `Exif`). |
| `keep_xmp` | `True` | Copy the XMP payload (APP1 XMP, extended XMP included). |
| `keep_comments` | `True` | Copy the COM comments. |
| `threads` | none | Worker threads for `progressive_search`; `None` or `0` is auto, `1` is serial. |
| `grayscale` | `False` | Drop chroma losslessly (`jpegtran -grayscale`), keeping only Y. |
| `convert_rgb` | `False` | Decode RGB JPEGs and re-encode them as YCbCr at quality 100 and 4:4:4. |

Notes:

- `scan_script` wins over `progressive_search`: a custom script replaces the
  search, because there is nothing left to choose.
- `grayscale=True` keeps only component 0 (Y) at 1x1 sampling, drops any ICC
  profile when converting from YCbCr (since a colour profile does not match a
  single-channel output), and always returns the grayscale rewrite.
- `convert_rgb=True` accepts RGB JPEGs by decoding and re-encoding them. This
  is lossy and always returns YCbCr even when it is larger than the source.
  It cannot be combined with `grayscale=True`. Other supported inputs are
  optimized without conversion.
- Grayscale and YCbCr files are supported; RGB requires `convert_rgb=True`.
  CMYK/YCCK, 12-bit and
  arithmetic-coded (SOF9/SOF10) files raise `JpegliError`.
- Truncated files, which end before their EOI marker, raise `JpegliError`: the
  rewrite would look intact and hide the missing data.
- A `keep_*` option set to `False` always holds: when the rewrite cannot shrink the
  file, the source comes back without those segments.
- Markers are preserved exactly; the JFIF and Adobe markers are not
  duplicated. RGB conversion replaces JFIF and removes the RGB Adobe marker
  so the result signals YCbCr correctly.

Measured on the test images: a Pillow `quality=90` baseline shrinks by about
8-14% (more at high quality), while lukisan's own progressive output gains
0-0.6% at most. The default optimizer never makes it bigger.

## JPEG: `estimate_jpeg_quality(data)`

Reads the quantization tables of an existing JPEG and reports what produced them,
which tells you whether `optimize_jpeg` is all you need or the file is worth
re-encoding.

`data` may be the file's bytes or a path (`str` or `os.PathLike`). A path is read in
Rust with buffered reads, so only the marker segments in front of the first scan are
loaded and the image data never reaches Python. `bytes` is always treated as file
content; use a `str` or `PathLike` for a path.

```python
import lukisan

estimate = lukisan.estimate_jpeg_quality("photo.jpg")
print(estimate.quality, estimate.table, estimate.distance)
```

- `table` is `"jpegli"` (exact quality and `distance`), a `quant_table` preset
  name such as `"annex_k"` (the quality, no distance; `std_quant` output counts as
  `"annex_k"`), or `"unknown"`. Below about quality 10 the presets clamp to the same
  255s, so the first matching preset is reported.
- `xyb` is `True` for jpegli XYB files, found by their tables or by the embedded XYB ICC
  profile. They show wrong colours in decoders that ignore the profile.
- `"unknown"` covers cameras, Photoshop and `wasserstein_quant` output. Its
  `quality` is only an ImageMagick-style guess from the table sum, so treat it
  as a hint. jpegli XYB files are recognised as `"jpegli"`.
- Only the headers are read, so progressive files work. A file that is not a
  JPEG raises `ValueError`; a path that cannot be read raises the matching `OSError`
  (`FileNotFoundError` for a missing file).

## AVIF and WebP: `estimate_avif_quality(data)`, `estimate_webp_quality(data)`

The same idea for the other two formats. Neither file stores a quality, so the estimate reads
the quantizer the encoder chose from the headers and maps it back.

Both accept bytes or a path. Paths are read in Rust: the AVIF reader seeks to the primary
item and stops at its frame header, and the WebP reader loads only the VP8 first partition,
so the compressed pixels never pass through a Python buffer.

```python
import lukisan

avif = lukisan.estimate_avif_quality("image.avif")
print(avif.quality, avif.quality_range, avif.quantizer, avif.base_q_idx)

webp = lukisan.estimate_webp_quality("image.webp")
print(webp.quality, webp.lossless, webp.quantizer, webp.segments)
```

- AVIF: `base_q_idx` is the AV1 quantizer index and is exact for any encoder. `quantizer` and
  `quality` invert libaom's index table and libavif's quality curve, so they are exact for libaom
  and libavif output and a guess for encoders with their own mapping (SVT-AV1, rav1e).
  `encoder="maroontree"` uses maroontree's own curve instead and is exact for its output.
  101 qualities share 64 quantizers, so `quality_range` is often two wide and `quality` is its middle.
- AVIF `tune` is not stored in the file. libavif has its own curve for `"iq"` (lukisan's default) and
  a linear one for the other tunes, so pass `tune=` when the file was not written with `iq`.
- AVIF grid images, items stored in `idat` and non-uniform tile spacing raise `ValueError`.
- WebP: libwebp spreads its four segments around the quality by `sns_strength`. `quality` is the
  macroblock-weighted mean of them, which comes back within about two points for any
  `sns_strength`. `emulate_jpeg_size` and other encoders use another curve and read differently.
- A lossless WebP has no quantizer: `lossless` is `True` and `quality` is `None`.
- Only headers are read. Data that is not an AVIF or WebP raises `ValueError`; a path
  that cannot be read raises the matching `OSError`.

## When to use which

- New images: use `encode_jpeg` / `encode_jxl` / `encode_jhm17` and the
  `progressive_search` option; the optimizer has nothing left to gain.
- Files from other tools: run `optimize_jpeg` and `optimize_png` as a
  post-pass before archiving.
