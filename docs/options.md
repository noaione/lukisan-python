# Options

Every entry point accepts keyword options or a prebuilt dataclass:

```python
import lukisan

data = lukisan.encode_jxl(pixels, width, height, distance=1.0, speed="slow")
data = lukisan.encode_jxl(pixels, width, height, lukisan.JxlOptions(distance=1.0, speed="slow"))
```

Passing both raises `TypeError`. Unknown names raise `TypeError` listing the
accepted ones. Values of the wrong type raise `TypeError`, out-of-range values raise
`ValueError`.

Most options default to `None`, which means "leave the encoder default alone". That
is deliberate: jixel's speed tiers enable or disable coding tools, so a hard-coded
default here would silently override the tier.

Enumerated options accept the enum member or its string value, for example
`speed=lukisan.Speed.SLOW` or `speed="slow"`.

## JPEG XL: quality and output

```python
lukisan.JxlOptions(
    format="rgb8",
    distance=1.0,  # or quality=90, never both
    lossless=False,
    near_lossless=0,
    speed=None,  # jixel's default: the "fast" tier
    num_threads=None,
    alpha_distance=None,
    fill_invisible=None,
)
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `format` | str | `"rgb8"` | input layout, see [formats.md](formats.md) |
| `quality` | float | none | libjpeg-style quality, `(0, 100]`; mapped onto a distance by the encoder |
| `distance` | float | `1.0` | butteraugli distance, finite and > 0, lower is better |
| `lossless` | bool | `False` | modular lossless; distance is irrelevant |
| `near_lossless` | int | `0` | allowed code-value error for lossless encodes |
| `speed` | str | `"fast"` | `ultra_fast`, `fastest`, `fast`, `medium`, `medium_slow`, `slow`, `extra_slow` |
| `num_threads` | int | encoder default | worker threads, at least 1 |
| `alpha_distance` | float | none | distance for the alpha channel, 0..=25 (0 keeps alpha lossless) |
| `fill_invisible` | bool | none | smooth colours under fully transparent pixels before lossy coding |

`quality` and `distance` are mutually exclusive. With neither, distance 1.0 is used.
`lukisan.quality_to_distance(quality)` exposes the same mapping the JPEG encoder
uses, if you want to compare the two.

### Effort tiers

| Tier | Rough cjxl effort | Character |
| --- | --- | --- |
| `ultra_fast` | e1 | one pass, no tools |
| `fastest` | e2 | fast VarDCT |
| `fast` | e3-e4 | jixel's default |
| `medium` | e5 | more analysis |
| `medium_slow` | e6 | slower analysis |
| `slow` | e7-e8 | near-best |
| `extra_slow` | e9-e10 | exhaustive |

## JPEG XL: progressive encoding

```python
lukisan.JxlOptions(
    progressive=True,  # the cjxl -p shortcut, see below
)

# or the pieces one by one
lukisan.JxlOptions(
    qprogressive_ac=True,
    progressive_passes=3,
    progressive_shifts=[2, 1, 0],
    progressive_dc=True,
    progressive_dc_levels=2,
    group_order="center_first",
)
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `progressive` | bool | `False` | the cjxl `-p` shortcut: turns on `qprogressive_ac` and `progressive_dc`, sets `group_order="center_first"` and `patches=False`; any of those you set yourself keeps its value |
| `qprogressive_ac` | bool | none | split the lossy AC data into coefficient-shift passes (two by default) or, for lossless, use the progressive Squeeze transform; `True` is what `progressive=True` meant before it became the shortcut |
| `progressive_passes` | int | none | 1..=4 passes |
| `progressive_shifts` | list[int] | none | 1..=4 shifts in 0..=3, last one must be 0 |
| `progressive_dc` | bool | none | code the lossy DC image as its own squeezed frame |
| `progressive_dc_levels` | int | none | cap the DC frame to its N finest squeeze levels |
| `group_order` | str | none | `scanline`, `center_first`, `diagonals` |

`progressive_passes` and `progressive_shifts` cannot be used together. They shape the AC passes, so they only matter
with `qprogressive_ac` (or `progressive`, which turns it on).

The AC split here is by coefficient bit shifts, the same idea as cjxl's `--qprogressive_ac`. cjxl's own `-p` uses its
frequency-split `--progressive_ac` instead, which jixel does not have, so `progressive=True` is the closest equivalent
of `-p`, not the same bitstream.
Progressive files are larger but render a usable image earlier; it has no effect on
the final quality.

## JPEG XL: coding tools

