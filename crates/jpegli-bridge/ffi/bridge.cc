#include "bridge.h"

#include <algorithm>
#include <cmath>
#include <csetjmp>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <thread>
#include <vector>

#include <hwy/aligned_allocator.h>

#include <jpeglib.h>
#include <lib/jpegli/decode.h>
#include <lib/jpegli/encode.h>
/* Internal header: jpegli-redux allocates the master struct without a
 * constructor, so we initialise the flag ApplyDistanceHeuristics reads. */
#include <lib/extras/xyb_transform.h>
#include <lib/jpegli/encode_internal.h>

#include "xyb_icc.h"

#define LUKISAN_SUCCESS 1
#define LUKISAN_ERROR 0

/* Custom error codes; the rest come from libjpeg's JERR_* space. */
#define LUKISAN_ERR_BAD_COLORSPACE 10
#define LUKISAN_ERR_BAD_INPUT 90
#define LUKISAN_ERR_BAD_DPI 91

namespace {

constexpr int kDefaultQuality = 90;
constexpr float kDefaultDistance = 1.0f;
constexpr int kDefaultProgressiveLevel = 2;
constexpr int kDefaultAqMode = 2;
constexpr int kUnknownTransferFunction = 2;
constexpr int kIccMarker = 0xe2;
constexpr unsigned char kIccSignature[12] = {0x49, 0x43, 0x43, 0x5f, 0x50, 0x52,
                                             0x4f, 0x46, 0x49, 0x4c, 0x45, 0x00};
constexpr unsigned char kCicpTagSignature[4] = {0x63, 0x69, 0x63, 0x70};
constexpr size_t kCicpTagSize = 12;

struct LukisanErrorManager {
    struct jpeg_error_mgr pub;
    jmp_buf jump_buffer;
    char last_error_msg[LUKISAN_JPEG_ERR_MSG_LEN];
};

void lukisan_error_exit(j_common_ptr cinfo)
{
    auto *err = reinterpret_cast<LukisanErrorManager *>(cinfo->err);
    (*cinfo->err->format_message)(cinfo, err->last_error_msg);
    longjmp(err->jump_buffer, 1);
}

/* Safe bounded string copy (never leaves a non-terminated buffer). */
void strcopy(char *dest, const char *src)
{
    size_t len = std::strlen(src);
    if (len >= LUKISAN_JPEG_ERR_MSG_LEN)
    {
        len = LUKISAN_JPEG_ERR_MSG_LEN - 1;
    }
    std::memcpy(dest, src, len);
    dest[len] = '\0';
}

void fail(lukisan_jpeg_result *result, int code, const char *message)
{
    result->success = LUKISAN_ERROR;
    result->error_code = code;
    strcopy(result->error_message, message);
}

/* Runs `step` and turns a C++ exception (std::bad_alloc) into an error: one that
 * reached the caller or a thread's top would abort the process. jpegli reports
 * its own large allocations through error_exit instead. */
template <typename Step> bool guarded(lukisan_jpeg_result *err_result, Step &&step)
{
    try
    {
        return step();
    }
    catch (...)
    {
        fail(err_result, LUKISAN_ERR_BAD_INPUT, "Out of memory");
        return false;
    }
}

/* Frees a compressor and its output buffer on every way out, exceptions included.
 * Clear `*buffer` to keep the output. Declare it before setjmp. */
struct CompressGuard {
    jpeg_compress_struct *cinfo;
    unsigned char *volatile *buffer;