These are the tools that make jixel interesting on synthetic content (screenshots,
line art, diagrams). `None` keeps whatever the speed tier chose.

| Option | Type | Notes |
| --- | --- | --- |
| `patches` | bool | repeated-content patch dictionary |
| `patch_epf` | bool | fit the edge-preserving filter together with glyph patches |
| `glyph_templates` | bool | glyph templates for text |
| `splines` | bool | thin curvilinear structures (experimental) |
| `edge_splines` | bool | coherent edge splines (experimental) |
| `dots` | bool | isolated bright/dark dots (experimental) |
| `ink_layer` | bool | palette plus coverage ink layer for line art (experimental) |
| `vector_layers` | bool | flat-colour vector layers (experimental) |
| `crop_frames` | bool | crop frames over a VarDCT base (experimental) |
| `upsampling` | bool | nearest-neighbour decoding of integer-upscaled content |
| `function_fields` | bool | function-like extra-channel coding |
| `function_fields_portable` | bool | restrict function fields to older decoder syntax |
| `learned_rate` | bool | price transform candidates from coefficient statistics |
| `lossy_modular` | str | `off`, `auto` (race both) or `force` (modular lossy) |
| `modular_vertical_first` | bool | start the shared Squeeze pyramid vertically |
| `decoding_speed` | str | `fastest`, `fast` or `slow`; lossless density/speed trade-off |

Lossless encoding is always modular; `lossy_modular` only applies to lossy encodes.

## JPEG XL: colour and pixel interpretation

```python
lukisan.JxlOptions(
    color_space="display_p3",
    white_point="d65",
    primaries="bt2020",
    transfer_function="hlg",
    rendering_intent="perceptual",
    icc_profile=profile_bytes,
    coding_transform="xyb",
    arbiter="ssimulacra2",
)
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `color_space` | str | none | preset: `srgb`, `srgb_linear`, `display_p3`, `bt2020_pq`, `bt2020_hlg` |
| `white_point` | str | none | `d65`, `custom`, `e`, `dci` |
| `primaries` | str | none | `bt709`, `bt2020`, `xyz`, ... (13 values) |
| `transfer_function` | str | none | `linear`, `srgb`, `smpte2084`, `hlg`, ... (18 values) |
| `rendering_intent` | str | none | `perceptual`, `relative`, `saturation`, `absolute` |
| `icc_profile` | bytes | none | source profile, embedded in the codestream |
| `ink_convention` | str | none | `amount` or `inverted`, for CMYK input |
| `coding_transform` | str | none | `xyb`, `ycbcr` or `rgb` |
| `arbiter` | str | none | `ssimulacra2` or `cvvdp` |

`color_space` sets a complete encoding; the four granular fields override parts of
it. CMYK formats require a non-empty `icc_profile`.

## JPEG XL: metadata, HDR and grain

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `exif` | bytes | none | raw TIFF payload, without the `Exif\0\0` prefix |
| `xmp` | bytes | none | XMP packet |
| `brotli_metadata` | bool | `False` | compress EXIF/XMP into `brob` boxes |
| `brotli_quality` | int | `9` | 0..=11 |
| `brotli_lgwin` | int | `22` | 10..=24 |
| `intensity_target` | float | none | HDR peak display luminance in nits, finite and > 0 |
| `min_nits` | float | none | mastering black level in nits |
| `relative_to_max_display` | bool | none | tone-mapping flag |
| `linear_below` | float | none | tone-mapping `linear_below` value |
| `orientation` | str | none | `normal`, `flip_h`, `rotate_180`, `flip_v`, `transpose`, `rotate_90`, `transverse`, `rotate_270` |
| `grain` | str | `"off"` | `off`, `auto` or `measured` |
| `grain_multiplier` | float | `1.0` | non-negative, used with `measured` |
| `grain_lut` | list[float] | none | exactly 8 values in 0..=1 |
| `photon_noise_iso` | float | none | overrides grain when set, finite and > 0 |
| `gain_map` | GainMap | none | HDR gain map, see below |

`photon_noise_iso` and `grain` are alternatives; photon noise is a synthetic
model, grain takes the strengths from the image.

## HDR gain maps

```python
import lukisan

gain = lukisan.GainMap(
    pixels=gain_map_samples,  # gray8 samples here
    width=width,
    height=height,
    format="gray8",  # gray8/rgb8, 10/12/16-bit variants
    metadata=lukisan.GainMapMetadata(
        max=(1.0, 1.0, 1.0),  # log2 of the largest gain
        gamma=(1.0, 1.0, 1.0),
        alternate_hdr_headroom=2.0,  # log2, the HDR rendition
    ),
    distance=1.0,  # None inherits the primary image's distance
    lossless=False,
    color_space=None,  # encoding of the gain map samples
    alternate_color_space="bt2020_pq",
    alternate_icc_profile=None,
)