    ~CompressGuard()
    {
        jpegli_destroy_compress(cinfo);
        std::free(*buffer);
    }
};

uint32_t load_be32(const unsigned char *p)
{
    return (static_cast<uint32_t>(p[0]) << 24) | (static_cast<uint32_t>(p[1]) << 16) |
           (static_cast<uint32_t>(p[2]) << 8) | static_cast<uint32_t>(p[3]);
}

J_COLOR_SPACE to_jpeg_colorspace(int colorspace)
{
    switch (colorspace)
    {
    case LUKISAN_CS_GRAY:
        return JCS_GRAYSCALE;
    case LUKISAN_CS_RGB:
        return JCS_RGB;
    case LUKISAN_CS_YCBCR:
        return JCS_YCbCr;
    case LUKISAN_CS_CMYK:
        return JCS_CMYK;
    case LUKISAN_CS_YCCK:
        return JCS_YCCK;
    case LUKISAN_CS_EXT_RGB:
        return JCS_EXT_RGB;
    case LUKISAN_CS_EXT_RGBX:
        return JCS_EXT_RGBX;
    case LUKISAN_CS_EXT_BGR:
        return JCS_EXT_BGR;
    case LUKISAN_CS_EXT_BGRX:
        return JCS_EXT_BGRX;
    case LUKISAN_CS_EXT_XBGR:
        return JCS_EXT_XBGR;
    case LUKISAN_CS_EXT_XRGB:
        return JCS_EXT_XRGB;
    case LUKISAN_CS_EXT_RGBA:
        return JCS_EXT_RGBA;
    case LUKISAN_CS_EXT_BGRA:
        return JCS_EXT_BGRA;
    case LUKISAN_CS_EXT_ABGR:
        return JCS_EXT_ABGR;
    case LUKISAN_CS_EXT_ARGB:
        return JCS_EXT_ARGB;
    default:
        return JCS_UNKNOWN;
    }
}

int input_components(J_COLOR_SPACE colorspace)
{
    switch (colorspace)
    {
    case JCS_GRAYSCALE:
        return 1;
    case JCS_RGB:
    case JCS_YCbCr:
    case JCS_EXT_RGB:
    case JCS_EXT_BGR:
        return 3;
    case JCS_CMYK:
    case JCS_YCCK:
    case JCS_EXT_RGBX:
    case JCS_EXT_BGRX:
    case JCS_EXT_XBGR:
    case JCS_EXT_XRGB:
    case JCS_EXT_RGBA:
    case JCS_EXT_BGRA:
    case JCS_EXT_ABGR:
    case JCS_EXT_ARGB:
        return 4;
    default:
        return 0;
    }
}

size_t bytes_per_sample(int datatype)
{
    switch (datatype)
    {
    case LUKISAN_DT_U16:
        return 2;
    case LUKISAN_DT_F32:
        return 4;
    default:
        return 1;
    }
}

JpegliDataType to_jpegli_datatype(int datatype)
{
    switch (datatype)
    {
    case LUKISAN_DT_U16:
        return JPEGLI_TYPE_UINT16;
    case LUKISAN_DT_F32:
        return JPEGLI_TYPE_FLOAT;
    default:
        return JPEGLI_TYPE_UINT8;
    }
}

/* Reads one channel of one pixel as a normalized float in [0, 1]. */
float sample_channel(const void *pixels, int datatype, size_t index)
{
    switch (datatype)
    {
    case LUKISAN_DT_U16: {
        const auto *p = static_cast<const uint16_t *>(pixels);
        return static_cast<float>(p[index]) * (1.0f / 65535.0f);
    }
    case LUKISAN_DT_F32: {
        const auto *p = static_cast<const float *>(pixels);
        return p[index];
    }
    default: {
        const auto *p = static_cast<const uint8_t *>(pixels);
        return static_cast<float>(p[index]) * (1.0f / 255.0f);
    }
    }
}

/* Maps an RGB-family input colorspace to its (R, G, B) channel offsets. */
bool rgb_channel_offsets(int colorspace, size_t *r_off, size_t *g_off, size_t *b_off)
{
    switch (colorspace)
    {
    case LUKISAN_CS_RGB:
    case LUKISAN_CS_EXT_RGB:
    case LUKISAN_CS_EXT_RGBX:
    case LUKISAN_CS_EXT_RGBA:
        *r_off = 0;
        *g_off = 1;
        *b_off = 2;
        return true;
    case LUKISAN_CS_EXT_BGR:
    case LUKISAN_CS_EXT_BGRX:
    case LUKISAN_CS_EXT_BGRA:
        *r_off = 2;
        *g_off = 1;
        *b_off = 0;
        return true;
    case LUKISAN_CS_EXT_XRGB:
    case LUKISAN_CS_EXT_ARGB:
        *r_off = 1;
        *g_off = 2;
        *b_off = 3;
        return true;
    case LUKISAN_CS_EXT_XBGR:
    case LUKISAN_CS_EXT_ABGR:
        *r_off = 3;
        *g_off = 2;
        *b_off = 1;
        return true;
    default:
        return false;
    }
}

/*
 * cjpegli's warm-pixel heuristic: Cb coefficients round to zero earlier than
 * Cr in warm yellow detail, which desaturates it. Sample the image on a
 * coarse grid and derive a correction factor in [0, 1].
 */
float auto_color_shift_correction(const void *pixels, const lukisan_jpeg_config *config,
                                  int components)
{
    size_t r_off = 0;
    size_t g_off = 1;
    size_t b_off = 2;
    if (components < 3 || !rgb_channel_offsets(config->colorspace, &r_off, &g_off, &b_off))
    {
        return 0.0f;
    }
    const size_t width = static_cast<size_t>(config->width);
    const size_t height = static_cast<size_t>(config->height);
    const size_t stride_x = std::max<size_t>(1, width / 128);
    const size_t stride_y = std::max<size_t>(1, height / 128);
    float warm_pixels = 0.0f;
    float total_pixels = 0.0f;
    for (size_t y = 0; y < height; y += stride_y)
    {
        for (size_t x = 0; x < width; x += stride_x)
        {
            const size_t base = (y * width + x) * static_cast<size_t>(components);
            const float r = sample_channel(pixels, config->datatype, base + r_off);
            const float g = sample_channel(pixels, config->datatype, base + g_off);
            const float b = sample_channel(pixels, config->datatype, base + b_off);
            if (r > g && g > b && r < 0.8f && r > 0.2f && (r - g) > 0.05f)
            {
                warm_pixels += 1.0f;
            }
            total_pixels += 1.0f;
        }
    }
    if (total_pixels <= 0.0f)
    {
        return 0.0f;
    }
    return std::min(1.0f, (warm_pixels / total_pixels) * 10.0f);
}

/* Extracts the CICP transfer function from an ICC profile's 'cicp' tag. */
bool find_cicp_tag(const unsigned char *icc, size_t len, size_t *offset, size_t *length,
                   unsigned char *tag, size_t *pos)
{
    if (len < 132)
    {
        return false;
    }
    const uint32_t tag_count = load_be32(&icc[128]);
    if (tag_count > (len - 132) / 12)
    {
        return false;
    }
    for (uint32_t i = 0; i < tag_count; ++i)
    {
        const unsigned char *entry = &icc[132 + 12 * i];
        if (std::memcmp(entry, kCicpTagSignature, 4) == 0)
        {
            *offset = load_be32(entry + 4);
            *length = load_be32(entry + 8);
        }
    }
    if (*length < kCicpTagSize)
    {
        return false;
    }
    if (*offset < len)
    {
        const size_t n = std::min(len - *offset, kCicpTagSize - *pos);
        std::memcpy(&tag[*pos], &icc[*offset], n);
        *pos += n;
        *offset = 0;
    }
    return true;
}

int cicp_transfer_function_from_icc(const unsigned char *icc, size_t len)
{
    size_t offset = 0;
    size_t length = 0;
    size_t pos = 0;
    unsigned char tag[kCicpTagSize] = {};
    if (!find_cicp_tag(icc, len, &offset, &length, tag, &pos))
    {
        return kUnknownTransferFunction;
    }
    if (pos >= kCicpTagSize && std::memcmp(tag, kCicpTagSignature, 4) == 0)
    {
        return static_cast<int>(tag[9]);
    }
    return kUnknownTransferFunction;
}

/* Writes raw concatenated APPn segments (0xFF marker + 2-byte length). */
bool write_app_markers(j_compress_ptr cinfo, const unsigned char *data, size_t len)
{
    size_t pos = 0;
    while (pos < len)
    {
        if (pos + 4 > len)
        {
            return false;
        }
        const unsigned char marker = data[pos + 1];
        const size_t marker_len = (static_cast<size_t>(data[pos + 2]) << 8) + data[pos + 3] + 2;
        if (data[pos] != 0xff || marker < 0xe0 || marker > 0xef)
        {
            return false;
        }
        if (marker_len <= 4 || pos + marker_len > len)
        {
            return false;
        }
        jpegli_write_marker(cinfo, marker, &data[pos + 4],
                            static_cast<unsigned int>(marker_len - 4));
        pos += marker_len;
    }
    return true;
}

void reset_sampling_factors(j_compress_ptr cinfo)
{
    for (int c = 0; c < cinfo->num_components; ++c)
    {
        cinfo->comp_info[c].h_samp_factor = 1;
        cinfo->comp_info[c].v_samp_factor = 1;
    }
}

void recompute_max_sampling(j_compress_ptr cinfo)
{
    int max_h = 1;
    int max_v = 1;
    for (int c = 0; c < cinfo->num_components; ++c)
    {
        max_h = std::max(max_h, static_cast<int>(cinfo->comp_info[c].h_samp_factor));
        max_v = std::max(max_v, static_cast<int>(cinfo->comp_info[c].v_samp_factor));
    }
    cinfo->max_h_samp_factor = max_h;
    cinfo->max_v_samp_factor = max_v;
}

/*
 * jpegli-redux allocates jpeg_comp_master without running a constructor, so
 * chroma_subsampling_set_by_cli holds whatever the allocator left behind and
 * jpegli's own distance heuristic silently skips 4:2:0 whenever that byte is
 * non-zero. Reapply the documented rule here so the automatic choice is
 * deterministic: medium distances and up use 4:2:0.
 */
void apply_auto_subsampling(j_compress_ptr cinfo, float distance)
{
    if (cinfo->num_components < 3)
    {
        return;
    }
    if (cinfo->jpeg_color_space == JCS_RGB)
    {
        /* RGB output has no chroma planes: the quality-100 heuristic may have
         * switched the colours space after the factors were chosen. */
        reset_sampling_factors(cinfo);
        recompute_max_sampling(cinfo);
        return;
    }
    if (cinfo->jpeg_color_space == JCS_GRAYSCALE)
    {
        return;
    }
    /* Always set the factors ourselves: relying on jpegli's distance
     * heuristic reintroduces the uninitialised-byte randomness, and a
     * distance that sits exactly on the 1.9 threshold flips per platform. */
    reset_sampling_factors(cinfo);
    if (std::isfinite(distance) && distance >= 1.9f)
    {
        cinfo->comp_info[0].h_samp_factor = 2;
        cinfo->comp_info[0].v_samp_factor = 2;
        if (cinfo->jpeg_color_space == JCS_YCCK && cinfo->num_components == 4)
        {
            cinfo->comp_info[3].h_samp_factor = 2;
            cinfo->comp_info[3].v_samp_factor = 2;
        }
    }
    recompute_max_sampling(cinfo);
}

/* jpegli's DistanceToLinearQuality (lib/jpegli/quant.cc): the percentage the
 * standard tables are scaled by for a distance. */
float distance_to_linear_scale(float distance)
{
    if (distance <= 0.1f)
    {
        return 1.0f;
    }
    if (distance <= 4.6f)
    {
        return (200.0f / 9.0f) * (distance - 0.1f);
    }
    if (distance <= 6.4f)
    {
        return 5000.0f / (100.0f - (distance - 0.1f) / 0.09f);
    }
    if (distance < 25.0f)
    {
        return 530000.0f / (3450.0f - 300.0f * std::sqrt((848.0f * distance - 5330.0f) / 120.0f));
    }
    return 5000.0f;
}

/* Replaces table `which` with `base` scaled for `distance`. The scaling is done
 * in floats here because jpegli_add_quant_table only takes an integer percent. */
void apply_custom_quant_table(j_compress_ptr cinfo, int which, const unsigned short *base,
                              float distance)
{
    const float scale = 0.01f * distance_to_linear_scale(distance);
    unsigned int table[DCTSIZE2];
    for (int k = 0; k < DCTSIZE2; ++k)
    {
        table[k] = static_cast<unsigned int>(std::lround(static_cast<float>(base[k]) * scale));
    }
    jpegli_add_quant_table(cinfo, which, table, 100, TRUE);
}

/* sRGB transfer function to linear light, mirrored around zero for out-of-range floats. */
float srgb_to_linear(float value)
{
    const float magnitude = std::fabs(value);
    const float linear =
        magnitude <= 0.04045f ? magnitude / 12.92f : std::pow((magnitude + 0.055f) / 1.055f, 2.4f);
    return std::copysign(linear, value);
}

/* Linear-light value of every integer sample of the input type. */
void fill_srgb_lut(std::vector<float> *lut, size_t levels)
{
    lut->resize(levels);
    for (size_t i = 0; i < levels; ++i)
    {
        (*lut)[i] = srgb_to_linear(static_cast<float>(i) / static_cast<float>(levels - 1));
    }
}

/* Deinterleaves one RGB row of `datatype` samples into three linear-light planes. */
void load_linear_row(const unsigned char *src, int datatype, size_t width,
                     const std::vector<float> &lut, float *r, float *g, float *b)
{
    for (size_t x = 0; x < width; ++x)
    {
        float *const planes[3] = {r, g, b};
        for (size_t c = 0; c < 3; ++c)
        {
            const size_t index = 3 * x + c;
            if (datatype == LUKISAN_DT_U8)
            {
                planes[c][x] = lut[src[index]];
            }
            else if (datatype == LUKISAN_DT_U16)
            {
                uint16_t sample;
                std::memcpy(&sample, src + 2 * index, sizeof(sample));
                planes[c][x] = lut[sample];
            }
            else
            {
                float sample;
                std::memcpy(&sample, src + 4 * index, sizeof(sample));
                planes[c][x] = srgb_to_linear(sample);
            }
        }
    }
}

/* XYB subsamples the blue plane and keeps X and Y at full size, so the factors
 * are not the YCbCr ones; same table as cjpegli. AUTO and 444 keep everything 1x1. */
void apply_xyb_subsampling(j_compress_ptr cinfo, int subsampling)
{
    reset_sampling_factors(cinfo);
    if (subsampling == LUKISAN_SS_440 || subsampling == LUKISAN_SS_422 ||
        subsampling == LUKISAN_SS_420)
    {
        cinfo->comp_info[0].h_samp_factor = 2;
        cinfo->comp_info[0].v_samp_factor = 2;
        cinfo->comp_info[1].h_samp_factor = 2;
        cinfo->comp_info[1].v_samp_factor = 2;
        cinfo->comp_info[2].h_samp_factor = subsampling == LUKISAN_SS_422 ? 1 : 2;
        cinfo->comp_info[2].v_samp_factor = subsampling == LUKISAN_SS_440 ? 1 : 2;
        if (subsampling == LUKISAN_SS_420)
        {
            cinfo->comp_info[2].h_samp_factor = 1;
            cinfo->comp_info[2].v_samp_factor = 1;
        }
    }
    recompute_max_sampling(cinfo);
}

/*
 * Applies an explicit chroma subsampling choice after jpegli's own distance
 * heuristics have run, so an explicit value always wins. RGB output has no
 * chroma planes and must stay at 1x1.
 */
void apply_explicit_subsampling(j_compress_ptr cinfo, int subsampling, float distance)
{
    if (subsampling == LUKISAN_SS_AUTO)
    {
        apply_auto_subsampling(cinfo, distance);
        return;
    }
    reset_sampling_factors(cinfo);
    if (subsampling != LUKISAN_SS_444 && cinfo->num_components >= 3)
    {
        int h = 1;
        int v = 1;
        if (subsampling == LUKISAN_SS_420)
        {
            h = 2;
            v = 2;
        }
        else if (subsampling == LUKISAN_SS_422)
        {
            h = 2;
        }
        else if (subsampling == LUKISAN_SS_440)
        {
            v = 2;
        }
        cinfo->comp_info[0].h_samp_factor = h;
        cinfo->comp_info[0].v_samp_factor = v;
        if (cinfo->jpeg_color_space == JCS_YCCK && cinfo->num_components == 4)
        {
            cinfo->comp_info[3].h_samp_factor = h;
            cinfo->comp_info[3].v_samp_factor = v;
        }
    }
    recompute_max_sampling(cinfo);
    if (cinfo->jpeg_color_space == JCS_RGB)
    {
        reset_sampling_factors(cinfo);
        recompute_max_sampling(cinfo);
    }
}

void apply_marker_params(j_compress_ptr cinfo, const lukisan_jpeg_config *config,
                         int smoothing_factor)
{
    cinfo->optimize_coding = config->optimize_coding ? TRUE : FALSE;
    cinfo->smoothing_factor = smoothing_factor;
    cinfo->restart_interval =
        config->restart_interval > 0 ? static_cast<unsigned int>(config->restart_interval) : 0;

    if (config->app_markers_len > 0)
    {
        /* Like cjpegli: the caller owns the complete set of APP segments. */
        cinfo->write_JFIF_header = FALSE;
        cinfo->write_Adobe_marker = FALSE;
    }
    else
    {
        if (config->write_jfif >= 0)
        {
            cinfo->write_JFIF_header = config->write_jfif ? TRUE : FALSE;
        }
        if (cinfo->jpeg_color_space == JCS_RGB)
        {
            /* Decoders take any three-component JFIF file for YCbCr. */
            cinfo->write_JFIF_header = FALSE;
        }
        /* Same rule as jpegli: CMYK, YCCK and RGB need the APP14 marker. */
        cinfo->write_Adobe_marker =
            (cinfo->jpeg_color_space == JCS_CMYK || cinfo->jpeg_color_space == JCS_YCCK ||
             cinfo->jpeg_color_space == JCS_RGB)
                ? TRUE
                : FALSE;
    }
    if (config->density_unit >= 0 && config->density_unit <= 2)
    {
        cinfo->density_unit = static_cast<UINT8>(config->density_unit);
    }
    if (config->x_dpi > 0)
    {
        cinfo->X_density = static_cast<UINT16>(config->x_dpi);
    }
    if (config->y_dpi > 0)
    {
        cinfo->Y_density = static_cast<UINT16>(config->y_dpi);
    }
}

bool write_extra_markers(j_compress_ptr cinfo, const lukisan_jpeg_config *config)
{
    if (config->xyb)
    {
        jpegli_write_icc_profile(cinfo, kXybIcc, static_cast<unsigned int>(sizeof(kXybIcc)));
    }
    if (config->icc_len > 0)
    {
        jpegli_write_icc_profile(cinfo, config->icc, static_cast<unsigned int>(config->icc_len));
    }
    if (config->app_markers_len > 0)
    {
        return write_app_markers(cinfo, config->app_markers,
                                 static_cast<size_t>(config->app_markers_len));
    }
    return true;
}

/*
 * Mozjpeg progressive scan-script search (jcparam.c / jcmaster.c).
 *
 * We encode the pixels once, read back the quantized natural-order DCT
 * coefficients, and evaluate complete scripts through jpegli_write_coefficients
 * so jpegli's own Huffman clustering determines the smallest byte size.
 */
constexpr int kFrequencySplits[] = {2, 8, 5, 12, 18};
constexpr int kAlMaxLuma = 3;
constexpr int kAlMaxChroma = 2;

enum DcMode
{
    kDcAllInterleaved = 0,
    kDcLumaChromaPaired = 1,
    kDcAllSeparate = 2,
};

struct SearchKey {
    DcMode dc_mode;
    int al_luma;
    int split_luma;
    int al_chroma;
    int split_chroma;