data = lukisan.encode_jxl(sdr_pixels, width, height, distance=1.0, gain_map=gain)
```

| `GainMap` field | Type | Default | Notes |
| --- | --- | --- | --- |
| `pixels` | buffer | required | `width * height` samples, or `* 3` for RGB |
| `width`, `height` | int | required | must match the buffer length |
| `format` | str | `"gray8"` | `gray8`, `rgb8`, `gray10`, `rgb10`, `gray12`, `rgb12`, `gray16`, `rgb16` |
| `metadata` | GainMapMetadata | none | identity map metadata when omitted |
| `distance` | float | none | inherits the primary distance |
| `lossless` | bool | `False` | encode the map losslessly |
| `color_space` | str | none | colour encoding of the samples |
| `alternate_color_space` | str | none | encoding of the alternate (HDR) rendition |
| `alternate_icc_profile` | bytes | none | ICC profile of the alternate rendition |

| `GainMapMetadata` field | Type | Default |
| --- | --- | --- |
| `min`, `max` | 3 floats | `(0, 0, 0)`, `(0, 0, 0)` |
| `gamma` | 3 floats | `(1, 1, 1)` |
| `base_offset`, `alternate_offset` | 3 floats | `(1/64, 1/64, 1/64)` |
| `base_hdr_headroom`, `alternate_hdr_headroom` | float | `0.0` |
| `backward_direction` | bool | `False` |
| `use_base_color_space` | bool | `True` |
| `raw` | bytes | none, overrides the floats with complete ISO 21496-1 metadata |

The gain map forces container output and adds a `jhgm` box; see
[metadata.md](metadata.md) for a complete HDR example.

## Fast lossless options

`lukisan.encode_fast_lossless` uses a different, much faster encoder that only
writes lossless codestreams:

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `format` | str | `"rgb8"` | `rgb8`, `rgba8`, `gray8`, `graya8` and the 10/12/16-bit variants |
| `alpha_premultiplied` | bool | `False` | colour channels premultiplied by alpha |
| `orientation` | str | none | as above |
| `color_space` | str | none | preset, as above |
| `white_point` | str | none | as above |
| `primaries` | str | none | as above |
| `transfer_function` | str | none | as above |
| `rendering_intent` | str | none | as above |
| `intrinsic_size` | (int, int) | none | display size hint |
| `icc_profile` | bytes | none | embedded profile |
| `exif` | bytes | none | raw TIFF payload |
| `xmp` | bytes | none | XMP packet |

Float formats are not supported here; use `encode_jxl` with `lossless=True` instead.

## JPEG to JPEG XL transcoding

```python
data = lukisan.transcode_jpeg_lossless(jpeg_bytes, jpeg_reconstruction=True)
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `jpeg_reconstruction` | bool | `True` | store the data needed to rebuild the original JPEG |
| `num_threads` | int | `1` | workers used while building the codestream |
| `speed` | str | none | entropy-coding effort |
| `brotli_metadata` | bool | `False` | compress reconstruction data and metadata |
| `brotli_quality` | int | `9` | 0..=11 |
| `brotli_lgwin` | int | `22` | 10..=24 |

With reconstruction data the file can be turned back into the identical JPEG by
libjxl (`djxl image.jxl original.jpg`).

## JPEG: quality and size

```python
lukisan.JpegOptions(
    quality=90,
    distance=None,
    target_size=None,
    psnr_target=None,
)
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `quality` | int | `90` when nothing else is set | 1..=100 |
| `distance` | float | none | 0.0..=25.0, lower is better |
| `target_size` | int | none | bytes, runs an iterative distance search |
| `psnr_target` | float | none | finite and > 0, search instead of a fixed distance |
| `psnr_tolerance` | float | `0.01` | search tolerance |
| `psnr_min_distance` | float | `0.1` | lower bound of the search |
| `psnr_max_distance` | float | `25.0` | upper bound of the search |

Exactly one of `quality`, `distance`, `target_size` and `psnr_target` may be
set. With none, quality 90 is used.

## JPEG: layout and progression

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `format` | str | `"rgb"` | input layout, see [formats.md](formats.md) |
| `chroma_subsampling` | str | `"auto"` | `444`, `440`, `422`, `420` |
| `progressive_level` | int | `2` | 0 sequential, 1/2 progressive scan scripts |
| `scan_script` | list | none | custom progressive script: `(components, ss, se, ah, al)` tuples |
| `progressive_search` | bool | `False` | run mozjpeg's progressive scan-script search on the quantized DCT coefficients |
| `threads` | int | auto | worker threads for `progressive_search`; `None` or `0` uses up to 4 cores, `1` is serial |
| `optimize_coding` | bool | `True` | Huffman optimisation; `False` needs `progressive_level=0` |
| `rgb` | bool | `False` | keep RGB colours (no YCbCr); needs RGB input and 4:4:4 |
| `xyb` | bool | `False` | encode in jpegli's XYB colour space like `cjpegli --xyb`; sRGB 3-channel input only, embeds the XYB ICC profile and never a JFIF marker; incompatible with `rgb`, `std_quant`, `quant_table`, `sharp_yuv`, `icc_profile` and `cicp_transfer_function` |
| `yuv` | bool or none | `None` | default to YCbCr unless `rgb=True`; `False` enables jpegli's automatic RGB choice at quality 100; `True` cannot be combined with `rgb` |
| `restart_interval` | int | `0` | MCU rows between restart markers, 16-bit |

Automatic subsampling uses 4:2:0 from distance 1.9 upwards (quality 80 and below) and
4:4:4 above it; an explicit value always wins. With `yuv=False`, jpegli switches
the output colour space to RGB at distance 0.01 or lower.

## JPEG: quality tuning

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `aq_mode` | int | derived | 0 off, 1 legacy, 2 AQ plus visual energy correction |
| `aq_scale` | float | derived | finite and non-negative |
| `visual_energy_correction` | bool | derived from `aq_mode` | |
| `energy_based_rdoq` | bool | derived from `aq_mode` | |
| `sharp_yuv` | bool | `False` | linear-light downsampling for 4:2:0 |
| `wasserstein_quant` | bool | `False` | Wasserstein optimal-transport quantisation |
| `std_quant` | bool | `False` | Annex K standard quantisation tables |
| `quant_table` | str or pair | jpegli tables | base quantisation tables: a preset (`annex_k`, `flat`, `ms_ssim`, `imagemagick`, `psnr_hvs`, `klein_silverstein_carney`, `dental_xrays`, `visual_detection_model`, `improved_detection_model`) or a `(luma, chroma)` pair of 64 positive integers in row-major order; scaled by the distance like `std_quant`, so quality 50 uses them unchanged; cannot be combined with `std_quant`, `wasserstein_quant` or `psnr_target` |
| `color_shift_correction` | float | auto | 0.0..=1.0; when unset a warm-pixel heuristic chooses it |
| `smoothing_factor` | int | `0` | libjpeg smoothing, 0..=100 |

## JPEG: markers and metadata

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `icc_profile` | bytes | none | written as APP2 segments |
| `cicp_transfer_function` | int | from ICC | CICP transfer code |
| `dpi` | (int, int) | none | both values > 0 |
| `density_unit` | str | none | `aspect`, `inch`, `cm` |
| `jfif` | bool | `True` | write the JFIF APP0 marker (cjpegli defaults to off); never written for RGB output, which decoders would read as YCbCr, so `dpi` has no effect there |
| `app_markers` | bytes | none | raw APPn segments; suppresses JFIF and Adobe markers |

`app_markers` must contain complete segments: `FF Ex ` + 2-byte length + payload,
where the length includes the two length bytes. Malformed input raises
`lukisan.JpegliError`.

## JPEG (jhm17): quality and size

jhm17 is the second JPEG encoder: pure Rust with rate-distortion optimized
quantization. It takes 8-bit buffers only and has its own option vocabulary, so
`quality` is the only rate control - there is no distance, target size or PSNR
search.

```python
lukisan.encode_jhm17(pixels, width, height, lukisan.Jhm17Options(quality=90))
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `quality` | int | `90` | 1..=100, the only rate control |
| `rdo` | bool | `True` | rate-distortion optimized quantization; `False` writes ~9% larger files |
| `quantization_table` | str | `improved`/`psnr_hvs` | improved detection tables up to q97, `psnr_hvs` from q98 |
| `quantization_table_chroma` | str | luma table | separate chroma table |

The default quality was chosen against jpegli on a 4660x2537 photograph: q90
measures SSIMULACRA2 86 and butteraugli 0.62, close to jpegli q92, with files
about 5% larger at matched quality. jpegli remains the smaller encoder; jhm17
adds the tuning knobs below.