    bool operator==(const SearchKey &other) const = default;
};

struct DecompressState {
    LukisanErrorManager jerr;
    jpeg_decompress_struct dinfo;
    bool active = false;

    ~DecompressState()
    {
        if (active)
        {
            jpegli_destroy_decompress(&dinfo);
        }
    }
};

struct CoeffBackup {
    std::vector<std::vector<JCOEF>> planes;
    std::vector<JDIMENSION> widths;
    std::vector<JDIMENSION> heights;
};

/* Markers captured from a source file and copied verbatim by the optimizer. */
struct MarkerBlob {
    MarkerBlob *next;
    int marker;
    unsigned int size;
    unsigned char *data;
};

void free_markers(MarkerBlob *markers)
{
    while (markers != nullptr)
    {
        MarkerBlob *next = markers->next;
        std::free(markers->data);
        std::free(markers);
        markers = next;
    }
}

bool marker_starts_with(const jpeg_saved_marker_ptr saved, const char *prefix, size_t length)
{
    return saved->data_length >= length && std::memcmp(saved->data, prefix, length) == 0;
}

/* True if the parsed APP2 markers carry jpegli's XYB ICC profile. */
bool has_xyb_icc(const jpeg_saved_marker_ptr marker_list)
{
    constexpr unsigned char kXybProfileName[] = {0x00, 'X',  0x00, 'Y',  0x00, 'B',  0x00,
                                                 '_',  0x00, 'P',  0x00, 'e',  0x00, 'r'};
    for (jpeg_saved_marker_ptr marker = marker_list; marker != nullptr; marker = marker->next)
    {
        if (marker->marker != JPEG_APP0 + 2 || !marker_starts_with(marker, "ICC_PROFILE\0", 12))
        {
            continue;
        }
        if (marker->data_length >= 14 + sizeof(kXybIcc) &&
            std::memcmp(marker->data + 14, kXybIcc, sizeof(kXybIcc)) == 0)
        {
            return true;
        }
        if (marker->data_length >= sizeof(kXybProfileName) &&
            std::search(marker->data, marker->data + marker->data_length, kXybProfileName,
                        kXybProfileName + sizeof(kXybProfileName)) !=
                marker->data + marker->data_length)
        {
            return true;
        }
    }
    return false;
}

/* Decides whether an optimizer keeps a marker, by category. `strip_metadata` in the
 * lukisan crate applies the same rules to a file that is returned as it came. */
bool keep_marker(const jpeg_saved_marker_ptr saved, const lukisan_optimize_config *config,
                 bool drop_icc)
{
    if (saved->marker == JPEG_COM)
    {
        return config->keep_comments != 0;
    }
    if (saved->marker == JPEG_APP0 + 2 && marker_starts_with(saved, "ICC_PROFILE\0", 12))
    {
        return !drop_icc && config->keep_icc != 0;
    }
    if (saved->marker == JPEG_APP0 + 1)
    {
        if (marker_starts_with(saved, "Exif\0\0", 6))
        {
            return config->keep_exif != 0;
        }
        if (marker_starts_with(saved, "http://ns.adobe.com/xap/1.0/", 29) ||
            marker_starts_with(saved, "http://ns.adobe.com/xmp/extension/", 35))
        {
            return config->keep_xmp != 0;
        }
    }
    return true;
}

bool capture_markers(j_decompress_ptr dinfo, const lukisan_optimize_config *config,
                     MarkerBlob **out_markers)
{
    *out_markers = nullptr;
    MarkerBlob *head = nullptr;
    MarkerBlob **tail = &head;
    const bool drop_icc = config != nullptr && config->grayscale != 0 && dinfo->num_components == 3;
    for (jpeg_saved_marker_ptr saved = dinfo->marker_list; saved != nullptr; saved = saved->next)
    {
        if (config != nullptr && !keep_marker(saved, config, drop_icc))
        {
            continue;
        }
        MarkerBlob *blob = static_cast<MarkerBlob *>(std::calloc(1, sizeof(MarkerBlob)));
        if (blob == nullptr)
        {
            free_markers(head);
            return false;
        }
        blob->marker = saved->marker;
        blob->size = saved->data_length;
        blob->data = static_cast<unsigned char *>(
            std::malloc(saved->data_length > 0 ? saved->data_length : 1));
        if (blob->data == nullptr)
        {
            std::free(blob);
            free_markers(head);
            return false;
        }
        std::memcpy(blob->data, saved->data, saved->data_length);
        *tail = blob;
        tail = &blob->next;
    }
    *out_markers = head;
    return true;
}
jpeg_scan_info make_scan_single(int comp, int ss, int se, int ah, int al)
{
    jpeg_scan_info scan;
    std::memset(&scan, 0, sizeof(scan));
    scan.comps_in_scan = 1;
    scan.component_index[0] = comp;
    scan.Ss = ss;
    scan.Se = se;
    scan.Ah = ah;
    scan.Al = al;
    return scan;
}

jpeg_scan_info make_scan_pair(int first_comp, int ss, int se, int ah, int al)
{
    jpeg_scan_info scan;
    std::memset(&scan, 0, sizeof(scan));
    scan.comps_in_scan = 2;
    scan.component_index[0] = first_comp;
    scan.component_index[1] = first_comp + 1;
    scan.Ss = ss;
    scan.Se = se;
    scan.Ah = ah;
    scan.Al = al;
    return scan;
}

jpeg_scan_info make_scan_all_dc(int ncomps)
{
    jpeg_scan_info scan;
    std::memset(&scan, 0, sizeof(scan));
    scan.comps_in_scan = ncomps;
    for (int c = 0; c < ncomps; ++c)
    {
        scan.component_index[c] = c;
    }
    scan.Ss = 0;
    scan.Se = 0;
    scan.Ah = 0;
    scan.Al = 0;
    return scan;
}

/* Builds one complete progressive script matching mozjpeg's select_scans output. */
int build_mozjpeg_script(int ncomps, const SearchKey &key, jpeg_scan_info *out)
{
    int count = 0;
    if (ncomps == 1 || key.dc_mode == kDcAllInterleaved)
    {
        out[count++] = make_scan_all_dc(ncomps);
    }
    else if (key.dc_mode == kDcLumaChromaPaired)
    {
        out[count++] = make_scan_single(0, 0, 0, 0, 0);
        out[count++] = make_scan_pair(1, 0, 0, 0, 0);
    }
    else
    {
        for (int c = 0; c < ncomps; ++c)
        {
            out[count++] = make_scan_single(c, 0, 0, 0, 0);
        }
    }

    if (key.split_luma == 0)
    {
        out[count++] = make_scan_single(0, 1, 63, 0, key.al_luma);
    }
    else
    {
        const int split = kFrequencySplits[key.split_luma - 1];
        out[count++] = make_scan_single(0, 1, split, 0, key.al_luma);
        out[count++] = make_scan_single(0, split + 1, 63, 0, key.al_luma);
    }

    if (ncomps == 1)
    {
        for (int al = key.al_luma - 1; al >= 0; --al)
        {
            out[count++] = make_scan_single(0, 1, 63, al + 1, al);
        }
        return count;
    }

    const int min_al = std::min(key.al_luma, key.al_chroma);
    for (int al = key.al_luma - 1; al >= min_al; --al)
    {
        out[count++] = make_scan_single(0, 1, 63, al + 1, al);
    }

    if (key.split_chroma == 0)
    {
        out[count++] = make_scan_single(1, 1, 63, 0, key.al_chroma);
        out[count++] = make_scan_single(2, 1, 63, 0, key.al_chroma);
    }
    else
    {
        const int split = kFrequencySplits[key.split_chroma - 1];
        out[count++] = make_scan_single(1, 1, split, 0, key.al_chroma);
        out[count++] = make_scan_single(1, split + 1, 63, 0, key.al_chroma);
        out[count++] = make_scan_single(2, 1, split, 0, key.al_chroma);
        out[count++] = make_scan_single(2, split + 1, 63, 0, key.al_chroma);
    }

    for (int al = key.al_chroma - 1; al >= min_al; --al)
    {
        out[count++] = make_scan_single(1, 1, 63, al + 1, al);
        out[count++] = make_scan_single(2, 1, 63, al + 1, al);
    }

    for (int al = min_al - 1; al >= 0; --al)
    {
        out[count++] = make_scan_single(0, 1, 63, al + 1, al);
        out[count++] = make_scan_single(1, 1, 63, al + 1, al);
        out[count++] = make_scan_single(2, 1, 63, al + 1, al);
    }

    return count;
}

bool decode_coefficients(const unsigned char *jpeg_data, unsigned long jpeg_size,
                         DecompressState *state, jvirt_barray_ptr **out_coeffs, int save_markers,
                         lukisan_jpeg_result *err_result)
{
    std::memset(&state->dinfo, 0, sizeof(state->dinfo));
    std::memset(&state->jerr, 0, sizeof(state->jerr));
    state->dinfo.err = jpegli_std_error(&state->jerr.pub);
    state->jerr.pub.error_exit = lukisan_error_exit;

    if (setjmp(state->jerr.jump_buffer))
    {
        fail(err_result, state->jerr.pub.msg_code,
             state->jerr.last_error_msg[0] != '\0' ? state->jerr.last_error_msg
                                                   : "jpegli coefficient decode failed");
        jpegli_destroy_decompress(&state->dinfo);
        state->active = false;
        return false;
    }

    jpegli_create_decompress(&state->dinfo);
    state->active = true;
    jpegli_mem_src(&state->dinfo, jpeg_data, jpeg_size);
    if (save_markers)
    {
        for (int marker = 0; marker < 16; ++marker)
        {
            jpegli_save_markers(&state->dinfo, JPEG_APP0 + marker, 0xFFFF);
        }
        jpegli_save_markers(&state->dinfo, JPEG_COM, 0xFFFF);
    }
    jpegli_read_header(&state->dinfo, TRUE);
    jvirt_barray_ptr *coeffs = jpegli_read_coefficients(&state->dinfo);
    if (coeffs == nullptr)
    {
        fail(err_result, LUKISAN_ERR_BAD_INPUT, "Failed to read quantized coefficients");
        jpegli_destroy_decompress(&state->dinfo);
        state->active = false;
        return false;
    }
    /* When the data runs out jpegli reads a fake EOI from a buffer of its own and
     * only warns, so the missing coefficients would silently become zeros. */
    const jpeg_source_mgr *src = state->dinfo.src;
    const auto next = reinterpret_cast<uintptr_t>(src->next_input_byte);
    const auto begin = reinterpret_cast<uintptr_t>(jpeg_data);
    if (src->bytes_in_buffer == 0 && (next < begin || next > begin + jpeg_size))
    {
        fail(err_result, LUKISAN_ERR_BAD_INPUT, "JPEG data is truncated");
        return false;
    }
    *out_coeffs = coeffs;
    return true;
}

CoeffBackup snapshot_coeffs(j_decompress_ptr dinfo, jvirt_barray_ptr *coef_arrays, int ncomps)
{
    CoeffBackup backup;
    backup.planes.resize(static_cast<size_t>(ncomps));
    backup.widths.resize(static_cast<size_t>(ncomps));
    backup.heights.resize(static_cast<size_t>(ncomps));
    for (int c = 0; c < ncomps; ++c)
    {
        const JDIMENSION w = dinfo->comp_info[c].width_in_blocks;
        const JDIMENSION h = dinfo->comp_info[c].height_in_blocks;
        const size_t row_elems = static_cast<size_t>(w) * DCTSIZE2;
        backup.widths[c] = w;
        backup.heights[c] = h;
        backup.planes[c].resize(row_elems * static_cast<size_t>(h));
        for (JDIMENSION by = 0; by < h; ++by)
        {
            JBLOCKARRAY row = (*dinfo->mem->access_virt_barray)(
                reinterpret_cast<j_common_ptr>(dinfo), coef_arrays[c], by, 1, FALSE);
            std::memcpy(&backup.planes[c][static_cast<size_t>(by) * row_elems], &row[0][0][0],
                        row_elems * sizeof(JCOEF));
        }
    }
    return backup;
}

void restore_coeffs(j_decompress_ptr dinfo, jvirt_barray_ptr *coef_arrays,
                    const CoeffBackup &backup)
{
    const int ncomps = static_cast<int>(backup.planes.size());
    for (int c = 0; c < ncomps; ++c)
    {
        const JDIMENSION w = backup.widths[c];
        const JDIMENSION h = backup.heights[c];
        const size_t row_elems = static_cast<size_t>(w) * DCTSIZE2;
        for (JDIMENSION by = 0; by < h; ++by)
        {
            JBLOCKARRAY row = (*dinfo->mem->access_virt_barray)(
                reinterpret_cast<j_common_ptr>(dinfo), coef_arrays[c], by, 1, TRUE);
            std::memcpy(&row[0][0][0], &backup.planes[c][static_cast<size_t>(by) * row_elems],
                        row_elems * sizeof(JCOEF));
        }
    }
}

/*
 * Repacks natural-order DCT coefficients with a candidate progressive script.
 * When `backup` is non-null, allocates thread-local virtual block arrays on
 * `dstinfo` instead of mutating `coef_arrays` so multiple trials can run in
 * parallel. Constructs nothing after setjmp, so longjmp never skips destructors.
 */
bool repack_coefficients(j_decompress_ptr dinfo, jvirt_barray_ptr *coef_arrays,
                         const lukisan_jpeg_config *config, int smoothing_factor,
                         const MarkerBlob *markers, const jpeg_scan_info *scans, int num_scans,
                         unsigned char **out_buf, unsigned long *out_size,
                         lukisan_jpeg_result *err_result, const CoeffBackup *backup = nullptr,
                         bool grayscale = false)
{
    unsigned char *volatile trial_buf = nullptr;
    unsigned long volatile trial_size = 0;
    struct jpeg_compress_struct dstinfo;
    jpeg_scan_info scan_infos[LUKISAN_JPEG_MAX_SCANS];
    jvirt_barray_ptr local_coeffs[4] = {};
    jvirt_barray_ptr single_coeff[4] = {};
    LukisanErrorManager jerr;
    std::memset(&dstinfo, 0, sizeof(dstinfo));
    std::memset(&jerr, 0, sizeof(jerr));
    const CompressGuard guard{&dstinfo, &trial_buf};

    dstinfo.err = jpegli_std_error(&jerr.pub);
    jerr.pub.error_exit = lukisan_error_exit;

    if (setjmp(jerr.jump_buffer))
    {
        fail(err_result, jerr.pub.msg_code,
             jerr.last_error_msg[0] != '\0' ? jerr.last_error_msg : "jpegli scan repack failed");
        return false;
    }

    jpegli_create_compress(&dstinfo);
    jpegli_mem_dest(&dstinfo, const_cast<unsigned char **>(&trial_buf),
                    const_cast<unsigned long *>(&trial_size));
    jpegli_copy_critical_parameters(dinfo, &dstinfo);
    if (grayscale)
    {
        /* Mirror jpegtran's jtransform_adjust_parameters for -grayscale: keep
         * only component 0 (Y) at 1x1 sampling and preserve its quant table. */
        const int sv_quant_tbl_no = dstinfo.comp_info[0].quant_tbl_no;
        dstinfo.input_components = 1;
        dstinfo.in_color_space = JCS_GRAYSCALE;
        jpegli_set_colorspace(&dstinfo, JCS_GRAYSCALE);
        dstinfo.comp_info[0].quant_tbl_no = sv_quant_tbl_no;
        dstinfo.comp_info[0].h_samp_factor = 1;
        dstinfo.comp_info[0].v_samp_factor = 1;
        for (int i = 0; i < NUM_QUANT_TBLS; ++i)
        {
            if (i != sv_quant_tbl_no)
            {
                dstinfo.quant_tbl_ptrs[i] = nullptr;
            }
        }
    }
    apply_marker_params(&dstinfo, config, smoothing_factor);
    if (markers != nullptr)
    {
        /* The optimizer copies the source markers verbatim. */
        dstinfo.write_JFIF_header = FALSE;
        dstinfo.write_Adobe_marker = FALSE;
    }

    if (num_scans > 0)
    {
        for (int i = 0; i < num_scans; ++i)
        {
            scan_infos[i] = scans[i];
        }
        dstinfo.scan_info = scan_infos;
        dstinfo.num_scans = num_scans;
    }
    jpegli_set_progressive_level(&dstinfo, config->progressive_level);

    if (backup != nullptr)
    {
        const int ncomps = dstinfo.num_components;
        if (ncomps < 1 || ncomps > 4 || backup->planes.size() != static_cast<size_t>(ncomps))
        {
            fail(err_result, LUKISAN_ERR_BAD_INPUT, "Invalid component count for coeff backup");
            return false;
        }
        for (int c = 0; c < ncomps; ++c)
        {
            const JDIMENSION w = backup->widths[c];
            const JDIMENSION h = backup->heights[c];
            local_coeffs[c] = (*dstinfo.mem->request_virt_barray)(
                reinterpret_cast<j_common_ptr>(&dstinfo), JPOOL_IMAGE, FALSE, w, h, h);
            const size_t row_elems = static_cast<size_t>(w) * DCTSIZE2;
            for (JDIMENSION by = 0; by < h; ++by)
            {
                JBLOCKARRAY row = (*dstinfo.mem->access_virt_barray)(
                    reinterpret_cast<j_common_ptr>(&dstinfo), local_coeffs[c], by, 1, TRUE);
                std::memcpy(&row[0][0][0], &backup->planes[c][static_cast<size_t>(by) * row_elems],
                            row_elems * sizeof(JCOEF));
            }
        }
        coef_arrays = local_coeffs;
    }
    else if (grayscale)
    {
        single_coeff[0] = coef_arrays[0];
        coef_arrays = single_coeff;
    }

    jpegli_write_coefficients(&dstinfo, coef_arrays);
    if (markers != nullptr)
    {
        for (const MarkerBlob *marker = markers; marker != nullptr; marker = marker->next)
        {
            jpegli_write_marker(&dstinfo, marker->marker, marker->data, marker->size);
        }
    }
    else if (!write_extra_markers(&dstinfo, config))
    {
        fail(err_result, LUKISAN_ERR_BAD_INPUT, "Invalid APP marker segments");
        return false;
    }
    jpegli_finish_compress(&dstinfo);
    jpegli_destroy_compress(&dstinfo);

    *out_buf = const_cast<unsigned char *>(trial_buf);
    trial_buf = nullptr;
    *out_size = trial_size;
    return true;
}

struct TrialResult {
    SearchKey key;
    unsigned char *buf = nullptr;
    unsigned long size = 0;
    bool ok = false;
    bool cached = false;
    lukisan_jpeg_result err = {};
};

void discard_trials(std::vector<TrialResult> &trials)
{
    for (TrialResult &t : trials)
    {
        if (t.buf != nullptr)
        {
            std::free(t.buf);
            t.buf = nullptr;
        }
    }
}

bool run_mozjpeg_search(j_decompress_ptr dinfo, jvirt_barray_ptr *coef_arrays,
                        const lukisan_jpeg_config *config, int smoothing_factor,
                        const MarkerBlob *markers, unsigned char **best_buf,
                        unsigned long *best_size, lukisan_jpeg_result *err_result,
                        bool grayscale = false)
{
    const int ncomps = grayscale ? 1 : dinfo->num_components;
    const CoeffBackup backup = snapshot_coeffs(dinfo, coef_arrays, ncomps);
    std::vector<std::pair<SearchKey, unsigned long>> cache;
    cache.reserve(24);

    const unsigned int hw_raw = std::thread::hardware_concurrency();
    const size_t hw_threads = hw_raw > 0 ? static_cast<size_t>(hw_raw) : 1;
    const size_t thread_limit = config->threads > 0
                                    ? std::min(hw_threads, static_cast<size_t>(config->threads))
                                    : hw_threads;
    const size_t total_pixels =
        static_cast<size_t>(dinfo->image_width) * static_cast<size_t>(dinfo->image_height);
    const size_t max_workers = (total_pixels >= 65536) ? std::min<size_t>(thread_limit, 4) : 1;

    auto find_cached = [&](const SearchKey &key, unsigned long *out_cost) -> bool {
        for (const auto &entry : cache)
        {
            if (entry.first == key)
            {
                *out_cost = entry.second;
                return true;
            }
        }
        return false;
    };

    /* Runs one trial; without `isolated` it reuses dinfo's virtual arrays. */
    auto run_trial = [&](TrialResult &t, const CoeffBackup *isolated) {
        t.ok = guarded(&t.err, [&] {
            jpeg_scan_info scans[LUKISAN_JPEG_MAX_SCANS];
            const int num_scans = build_mozjpeg_script(ncomps, t.key, scans);
            if (isolated == nullptr)
            {
                restore_coeffs(dinfo, coef_arrays, backup);
            }
            return repack_coefficients(dinfo, coef_arrays, config, smoothing_factor, markers, scans,
                                       num_scans, &t.buf, &t.size, &t.err, isolated, grayscale);
        });
    };

    /* Evaluates a batch of independent SearchKeys in parallel (slot 0 reuses
     * dinfo's virtual arrays on the calling thread; worker threads build
     * isolated arrays from `backup`). */
    auto eval_batch = [&](const std::vector<SearchKey> &keys, std::vector<TrialResult> *out) {
        out->assign(keys.size(), TrialResult{});
        std::vector<size_t> todo;
        todo.reserve(keys.size());
        for (size_t i = 0; i < keys.size(); ++i)
        {
            (*out)[i].key = keys[i];
            unsigned long cached_cost = 0;
            if (find_cached(keys[i], &cached_cost))
            {
                (*out)[i].size = cached_cost;
                (*out)[i].ok = true;
                (*out)[i].cached = true;
            }
            else
            {
                todo.push_back(i);
            }
        }
        if (todo.empty())
        {
            return;
        }
        if (todo.size() == 1 || max_workers <= 1)
        {
            for (const size_t idx : todo)
            {
                run_trial((*out)[idx], nullptr);
            }
            return;
        }

        for (size_t chunk_start = 0; chunk_start < todo.size(); chunk_start += max_workers)
        {
            const size_t chunk_end = std::min(todo.size(), chunk_start + max_workers);
            std::vector<std::thread> workers;
            workers.reserve(chunk_end - chunk_start - 1);
            for (size_t pos = chunk_start + 1; pos < chunk_end; ++pos)
            {
                TrialResult &t = (*out)[todo[pos]];
                try
                {
                    workers.emplace_back([&run_trial, &backup, &t] { run_trial(t, &backup); });
                }
                catch (...)
                {
                    /* No thread to be had, for example under a container's pid limit. */
                    run_trial(t, &backup);
                }
            }
            run_trial((*out)[todo[chunk_start]], nullptr);
            for (std::thread &worker : workers)
            {
                worker.join();
            }
        }
    };

    /* Commits one trial result in exact sequential order so cache, best_buf,
     * and tie-breaking are bit-identical to single-threaded evaluation. */
    auto commit_trial = [&](TrialResult &t, std::vector<TrialResult> &batch,
                            unsigned long *out_cost) -> bool {
        if (!t.ok)
        {
            *err_result = t.err;
            discard_trials(batch);
            return false;
        }
        if (!t.cached)
        {
            cache.push_back({t.key, t.size});
            if (t.size < *best_size)
            {
                std::free(*best_buf);
                *best_buf = t.buf;
                *best_size = t.size;
            }
            else
            {
                std::free(t.buf);
            }
            t.buf = nullptr;
        }
        *out_cost = t.size;
        return true;
    };

    auto pick_al_depth = [&](int max_al, int al_luma_fixed, int split_luma_fixed, bool for_chroma,
                             int *best_al) -> bool {
        *best_al = 0;
        unsigned long best_phase_cost = 0;
        int al = 0;
        while (al <= max_al)
        {
            std::vector<SearchKey> keys;
            for (size_t k = 0; k < max_workers && al + static_cast<int>(k) <= max_al; ++k)
            {
                const int cand_al = al + static_cast<int>(k);
                keys.push_back(for_chroma ? SearchKey{kDcAllInterleaved, al_luma_fixed,
                                                      split_luma_fixed, cand_al, 2}
                                          : SearchKey{kDcAllInterleaved, cand_al, 2, 0, 0});
            }
            std::vector<TrialResult> results;
            eval_batch(keys, &results);
            bool stopped = false;
            for (size_t k = 0; k < results.size(); ++k)
            {
                unsigned long cost = 0;
                if (!commit_trial(results[k], results, &cost))
                {
                    return false;
                }
                if (al + static_cast<int>(k) == 0)
                {
                    best_phase_cost = cost;
                }
                else if (cost < best_phase_cost)
                {
                    best_phase_cost = cost;
                    *best_al = al + static_cast<int>(k);
                }
                else
                {
                    stopped = true;
                    break;
                }
            }
            discard_trials(results);
            if (stopped)
            {
                break;
            }
            al += static_cast<int>(keys.size());
        }
        return true;
    };

    auto pick_split = [&](DcMode dc_mode, int al_luma, int split_luma, int al_chroma,
                          bool for_chroma, int *best_split) -> bool {
        auto make_key = [&](int split_idx) -> SearchKey {
            return for_chroma ? SearchKey{dc_mode, al_luma, split_luma, al_chroma, split_idx}
                              : SearchKey{dc_mode, al_luma, split_idx, 0, 0};
        };

        std::vector<TrialResult> wave1;
        eval_batch({make_key(0), make_key(1), make_key(2)}, &wave1);
        unsigned long best_cost = 0;
        if (!commit_trial(wave1[0], wave1, &best_cost))
        {
            return false;
        }
        *best_split = 0;
        for (int idx = 1; idx <= 2; ++idx)
        {
            unsigned long cost = 0;
            if (!commit_trial(wave1[static_cast<size_t>(idx)], wave1, &cost))
            {
                return false;
            }
            if (cost < best_cost)
            {
                best_cost = cost;
                *best_split = idx;
            }
        }
        /* Match jcmaster.c early exits over {2, 8, 5, 12, 18}. */
        if (*best_split == 0)
        {
            return true;
        }

        if (max_workers >= 3)
        {
            std::vector<TrialResult> wave2;
            eval_batch({make_key(3), make_key(4), make_key(5)}, &wave2);
            unsigned long cost = 0;
            if (!commit_trial(wave2[0], wave2, &cost))
            {
                return false;
            }
            if (cost < best_cost)
            {
                best_cost = cost;
                *best_split = 3;
            }
            if (*best_split != 2)
            {
                discard_trials(wave2);
                return true;
            }
            if (!commit_trial(wave2[1], wave2, &cost))
            {
                return false;
            }
            if (cost < best_cost)
            {
                best_cost = cost;
                *best_split = 4;
            }
            if (*best_split != 4)
            {
                discard_trials(wave2);
                return true;
            }
            if (!commit_trial(wave2[2], wave2, &cost))
            {
                return false;
            }
            if (cost < best_cost)
            {
                *best_split = 5;
            }
            return true;
        }

        std::vector<TrialResult> wave3;
        eval_batch({make_key(3)}, &wave3);
        unsigned long cost = 0;
        if (!commit_trial(wave3[0], wave3, &cost))
        {
            return false;
        }
        if (cost < best_cost)
        {
            best_cost = cost;
            *best_split = 3;
        }
        if (*best_split != 2)
        {
            return true;
        }

        std::vector<TrialResult> wave4;
        if (max_workers >= 2)
        {
            eval_batch({make_key(4), make_key(5)}, &wave4);
        }
        else
        {
            eval_batch({make_key(4)}, &wave4);
        }
        if (!commit_trial(wave4[0], wave4, &cost))
        {
            return false;
        }
        if (cost < best_cost)
        {
            best_cost = cost;
            *best_split = 4;
        }
        if (*best_split != 4)
        {
            discard_trials(wave4);
            return true;
        }
        if (wave4.size() > 1)
        {
            if (!commit_trial(wave4[1], wave4, &cost))
            {
                return false;
            }
            if (cost < best_cost)
            {
                *best_split = 5;
            }
            return true;
        }

        std::vector<TrialResult> wave5;
        eval_batch({make_key(5)}, &wave5);
        if (!commit_trial(wave5[0], wave5, &cost))
        {
            return false;
        }
        if (cost < best_cost)
        {
            *best_split = 5;
        }
        return true;
    };

    /* Phase 1: luma successive approximation depth (0..=3, split at 8). */
    int best_al_luma = 0;
    if (!pick_al_depth(kAlMaxLuma, 0, 0, false, &best_al_luma))
    {
        return false;
    }

    /* Phase 2: luma frequency split at best_al_luma. */
    int best_split_luma = 0;
    if (!pick_split(kDcAllInterleaved, best_al_luma, 0, 0, false, &best_split_luma))
    {
        return false;
    }

    if (ncomps == 1)
    {
        return true;
    }

    /* Phase 3: chroma successive approximation depth (0..=2, split at 8). */
    int best_al_chroma = 0;
    if (!pick_al_depth(kAlMaxChroma, best_al_luma, best_split_luma, true, &best_al_chroma))
    {
        return false;
    }

    /* Phase 4: chroma frequency split at best_al_chroma. */
    int best_split_chroma = 0;
    if (!pick_split(kDcAllInterleaved, best_al_luma, best_split_luma, best_al_chroma, true,
                    &best_split_chroma))
    {
        return false;
    }

    /* Phase 5: compare DC scan interleavings on the winning AC script. */
    std::vector<TrialResult> dc_wave;
    eval_batch(
        {{kDcLumaChromaPaired, best_al_luma, best_split_luma, best_al_chroma, best_split_chroma},
         {kDcAllSeparate, best_al_luma, best_split_luma, best_al_chroma, best_split_chroma}},
        &dc_wave);
    unsigned long dc_cost = 0;
    if (!commit_trial(dc_wave[0], dc_wave, &dc_cost))
    {
        return false;
    }
    if (!commit_trial(dc_wave[1], dc_wave, &dc_cost))
    {
        return false;
    }

    return true;
}

struct RgbConversion {
    jpeg_decompress_struct src;
    jpeg_compress_struct dst;
    LukisanErrorManager error;
    unsigned char *row;
    unsigned char *output;
    unsigned long output_size;
    bool src_active;
    bool dst_active;
};

struct FreeRgbConversion {
    void operator()(RgbConversion *state) const
    {
        if (state->dst_active)
            jpegli_destroy_compress(&state->dst);
        if (state->src_active)
            jpegli_destroy_decompress(&state->src);
        std::free(state->row);
        std::free(state->output);
        std::free(state);
    }
};

/* Re-encoding is only used when explicitly requested for an RGB JPEG. */
lukisan_jpeg_result convert_rgb_jpeg(const unsigned char *data, size_t size,
                                     j_decompress_ptr original,
                                     const lukisan_optimize_config *options)
{
    lukisan_jpeg_result result = {};
    const std::unique_ptr<RgbConversion, FreeRgbConversion> state(
        static_cast<RgbConversion *>(std::calloc(1, sizeof(RgbConversion))));
    if (state == nullptr)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Out of memory converting RGB JPEG");
        return result;
    }
    state->src.err = jpegli_std_error(&state->error.pub);
    state->error.pub.error_exit = lukisan_error_exit;
    state->dst.err = &state->error.pub;
    if (setjmp(state->error.jump_buffer))
    {
        fail(&result, state->error.pub.msg_code, state->error.last_error_msg);
    }
    else
    {
        state->src_active = true;
        jpegli_create_decompress(&state->src);
        jpegli_mem_src(&state->src, data, static_cast<unsigned long>(size));
        jpegli_read_header(&state->src, TRUE);
        state->src.out_color_space = JCS_RGB;
        jpegli_start_decompress(&state->src);

        state->dst_active = true;
        jpegli_create_compress(&state->dst);
        jpegli_mem_dest(&state->dst, &state->output, &state->output_size);
        state->dst.image_width = state->src.output_width;
        state->dst.image_height = state->src.output_height;
        state->dst.input_components = 3;
        state->dst.in_color_space = JCS_RGB;
        jpegli_set_defaults(&state->dst);
        state->dst.master->chroma_subsampling_set_by_cli = true;
        state->dst.master->force_yuv = true;
        jpegli_set_distance(&state->dst, jpegli_quality_to_distance(100), TRUE);
        apply_explicit_subsampling(&state->dst, LUKISAN_SS_444, 0.0f);
        if (!options->progressive_search && options->num_scans == 0)
        {
            jpegli_set_progressive_level(&state->dst, std::clamp(options->progressive_level, 0, 2));
        }
        state->dst.density_unit = original->density_unit;
        state->dst.X_density = original->X_density;
        state->dst.Y_density = original->Y_density;
        jpegli_start_compress(&state->dst, TRUE);
        for (jpeg_saved_marker_ptr marker = original->marker_list; marker != nullptr;
             marker = marker->next)
        {
            if (!keep_marker(marker, options, false) ||
                (marker->marker == JPEG_APP0 && marker_starts_with(marker, "JFIF\0", 5)) ||
                (marker->marker == JPEG_APP0 + 14 && marker_starts_with(marker, "Adobe", 5)))
            {
                continue;
            }
            jpegli_write_marker(&state->dst, marker->marker, marker->data, marker->data_length);
        }
        const size_t row_size = static_cast<size_t>(state->src.output_width) * 3;
        state->row = static_cast<unsigned char *>(std::malloc(row_size));
        if (state->row == nullptr)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT, "Out of memory converting RGB JPEG");
        }
        else
        {
            bool complete = true;
            while (state->src.output_scanline < state->src.output_height)
            {
                if (jpegli_read_scanlines(&state->src, &state->row, 1) != 1 ||
                    jpegli_write_scanlines(&state->dst, &state->row, 1) != 1)
                {
                    fail(&result, LUKISAN_ERR_BAD_INPUT, "Failed to convert RGB JPEG scanline");
                    complete = false;
                    break;
                }
            }
            if (complete)
            {
                jpegli_finish_decompress(&state->src);
                jpegli_finish_compress(&state->dst);
                result.success = LUKISAN_SUCCESS;
                result.data = state->output;
                result.size = state->output_size;
                state->output = nullptr;
            }
        }
    }
    return result;
}

lukisan_jpeg_result encode_image(const void *pixels, const lukisan_jpeg_config *config)
{
    lukisan_jpeg_result result;
    result.data = nullptr;
    result.size = 0;
    result.success = LUKISAN_ERROR;
    result.error_code = 0;
    std::memset(result.error_message, 0, LUKISAN_JPEG_ERR_MSG_LEN);

    if (pixels == nullptr || config == nullptr)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Invalid input, got nullptr");
        return result;
    }
    if (config->width <= 0 || config->height <= 0)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Image dimensions must be non-zero");
        return result;
    }
    if (config->width > 65500 || config->height > 65500)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Image dimensions must not exceed 65500");
        return result;
    }
    if (config->datatype != LUKISAN_DT_U8 && config->datatype != LUKISAN_DT_U16 &&
        config->datatype != LUKISAN_DT_F32)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Unsupported input data type");
        return result;
    }

    const J_COLOR_SPACE colorspace = to_jpeg_colorspace(config->colorspace);
    if (colorspace == JCS_UNKNOWN)
    {
        fail(&result, LUKISAN_ERR_BAD_COLORSPACE, "Unsupported colorspace");
        return result;
    }
    const int components = input_components(colorspace);
    if (components == 0)
    {
        fail(&result, LUKISAN_ERR_BAD_COLORSPACE, "Unsupported colorspace");
        return result;
    }
    if (config->rgb_colorspace)
    {
        if (colorspace == JCS_GRAYSCALE || colorspace == JCS_CMYK || colorspace == JCS_YCCK)
        {
            fail(&result, LUKISAN_ERR_BAD_COLORSPACE,
                 "RGB output requires a 3 or 4 channel RGB input");
            return result;
        }
    }
    if (config->xyb)
    {
        if (config->colorspace != LUKISAN_CS_RGB)
        {
            fail(&result, LUKISAN_ERR_BAD_COLORSPACE, "XYB output requires 3 channel RGB input");
            return result;
        }
        if (config->rgb_colorspace || config->std_quant || config->quant_luma != nullptr ||
            config->icc_len > 0 || config->sharp_yuv || config->cicp_transfer_function >= 0)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT,
                 "XYB cannot be combined with rgb, std_quant, quant tables, sharp_yuv, an ICC "
                 "profile or cicp_transfer_function");
            return result;
        }
    }
    if ((config->quant_luma != nullptr) != (config->quant_chroma != nullptr))
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Both quant_luma and quant_chroma must be provided");
        return result;
    }
    if (config->quant_luma != nullptr &&
        (config->std_quant || config->wasserstein_quant || config->psnr_target > 0.0f))
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT,
             "quant_tables cannot be combined with std_quant, wasserstein_quant or psnr_target");
        return result;
    }
    if (config->x_dpi > 65535 || config->y_dpi > 65535)
    {
        fail(&result, LUKISAN_ERR_BAD_DPI, "DPI values cannot exceed 65535");
        return result;
    }
    if (config->x_dpi < 0 || config->y_dpi < 0)
    {
        fail(&result, LUKISAN_ERR_BAD_DPI, "DPI values must be non-negative");
        return result;
    }
    if ((config->icc_len > 0 && config->icc == nullptr) ||
        (config->app_markers_len > 0 && config->app_markers == nullptr))
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Metadata pointer is null");
        return result;
    }
    if (config->icc_len > 0xffffffffull)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "ICC profile is too large");
        return result;
    }

    if (config->scans != nullptr)
    {
        if (config->num_scans <= 0 || config->num_scans > LUKISAN_JPEG_MAX_SCANS)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT, "Invalid scan script length");
            return result;
        }
        for (int scan_idx = 0; scan_idx < config->num_scans; ++scan_idx)
        {
            const lukisan_jpeg_scan &scan = config->scans[scan_idx];
            if (scan.num_components < 1 || scan.num_components > MAX_COMPS_IN_SCAN || scan.ss < 0 ||
                scan.se < scan.ss || scan.se >= DCTSIZE2 || scan.ah < 0 || scan.al < 0)
            {
                fail(&result, LUKISAN_ERR_BAD_INPUT, "Invalid scan script entry");
                return result;
            }
        }
    }

    int quality = config->quality;
    if (quality < 1 || quality > 100)
    {
        quality = 0;
    }
    float distance = config->distance;
    if (!std::isfinite(distance) || distance < 0.0f)
    {
        distance = -1.0f;
    }
    if (quality == 0 && distance < 0.0f && !(config->psnr_target > 0.0f))
    {
        quality = kDefaultQuality;
        distance = kDefaultDistance;
    }

    int progressive_level = config->progressive_level;
    if (progressive_level < 0 || progressive_level > 2)
    {
        progressive_level = kDefaultProgressiveLevel;
    }
    if (config->progressive_search)
    {
        if (config->scans != nullptr)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT,
                 "progressive_search cannot be combined with scan_script");
            return result;
        }
        if (progressive_level == 0)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT,
                 "progressive_search needs progressive_level greater than 0");
            return result;
        }
        if (config->psnr_target > 0.0f)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT,
                 "progressive_search cannot be combined with psnr_target");
            return result;
        }
    }
    int smoothing_factor = config->smoothing_factor;
    if (smoothing_factor < 0 || smoothing_factor > 100)
    {
        smoothing_factor = 0;
    }

    /* XYB row buffers live here, before setjmp: destructors do not run on longjmp. The
     * planes are padded to a multiple of the widest SIMD vector (64 floats). */
    const size_t xyb_rowlen = (static_cast<size_t>(config->width) + 63) / 64 * 64;
    hwy::AlignedFreeUniquePtr<float[]> xyb_rows;
    hwy::AlignedFreeUniquePtr<float[]> xyb_absorb;
    std::vector<float> xyb_lut;
    if (config->xyb)
    {
        xyb_rows = hwy::AllocateAligned<float>(6 * xyb_rowlen);
        xyb_absorb = hwy::AllocateAligned<float>(12 * 64);
        if (xyb_rows == nullptr || xyb_absorb == nullptr)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT, "Out of memory for the XYB buffers");
            return result;
        }
        std::memset(xyb_rows.get(), 0, 6 * xyb_rowlen * sizeof(float));
        std::memset(xyb_absorb.get(), 0, 12 * 64 * sizeof(float));
        jpegli::ComputePremulAbsorb(255.0f, xyb_absorb.get());
        if (config->datatype != LUKISAN_DT_F32)
        {
            fill_srgb_lut(&xyb_lut, config->datatype == LUKISAN_DT_U8 ? 256 : 65536);
        }
    }

    /* Everything below must survive longjmp, hence volatile. */
    unsigned char *volatile outbuffer = nullptr;
    unsigned long volatile outsize = 0;
    struct jpeg_compress_struct cinfo;
    /* Custom progressive script storage: plain data, alive until finish. */
    jpeg_scan_info scan_infos[LUKISAN_JPEG_MAX_SCANS];
    LukisanErrorManager jerr;
    std::memset(&cinfo, 0, sizeof(cinfo));
    std::memset(&jerr, 0, sizeof(jerr));
    const CompressGuard guard{&cinfo, &outbuffer};

    cinfo.err = jpegli_std_error(&jerr.pub);
    jerr.pub.error_exit = lukisan_error_exit;

    if (setjmp(jerr.jump_buffer))
    {
        result.success = LUKISAN_ERROR;
        result.error_code = jerr.pub.msg_code;
        strcopy(result.error_message,
                jerr.last_error_msg[0] != '\0' ? jerr.last_error_msg : "jpegli encoding failed");
        return result;
    }

    jpegli_create_compress(&cinfo);
    jpegli_mem_dest(&cinfo, const_cast<unsigned char **>(&outbuffer),
                    const_cast<unsigned long *>(&outsize));

    cinfo.image_width = static_cast<JDIMENSION>(config->width);
    cinfo.image_height = static_cast<JDIMENSION>(config->height);
    cinfo.input_components = components;
    cinfo.in_color_space = colorspace;

    if (config->xyb)
    {
        /* The XYB planes are computed here in floats and handed over as such. */
        jpegli_set_xyb_mode(&cinfo);
        jpegli_set_input_format(&cinfo, JPEGLI_TYPE_FLOAT, JPEGLI_NATIVE_ENDIAN);
    }
    else
    {
        jpegli_set_input_format(&cinfo, to_jpegli_datatype(config->datatype), JPEGLI_NATIVE_ENDIAN);
    }
    if (config->std_quant || config->quant_luma != nullptr)
    {
        /* Custom tables ride on the standard-table path so comp 1 and 2 share
         * table 1 and the scale comes from the linear distance mapping. */
        jpegli_use_standard_quant_tables(&cinfo);
    }
    {
        int transfer = config->cicp_transfer_function;
        if (transfer < 0)
        {
            transfer = (config->icc_len > 0)
                           ? cicp_transfer_function_from_icc(config->icc,
                                                             static_cast<size_t>(config->icc_len))
                           : kUnknownTransferFunction;
        }
        jpegli_set_cicp_transfer_function(&cinfo, transfer);
    }
    jpegli_set_defaults(&cinfo);
    /* jpegli-redux's jpeg_comp_master is malloc'ed without running the
     * constructor, so chroma_subsampling_set_by_cli keeps allocator garbage
     * and ApplyDistanceHeuristics reads it as a bool (undefined behaviour and
     * a random 4:2:0 choice). We set the factors explicitly below, so tell
     * jpegli the subsampling was chosen by us. */
    cinfo.master->chroma_subsampling_set_by_cli = true;
    if (config->rgb_colorspace)
    {
        jpegli_set_colorspace(&cinfo, JCS_RGB);
    }
    else if (config->force_yuv)
    {
        /* At quality 100 jpegli switches RGB input to an RGB JPEG on its own;
         * this keeps YCbCr instead. */
        cinfo.master->force_yuv = true;
    }

    if (config->aq_mode >= 0)
    {
        jpegli_set_adaptive_quantization_mode(&cinfo, config->aq_mode);
    }
    if (config->visual_energy_correction >= 0)
    {
        jpegli_enable_visual_energy_correction(&cinfo,
                                               config->visual_energy_correction ? TRUE : FALSE);
    }
    if (config->energy_based_rdoq >= 0)
    {
        jpegli_enable_energy_based_rdoq(&cinfo, config->energy_based_rdoq ? TRUE : FALSE);
    }
    jpegli_enable_wasserstein_quant(&cinfo, config->wasserstein_quant ? TRUE : FALSE);
    if (config->aq_scale >= 0.0f)
    {
        jpegli_set_adaptive_quantization_scale(&cinfo, config->aq_scale);
    }
    if (config->sharp_yuv)
    {
        jpegli_set_sharp_yuv(&cinfo, TRUE);
    }

    {
        float correction = config->color_shift_correction;
        if (config->xyb)
        {
            correction = 0.0f; /* unused by the XYB quant tables */
        }
        else if (!std::isfinite(correction) || correction < 0.0f)
        {
            correction = auto_color_shift_correction(pixels, config, components);
        }
        else
        {
            correction = std::min(1.0f, std::max(0.0f, correction));
        }
        jpegli_set_color_shift_correction(&cinfo, correction);
    }

    const float heuristic_distance = quality > 0 ? jpegli_quality_to_distance(quality) : distance;
    /* Factors must be set before jpegli_set_distance: SetQuantMatrices only
     * applies the 4:2:0 quant rescaling when it already sees 2x2 luma. */
    if (config->xyb)
    {
        apply_xyb_subsampling(&cinfo, config->subsampling);
    }
    else
    {
        apply_explicit_subsampling(&cinfo, config->subsampling, heuristic_distance);
    }

    if (config->psnr_target > 0.0f)
    {
        const float tolerance = config->psnr_tolerance > 0.0f ? config->psnr_tolerance : 0.01f;
        const float min_distance =
            config->psnr_min_distance > 0.0f ? config->psnr_min_distance : 0.1f;
        const float max_distance =
            config->psnr_max_distance > 0.0f ? config->psnr_max_distance : 25.0f;
        jpegli_set_psnr(&cinfo, config->psnr_target, tolerance, min_distance, max_distance);
    }
    else if (quality > 0)
    {
        jpegli_set_distance(&cinfo, jpegli_quality_to_distance(quality), TRUE);
    }
    else
    {
        jpegli_set_distance(&cinfo, distance, TRUE);
    }

    /* Again: the quality-100 heuristic may have switched to RGB, which needs 1x1. */
    if (config->xyb)
    {
        apply_xyb_subsampling(&cinfo, config->subsampling);
    }
    else
    {
        apply_explicit_subsampling(&cinfo, config->subsampling, heuristic_distance);
    }

    if (config->quant_luma != nullptr && config->quant_chroma != nullptr)
    {
        /* After set_distance, which has just written the tables we replace. The
         * Rust side rejects psnr_target, whose search would rebuild them. */
        apply_custom_quant_table(&cinfo, 0, config->quant_luma, heuristic_distance);
        apply_custom_quant_table(&cinfo, 1, config->quant_chroma, heuristic_distance);
    }

    if (config->scans != nullptr)
    {
        for (int scan_idx = 0; scan_idx < config->num_scans; ++scan_idx)
        {
            const lukisan_jpeg_scan &in = config->scans[scan_idx];
            jpeg_scan_info &out = scan_infos[scan_idx];
            std::memset(&out, 0, sizeof(out));
            out.comps_in_scan = in.num_components;
            for (int comp = 0; comp < in.num_components; ++comp)
            {
                out.component_index[comp] = in.components[comp];
            }
            out.Ss = in.ss;
            out.Se = in.se;
            out.Ah = in.ah;
            out.Al = in.al;
        }
        cinfo.scan_info = scan_infos;
        cinfo.num_scans = config->num_scans;
    }

    jpegli_set_progressive_level(&cinfo, progressive_level);
    apply_marker_params(&cinfo, config, smoothing_factor);
    if (config->xyb)
    {
        cinfo.write_JFIF_header = FALSE; /* the samples are not YCbCr */
    }

    jpegli_start_compress(&cinfo, TRUE);

    if (!write_extra_markers(&cinfo, config))
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Invalid APP marker segments");
        return result;
    }

    const size_t sample_size = bytes_per_sample(config->datatype);
    const size_t row_bytes =
        static_cast<size_t>(config->width) * static_cast<size_t>(components) * sample_size;
    const auto *base = static_cast<const unsigned char *>(pixels);
    const size_t batch = std::clamp<size_t>(static_cast<size_t>(DCTSIZE) *
                                                static_cast<size_t>(cinfo.max_v_samp_factor),
                                            1, static_cast<size_t>(DCTSIZE) * MAX_SAMP_FACTOR);
    JSAMPROW row_ptrs[DCTSIZE * MAX_SAMP_FACTOR];
    if (config->xyb)
    {
        /* sRGB -> linear -> XYB -> [0, 1] floats, one row at a time, as cjpegli does. */
        float *const plane0 = xyb_rows.get();
        float *const plane1 = plane0 + xyb_rowlen;
        float *const plane2 = plane1 + xyb_rowlen;
        float *const interleaved = plane2 + xyb_rowlen;
        const size_t width = static_cast<size_t>(config->width);
        while (cinfo.next_scanline < cinfo.image_height)
        {
            load_linear_row(base + static_cast<size_t>(cinfo.next_scanline) * row_bytes,
                            config->datatype, width, xyb_lut, plane0, plane1, plane2);
            jpegli::LinearRGBRowToXYB(plane0, plane1, plane2, xyb_absorb.get(), width);
            jpegli::ScaleXYBRow(plane0, plane1, plane2, width);
            for (size_t x = 0; x < width; ++x)
            {
                interleaved[3 * x + 0] = plane0[x];
                interleaved[3 * x + 1] = plane1[x];
                interleaved[3 * x + 2] = plane2[x];
            }
            JSAMPROW row[] = {reinterpret_cast<JSAMPROW>(interleaved)};
            if (jpegli_write_scanlines(&cinfo, row, 1) == 0)
            {
                fail(&result, LUKISAN_ERR_BAD_INPUT, "jpegli_write_scanlines made no progress");
                return result;
            }
        }
    }
    while (!config->xyb && cinfo.next_scanline < cinfo.image_height)
    {
        const size_t y = static_cast<size_t>(cinfo.next_scanline);
        const size_t n = std::min(batch, static_cast<size_t>(cinfo.image_height) - y);
        for (size_t k = 0; k < n; ++k)
        {
            const unsigned char *row = base + (y + k) * row_bytes;
            row_ptrs[k] = const_cast<JSAMPROW>(reinterpret_cast<const JSAMPLE *>(row));
        }
        const JDIMENSION written =
            jpegli_write_scanlines(&cinfo, row_ptrs, static_cast<JDIMENSION>(n));
        if (written == 0)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT, "jpegli_write_scanlines made no progress");
            return result;
        }
    }

    const J_COLOR_SPACE encoded_colorspace = cinfo.jpeg_color_space;
    const int encoded_components = cinfo.num_components;

    jpegli_finish_compress(&cinfo);
    jpegli_destroy_compress(&cinfo);

    unsigned char *best_buf = const_cast<unsigned char *>(outbuffer);
    outbuffer = nullptr;
    unsigned long best_size = outsize;
    DecompressState search_state;
    jvirt_barray_ptr *search_coeffs = nullptr;
    if (config->progressive_search &&
        (encoded_components == 1 || (encoded_components == 3 && encoded_colorspace == JCS_YCbCr)))
    {
        if (!guarded(&result, [&] {
                return decode_coefficients(best_buf, best_size, &search_state, &search_coeffs, 0,
                                           &result);
            }))
        {
            if (best_buf != nullptr)
            {
                std::free(best_buf);
            }
            return result;
        }
        search_state.dinfo.jpeg_color_space = encoded_colorspace;
        if (!guarded(&result, [&] {
                return run_mozjpeg_search(&search_state.dinfo, search_coeffs, config,
                                          smoothing_factor, nullptr, &best_buf, &best_size,
                                          &result);
            }))
        {
            if (best_buf != nullptr)
            {
                std::free(best_buf);
            }
            return result;
        }
    }

    result.success = LUKISAN_SUCCESS;
    result.data = best_buf;
    result.size = static_cast<size_t>(best_size);
    result.error_code = 0;
    return result;
}