| Quantization table | Notes |
| --- | --- |
| `improved_detection_model` | default; beats Annex K at matched rate |
| `default` | Annex K |
| `flat` | every coefficient equal |
| `ms_ssim` | tuned for MS-SSIM |
| `psnr_hvs` | tuned for PSNR-HVS |
| `imagemagick` | ImageMagick table |
| `klein_silverstein_carney` | 1992 human vision model |
| `dental_xrays` | DCTune dental X-rays |
| `visual_detection_model` | 1993 visual detection model |

## AVIF (maroontree)

maroontree writes a complete AVIF file from an interleaved buffer. Every option
is optional and `None` keeps the encoder default. 10 and 12-bit input is a
buffer of 16-bit samples with values below `2**bit_depth`.

```python
lukisan.encode_maroontree(pixels, width, height, lukisan.MaroontreeOptions(quality=60))
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `codec` | str | `"av1"` | `av1` or `av2`; AV2 is experimental, see below |
| `format` | str | `"rgb"` | `gray`, `graya`, `rgb`, `rgba`; alpha is stored as a separate item |
| `bit_depth` | int | `8` | 8, 10 or 12 |
| `quality` | int | `80` | 1..=100 |
| `alpha_quality` | int | follows `quality` | 1..=100; 100 is lossless |
| `chroma` | str | `"420"` | `420`, `422`, `444`; ignored for gray |
| `speed` | str | `"slow"` | `extra_slow`, `slow`, `medium`, `fast` |
| `threads` | int | all cores | 0 uses every core, 1 is serial |
| `color` | str | `"srgb_ycbcr"` | `srgb_ycbcr`, `srgb`, `bt709`, `bt2020_pq`, `unspecified`, `none` |
| `icc_profile` | bytes | none | embedded ICC profile |
| `exif` | bytes | none | embedded Exif |
| `orientation` | str | none | container orientation, pixels are not rotated |
| `content_light_level` | (int, int) | none | max content and max frame average light level |
| `adaptive_quant` | bool | encoder | adaptive quantization |
| `variance_boost` | bool | encoder | variance based quantizer boost |
| `dark_aq` | bool | encoder | dark-area adaptive quantization |
| `cdef` | bool | encoder | CDEF; always on for the slow tiers |
| `wiener` | bool | encoder | luma Wiener loop restoration |
| `quantization_matrices` | bool | encoder | AV1 quantization matrices |
| `qmatrix_level` | int | encoder | 0..=15 |
| `screen_content` | bool | encoder | palette search |
| `intrabc` | bool | encoder | intra block copy |
| `updating_cdf` | bool | encoder | entropy CDF updates |

`codec="av2"` writes an AV2 bitstream in an AVIF container. No mainstream
decoder (libavif, Pillow, browsers) reads it yet, so it is for experiments.
It uses `quality`, `chroma`, `speed`, `threads`, `color`, `adaptive_quant` and
the metadata options; alpha is always lossless and CDEF is always searched, so
`alpha_quality`, `variance_boost`, `dark_aq`, `cdef`, `wiener`,
`quantization_matrices`, `qmatrix_level`, `screen_content`, `intrabc` and
`updating_cdf` raise `ValueError` instead of being ignored.

`color="srgb"` signals the identity matrix, so use it only with
`chroma="444"`; the default matches the encoder's BT.601 conversion.

## AVIF (libaom)

libaom is the reference AV1 encoder. lukisan converts the colour and writes the
container, so the options below are the encoder controls plus the container
metadata. 10 and 12-bit input is a buffer of 16-bit samples with values below
`2**bit_depth`.

```python
lukisan.encode_libaom(pixels, width, height, lukisan.LibaomOptions(quality=60, speed=6))
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `format` | str | `"rgb"` | `gray`, `graya`, `rgb`, `rgba`; alpha is a separate monochrome image |
| `bit_depth` | int | `8` | 8, 10 or 12 |
| `quality` | int | `60` | 1..=100 on libavif's scale: with `tune="iq"` (the default) its lookup table, where 60 is quantizer 30, and `(100 - quality) * 63 / 100` for every other tune |
| `alpha_quality` | int | follows `quality` | 1..=100; alpha is always tuned for psnr and uses the linear map, as in libavif |
| `chroma` | str | `"420"` | `420`, `422`, `444`; ignored for gray |
| `speed` | int | `6` | libaom cpu-used, 0 (slowest) to 9 |
| `threads` | int | all cores | libaom worker threads, capped at 64; the colour conversion is single-threaded |
| `tune` | str | `"iq"` | `psnr`, `ssim`, `butteraugli`, `iq`, `ssimulacra2`; `iq` matches libavif and `ssimulacra2` optimizes the metric itself |
| `row_mt` | bool | libaom default | row based multithreading |
| `tiling` | str | `"none"` | `none` (one tile), `libavif` (the layout avifenc picks by default) or `libaom` (libaom's own auto tiles, which follow `threads`); not combined with the two options below |
| `tile_columns_log2` / `tile_rows_log2` | int | libaom default | 0..=6 |
| `sharpness` | int | libaom default | 0..=7 |
| `deltaq_mode` | int | libaom default | 0..=5 |
| `enable_qm` | bool | libaom default | quantization matrices |
| `qm_min` / `qm_max` | int | libaom default | 0..=15 |
| `color` | str | `"srgb_ycbcr"` | `srgb_ycbcr` (BT.601), `srgb` (identity, 4:4:4 only), `bt709`, `bt2020_pq` |
| `icc_profile` | bytes | none | embedded; replaces the CICP box |
| `exif` | bytes | none | embedded Exif |
| `orientation` | str | none | container orientation, pixels are not rotated |
| `content_light_level` | (int, int) | none | max content and max frame average light level |

The conversion always uses full range. `quality` 100 is a quantizer of 0, which
is high quality but not a lossless encode.

## JPEG (jhm17): layout and progression

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `format` | str | `"rgb"` | nine 8-bit layouts, see [formats.md](formats.md) |
| `chroma_subsampling` | str | `"auto"` | `444`, `440`, `422`, `420`, `411`, `410` |
| `chroma_subsampling_method` | str | `average` | `average` (libjpeg box filter) or `nearest` |
| `progressive` | str | `"optimized"` | `off`, `standard`, `optimized`, `spectral` |
| `progressive_scans` | int | none | 2..=64; required by `spectral`, and implies it when given alone |
| `optimize_huffman` | bool | `True` | optimize the Huffman tables |
| `arithmetic_coding` | bool | `False` | SOF9/SOF10 arithmetic JPEG |
| `restart_interval` | int | `0` | MCUs between restart markers, 0..=65535 |
| `sample_precision` | str | `all` | `integer`, `luma` or `all` RGB to YCbCr precision |

Automatic subsampling is 4:2:0 up to quality 98 and 4:4:4 above it: measured
on the sandbox photograph 4:2:0 stays within +0.13 butteraugli of 4:4:4 up
to q98 (and beats Pillow's 4:2:0 q98 at the same SSIMULACRA2), while the
penalty grows at q99 and q100. The
optimized script is about 3.5% smaller than sequential at the same quality and
matches what `JpegOptions.progressive_level=2` does for jpegli. 4:1:1 and
4:1:0 (`411`, `410`) are legal but not decodable by every reader.

## JPEG (jhm17): metadata and polish

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `dpi` | (int, int) | none | both values > 0 |
| `density_unit` | str | `"inch"` | `aspect`, `inch`, `cm` |
| `icc_profile` | bytes | none | up to 16,707,345 bytes |
| `exif` | bytes | none | TIFF payload, up to 65,528 bytes |
| `app_segments` | list[(int, bytes)] | none | segment number 1..=15, payload up to 65,534 bytes |
| `polish` | str | `off` | `greedy`, `trellis`, `trellis_greedy` |
| `auto_chroma_scale` | bool | `True` | refine the chroma steps on saturated reds |

`polish` judges coefficient moves on the decoded image with SSIMULACRA2 and
ColorVideoVDP. It is much slower - around 6-9 seconds per megapixel against
milliseconds for a plain encode - and buys 4-9% smaller files. It only runs for
`format="rgb"` with 4:4:4 or 4:2:0 sampling; other combinations raise
`ValueError` instead of being silently skipped.

Arithmetic JPEG is 7-14% smaller but poorly supported by readers: libjpeg-turbo's
`djpeg` and ImageMagick decode it, while Pillow's bundled decoder fails on any
image that does not fit its read buffer (it failed at 1024x1024 even for
`cjpeg -arithmetic` output).


## PNG

```python
lukisan.encode_png(pixels, width, height, lukisan.PngOptions(compression=9))
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `format` | str | `"rgb"` | `gray`, `graya`, `rgb`, `rgba`, `indexed` |
| `bit_depth` | int | `8` | 8, 10, 12 or 16; gray also 1, 2, 4; indexed 1, 2, 4, 8; 10 and 12 are stored as 16-bit with an `sBIT` chunk |
| `compression` | int | `6` | 0..=9; 0 stores without filtering |
| `ultra_fast` | bool | `False` | fdeflate instead of a level; much faster, larger files |
| `pack_gray` | bool | `False` | pack 8-bit `gray` with `<= 16` shades into 1/2/4-bit gray (when uniform) or luminance-sorted `indexed` PNG |
| `filter` | str | `"adaptive"` | `none`, `sub`, `up`, `avg`, `paeth`, `adaptive`, `min_entropy`; `up` with `ultra_fast` |
| `palette` | bytes | none | RGB triples, required for `indexed` |
| `transparency` | bytes | none | alpha of the first palette entries |
| `transparent_color` | int or 3 ints | none | `gray` or `rgb` only: this exact input colour is fully transparent; Pillow and ffmpeg ignore it for 2 and 4-bit gray |
| `dpi` | float | none | print resolution (`pHYs`) |
| `gamma` | float | none | `gAMA` |
| `chromaticities` | 8 floats | none | `cHRM`: white, red, green, blue as xy |
| `srgb_intent` | str | none | `sRGB` chunk: `perceptual`, `relative`, `saturation`, `absolute`; not with `gamma`, `chromaticities` or `icc_profile` |
| `text` | dict | none | `tEXt`, or `iTXt` for text outside Latin-1 |
| `compress_text` | bool | `False` | `zTXt` or compressed `iTXt` |
| `color` | str | none | cICP chunk: `srgb`, `bt709`, `display_p3`, `bt2020_pq`, `bt2020_hlg` |
| `icc_profile` | bytes | none | embedded ICC profile |
| `exif` | bytes | none | embedded Exif |

## TIFF

```python
lukisan.encode_tiff(pixels, width, height, lukisan.TiffOptions(compression="lzw", dpi=300))
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `format` | str | `"rgb"` | `gray`, `graya`, `rgb`, `rgba`, `cmyk`; alpha is not premultiplied |
| `bit_depth` | int | `8` | 8, 16 or 32; at 32 the buffer dtype picks float32, uint32 or int32 |
| `compression` | str | `"deflate"` | `none`, `lzw`, `deflate`, `packbits`; all lossless |
| `level` | str | `"balanced"` | deflate only: `fast`, `balanced`, `best` |
| `predictor` | bool | on for lzw and deflate | horizontal differencing, integer samples only |
| `rows_per_strip` | int | about 1 MB | rows per compressed strip; not with `packbits` |
| `dpi` | float | none | print resolution |
| `icc_profile` | bytes | none | embedded ICC profile |
| `xmp` | bytes | none | embedded XMP packet |

Images over 2.5 GiB of raw data are written as BigTIFF automatically.

## WebP

```python
lukisan.encode_webp(pixels, width, height, lukisan.WebpOptions(quality=80, method=6))
```

| Option | Type | Default | Notes |
| --- | --- | --- | --- |
| `format` | str | `"rgb"` | `gray`, `graya`, `rgb`, `rgba`; gray is stored as colour |
| `preset` | str | `"default"` | `default`, `picture`, `photo`, `drawing`, `icon`, `text`; lossy only |
| `quality` | float | `75` | 0..=100; with `lossless` it is effort, not fidelity |
| `lossless` | bool | `False` | exact pixels; add `exact` to keep colour under full transparency |
| `lossless_level` | int | none | 0..=9, like `cwebp -z`; implies `lossless` |
| `method` | int | `4` | effort, 0..=6 |
| `near_lossless` | int | `100` | 0..=100, 100 is off; lossless only, no effect on images with few colours |
| `image_hint` | str | `"default"` | `default`, `picture`, `photo`, `graph`; lossless only |
| `exact` | bool | `False` | keep the colour of fully transparent pixels |
| `threads` | bool | `False` | a second libwebp thread |
| `target_size` | int | none | bytes; passes default to 6 |
| `target_psnr` | float | none | dB, above 0 to 100; not with `target_size` |
| `passes` | int | `1` | 1..=10; matters with a target or a low `method` |
| `qmin` | int | `0` | 0..=100, at most `qmax` |
| `qmax` | int | `100` | 0..=100 |
| `segments` | int | `4` | 1..=4 |
| `sns_strength` | int | `50` | 0..=100 |
| `filter_strength` | int | `60` | 0..=100, 0 is off |
| `filter_sharpness` | int | `0` | 0..=7 |
| `filter_type` | str | `"strong"` | `simple`, `strong` |
| `autofilter` | bool | `False` | tune the filter strength automatically |
| `sharp_yuv` | bool | `False` | slower, more accurate chroma |
| `preprocessing` | int | `0` | 0..=7, bit flags: 1 segment smoothing, 2 dithering, 4 sharp conversion |
| `partitions` | int | `0` | 0..=3, log2 of the token partitions; needs `method` below 3 or `low_memory` |
| `partition_limit` | int | `0` | 0..=100 |
| `emulate_jpeg_size` | bool | `False` | match the size of a JPEG at this quality |
| `low_memory` | bool | `False` | less memory, more CPU |
| `alpha_quality` | int | `100` | 0..=100 |
| `alpha_compression` | bool | `True` | `False` stores alpha raw |
| `alpha_filtering` | str | `"fast"` | `none`, `fast`, `best` |
| `icc_profile` | bytes | none | embedded ICC profile |
| `exif` | bytes | none | embedded Exif |
| `xmp` | bytes | none | embedded XMP packet |

Everything from `target_size` down is read by the lossy coder only, as is
`preset`; `near_lossless` and `image_hint` are read by the lossless coder only.
Passing one in the wrong mode raises `ValueError` instead of being ignored. The
defaults shown are those of the `default` preset.

## Validation summary

| Setting | Accepted |
| --- | --- |
| JXL `quality` | `(0, 100]` |
| JXL `distance` | finite and > 0 |
| JXL `progressive_passes` | 1..=4 |
| JXL `progressive_shifts` | 1..=4 values in 0..=3, ending with 0 |
| JXL `alpha_distance` | 0..=25 |
| JXL `num_threads` | >= 1 |
| JXL `brotli_quality` / `brotli_lgwin` | 0..=11 / 10..=24 |
| JXL `grain_lut` | exactly 8 values in 0..=1 |
| JPEG `quality` | 1..=100 |
| JPEG `distance` | 0..=25 |
| JPEG `progressive_level` | 0, 1 or 2 |
| JPEG `aq_mode` | 0, 1 or 2 |
| JPEG `smoothing_factor` | 0..=100 |
| JPEG `color_shift_correction` | 0..=1 |
| JPEG `restart_interval` | 0..=65535 |
| both | width/height non-zero; JPEG adds an upper bound of 65500 |
| jhm17 `quality` | 1..=100 |
| jhm17 `progressive_scans` | 2..=64 |
| jhm17 `app_segments` | numbers 1..=15, payload <= 65,534 bytes |
| jhm17 | width/height non-zero; upper bound 65535 |
| maroontree `quality` / `alpha_quality` | 1..=100 |
| maroontree `bit_depth` | 8, 10 or 12; 10/12 samples must be below `2**bit_depth` |
| maroontree `qmatrix_level` | 0..=15 |
| maroontree | width/height non-zero; upper bound 16383 |
| libaom `quality` / `alpha_quality` | 1..=100 |
| libaom `speed` | 0..=9 |
| libaom `bit_depth` | 8, 10 or 12; 10/12 samples must be below `2**bit_depth` |
| libaom | width/height non-zero; upper bound 65536 |
| PNG `compression` | 0..=9 |
| PNG `bit_depth` | see above; samples must be below `2**bit_depth`, indices below the palette size |
| TIFF `rows_per_strip` | at least 1 |
| PNG | width/height non-zero |
| TIFF `bit_depth` | 8, 16 or 32; at 32 the buffer dtype picks float32, uint32 or int32 |
| TIFF `dpi` | 0.001..=400000 |
| TIFF | width/height non-zero |
| WebP `quality` / `alpha_quality` | 0..=100 |
| WebP `method` / `lossless_level` | 0..=6 / 0..=9 |
| WebP | options of the other coding mode raise `ValueError` |
| WebP | width/height non-zero; upper bound 16383 |

## Relation to cjxl and cjpegli

The options mirror the upstream encoders rather than the CLI, so names are close but
not identical. Two defaults are worth knowing:

- A JXL encode without `speed` uses jixel's `fast` tier, roughly cjxl `-e 3`/`-e 4`.
- A JXL encode without `quality` or `distance` uses distance 1.0, not cjxl's 1.0
  default with its own effort level.
- `jfif` defaults to `True` here; cjpegli only writes JFIF when asked.
- JPEG `xyb=True` matches `cjpegli --xyb` byte for byte, but most decoders ignore its ICC profile
  and show wrong colours; only jpegli's own decoder and XYB-aware colour management get it right.
  `chroma_subsampling` subsamples the blue plane there, so `420` means 2x2 for X and Y and 1x1 for B.