/*
 * Losslessly re-encodes a JPEG. Reads the quantized coefficients and markers
 * of the source, then writes them back with optimized Huffman tables and the
 * smallest progressive script found by the mozjpeg-style search. Decoded
 * pixels are unchanged, and markers (ICC, Exif, XMP, comments) are copied
 * verbatim.
 */
lukisan_jpeg_result optimize_image(const unsigned char *data, size_t size,
                                   const lukisan_optimize_config *options)
{
    const lukisan_optimize_config defaults = {1, 2, nullptr, 0, 1, 0, 1, 1, 1, 1, 0, 0, 0};
    if (options == nullptr)
    {
        options = &defaults;
    }
    lukisan_jpeg_result result;
    result.data = nullptr;
    result.size = 0;
    result.success = LUKISAN_ERROR;
    result.error_code = 0;
    std::memset(result.error_message, 0, LUKISAN_JPEG_ERR_MSG_LEN);

    if (options->convert_rgb && options->grayscale)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Cannot combine RGB conversion and grayscale");
        return result;
    }

    if (data == nullptr || size < 4)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Invalid input, empty or missing JPEG data");
        return result;
    }
    if (data[0] != 0xff || data[1] != 0xd8)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Input is not a JPEG file");
        return result;
    }

    DecompressState state;
    jvirt_barray_ptr *coef_arrays = nullptr;
    if (!decode_coefficients(data, static_cast<unsigned long>(size), &state, &coef_arrays, 1,
                             &result))
    {
        return result;
    }

    const int ncomps = state.dinfo.num_components;
    if (ncomps != 1 && ncomps != 3)
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT,
             "Only grayscale and three-component JPEGs can be optimized");
        return result;
    }
    if (ncomps == 3 && state.dinfo.jpeg_color_space != JCS_YCbCr)
    {
        if (state.dinfo.jpeg_color_space == JCS_RGB && options->convert_rgb && !options->grayscale)
        {
            if (has_xyb_icc(state.dinfo.marker_list))
            {
                /* The samples are XYB, not RGB: converting them as RGB would wreck the colours. */
                fail(&result, LUKISAN_ERR_BAD_INPUT, "XYB JPEGs cannot be converted to YCbCr");
                return result;
            }
            lukisan_jpeg_result converted = convert_rgb_jpeg(data, size, &state.dinfo, options);
            if (!converted.success)
                return converted;
            lukisan_optimize_config next = *options;
            next.convert_rgb = 0;
            lukisan_jpeg_result optimized =
                lukisan_jpeg_optimize(converted.data, converted.size, &next);
            if (!optimized.success)
            {
                std::free(converted.data);
                return optimized;
            }
            if (options->progressive_search == 0 || optimized.size < converted.size)
            {
                std::free(converted.data);
                return optimized;
            }
            std::free(optimized.data);
            return converted;
        }
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Only YCbCr JPEGs can be optimized");
        return result;
    }
    const bool grayscale = options->grayscale != 0;
    if (grayscale && (state.dinfo.comp_info[0].h_samp_factor != state.dinfo.max_h_samp_factor ||
                      state.dinfo.comp_info[0].v_samp_factor != state.dinfo.max_v_samp_factor))
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Cannot convert subsampled luma JPEG to grayscale");
        return result;
    }

    MarkerBlob *markers = nullptr;
    if (!capture_markers(&state.dinfo, options, &markers))
    {
        fail(&result, LUKISAN_ERR_BAD_INPUT, "Out of memory while copying markers");
        return result;
    }

    lukisan_jpeg_config config;
    std::memset(&config, 0, sizeof(config));
    config.width = static_cast<int>(state.dinfo.image_width);
    config.height = static_cast<int>(state.dinfo.image_height);
    config.optimize_coding = options->optimize_huffman != 0;
    config.restart_interval = options->restart_interval;
    config.progressive_level = options->progressive_level;
    config.write_jfif = -1;
    config.density_unit = -1;
    config.threads = options->threads;

    unsigned char *best_buf = nullptr;
    unsigned long best_size = static_cast<unsigned long>(-1);
    bool ok = false;
    if (options->progressive_search != 0)
    {
        ok = guarded(&result, [&] {
            return run_mozjpeg_search(&state.dinfo, coef_arrays, &config, 0, markers, &best_buf,
                                      &best_size, &result, grayscale);
        });
    }
    else
    {
        const int num_scans = options->num_scans;
        jpeg_scan_info scan_infos[LUKISAN_JPEG_MAX_SCANS];
        bool valid = num_scans >= 0 && num_scans <= LUKISAN_JPEG_MAX_SCANS &&
                     (num_scans == 0 || options->scans != nullptr);
        for (int i = 0; valid && i < num_scans; ++i)
        {
            const lukisan_jpeg_scan &scan = options->scans[i];
            valid = scan.num_components >= 1 && scan.num_components <= MAX_COMPS_IN_SCAN &&
                    scan.ss >= 0 && scan.se >= scan.ss && scan.se < DCTSIZE2 && scan.ah >= 0 &&
                    scan.al >= 0;
            if (!valid)
            {
                break;
            }
            std::memset(&scan_infos[i], 0, sizeof(jpeg_scan_info));
            scan_infos[i].comps_in_scan = scan.num_components;
            for (int c = 0; c < 4; ++c)
            {
                scan_infos[i].component_index[c] = scan.components[c];
            }
            scan_infos[i].Ss = scan.ss;
            scan_infos[i].Se = scan.se;
            scan_infos[i].Ah = scan.ah;
            scan_infos[i].Al = scan.al;
        }
        if (!valid)
        {
            free_markers(markers);
            fail(&result, LUKISAN_ERR_BAD_INPUT, "Invalid scan script");
            return result;
        }
        ok = guarded(&result, [&] {
            return repack_coefficients(&state.dinfo, coef_arrays, &config, 0, markers,
                                       num_scans > 0 ? scan_infos : nullptr, num_scans, &best_buf,
                                       &best_size, &result, nullptr, grayscale);
        });
    }
    free_markers(markers);
    if (!ok)
    {
        if (best_buf != nullptr)
        {
            std::free(best_buf);
        }
        return result;
    }

    if (options->convert_rgb && best_size >= size)
    {
        std::free(best_buf);
        best_buf = static_cast<unsigned char *>(std::malloc(size));
        if (best_buf == nullptr)
        {
            fail(&result, LUKISAN_ERR_BAD_INPUT, "Out of memory copying JPEG");
            return result;
        }
        std::memcpy(best_buf, data, size);
        best_size = static_cast<unsigned long>(size);
    }

    result.success = LUKISAN_SUCCESS;
    result.data = best_buf;
    result.size = static_cast<size_t>(best_size);
    result.error_code = 0;
    return result;
}

} // namespace

extern "C" lukisan_jpeg_result lukisan_jpeg_encode(const void *pixels,
                                                   const lukisan_jpeg_config *config)
{
    lukisan_jpeg_result result = {};
    guarded(&result, [&] {
        result = encode_image(pixels, config);
        return true;
    });
    return result;
}

extern "C" lukisan_jpeg_result lukisan_jpeg_optimize(const unsigned char *data, size_t size,
                                                     const lukisan_optimize_config *options)
{
    lukisan_jpeg_result result = {};
    guarded(&result, [&] {
        result = optimize_image(data, size, options);
        return true;
    });
    return result;
}

extern "C" void lukisan_jpeg_free_result(lukisan_jpeg_result result)
{
    if (result.data != nullptr)
    {
        std::free(result.data);
    }
}

extern "C" float lukisan_jpeg_quality_to_distance(int quality)
{
    int clamped = quality;
    if (clamped < 1)
    {
        clamped = 1;
    }
    else if (clamped > 100)
    {
        clamped = 100;
    }
    return jpegli_quality_to_distance(clamped);
}

extern "C" void lukisan_jpeg_get_version(lukisan_jpeg_version *out_version)
{
    if (out_version == nullptr)
    {
        return;
    }
    /* Keep in sync with lib/CMakeLists.txt (JPEGLI_MAJOR/MINOR/PATCH_VERSION). */
    out_version->major = 0;
    out_version->minor = 2;
    out_version->patch = 0;
    out_version->libjpeg_version = JPEG_LIB_VERSION;
}
