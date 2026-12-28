//! Integration tests for pure-Rust lukisan encoders, optimizers, metrics, and estimators.

use lukisan::{
    Error, JpegOptimizeOptions, PngOptimizeOptions, encode_fast_lossless, encode_jhm17,
    encode_jpeg, encode_jxl, encode_libaom, encode_maroontree, encode_png, encode_tiff,
    encode_webp, estimate_avif_quality, estimate_avif_quality_file, estimate_jpeg_quality,
    estimate_jpeg_quality_file, estimate_webp_quantizers, estimate_webp_quantizers_file, jhm17,
    jpegli, jxl, libaom, maroontree, optimize_jpeg, optimize_png, png, ssimulacra2,
    ssimulacra2_gray, tiff, transcode_jpeg_lossless, webp,
};

fn rgb8(width: usize, height: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            out.push(((x * 5 + y * 3) & 0xFF) as u8);
            out.push((((x * 7) ^ (y * 11)) & 0xFF) as u8);
            out.push((((x + y) * 2) & 0xFF) as u8);
        }
    }
    out
}

fn gray8(width: usize, height: usize) -> Vec<u8> {
    (0..width * height)
        .map(|i| (((i * 13) ^ (i >> 3)) & 0xFF) as u8)
        .collect()
}

#[test]
fn encodes_all_formats_from_raw_pixels() {
    let (w, h) = (32, 32);
    let pixels = rgb8(w, h);

    let jxl_bytes = encode_jxl(
        &pixels,
        w,
        h,
        &jxl::JxlOptions::default().with_distance(1.5),
    )
    .expect("jxl encode");
    assert!(jxl_bytes.starts_with(b"\xff\x0a") || jxl_bytes.starts_with(b"\x00\x00"));

    let fl_bytes =
        encode_fast_lossless(&pixels, w, h, &jxl::FastLosslessOptions::default()).expect("fl");
    assert!(fl_bytes.starts_with(b"\xff\x0a") || fl_bytes.starts_with(b"\x00\x00"));

    let jpeg_bytes = encode_jpeg(
        &pixels,
        w,
        h,
        &jpegli::JpegOptions::default().with_quality(85),
    )
    .expect("jpeg");
    assert!(jpeg_bytes.starts_with(b"\xff\xd8"));

    let transcoded =
        transcode_jpeg_lossless(&jpeg_bytes, &jxl::TranscodeOptions::default()).expect("transcode");
    assert!(transcoded.starts_with(b"\x00\x00") || transcoded.starts_with(b"\xff\x0a"));

    let jhm17_bytes = encode_jhm17(
        &pixels,
        w,
        h,
        &jhm17::Jhm17Options::default().with_quality(90),
    )
    .expect("jhm17");
    assert!(jhm17_bytes.starts_with(b"\xff\xd8"));

    let maroontree_bytes = encode_maroontree(
        &pixels,
        w,
        h,
        &maroontree::MaroontreeOptions::default()
            .with_quality(65)
            .with_speed(maroontree::Speed::Fast),
    )
    .expect("maroontree");
    assert_eq!(&maroontree_bytes[4..12], b"ftypavif");

    let libaom_bytes = encode_libaom(
        &pixels,
        w,
        h,
        &libaom::LibaomOptions::default()
            .with_quality(65)
            .with_speed(8),
    )
    .expect("libaom");
    assert_eq!(&libaom_bytes[4..12], b"ftypavif");

    let png_bytes = encode_png(
        &pixels,
        w,
        h,
        &png::PngOptions::default().with_compression(1),
    )
    .expect("png");
    assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let tiff_bytes = encode_tiff(&pixels, w, h, &tiff::TiffOptions::default()).expect("tiff");
    assert!(tiff_bytes.starts_with(b"II*\0") || tiff_bytes.starts_with(b"MM\0*"));

    let webp_bytes = encode_webp(
        &pixels,
        w,
        h,
        &webp::WebpOptions::default().with_quality(80.0),
    )
    .expect("webp");
    assert_eq!(&webp_bytes[0..4], b"RIFF");
    assert_eq!(&webp_bytes[8..12], b"WEBP");
}

#[test]
fn encoding_is_deterministic() {
    let (w, h) = (24, 24);
    let pixels = rgb8(w, h);
    let a = encode_jpeg(
        &pixels,
        w,
        h,
        &jpegli::JpegOptions::default().with_quality(82),
    )
    .expect("jpeg a");
    let b = encode_jpeg(
        &pixels,
        w,
        h,
        &jpegli::JpegOptions::default().with_quality(82),
    )
    .expect("jpeg b");
    assert_eq!(a, b);
}

#[test]
fn tiff_accepts_signed_and_32bit_and_float_samples() {
    let (w, h) = (8, 8);
    let i16_data: Vec<i16> = (0..w * h).map(|i| (i as i16) * 100 - 3000).collect();
    let u32_data: Vec<u32> = (0..w * h).map(|i| (i as u32) * 100_000).collect();
    let f32_data: Vec<f32> = (0..w * h * 3).map(|i| (i as f32) / 192.0).collect();

    assert!(
        encode_tiff(
            &i16_data,
            w,
            h,
            &tiff::TiffOptions::new(tiff::TiffFormat::Gray).with_bit_depth(16),
        )
        .is_ok()
    );
    assert!(
        encode_tiff(
            &u32_data,
            w,
            h,
            &tiff::TiffOptions::new(tiff::TiffFormat::Gray)
                .with_bit_depth(32)
                .with_compression(tiff::TiffCompression::None),
        )
        .is_ok()
    );
    assert!(
        encode_tiff(
            &f32_data,
            w,
            h,
            &tiff::TiffOptions::new(tiff::TiffFormat::Rgb).with_bit_depth(32),
        )
        .is_ok()
    );

    let with_predictor = tiff::TiffOptions {
        predictor: Some(true),
        ..tiff::TiffOptions::new(tiff::TiffFormat::Rgb).with_bit_depth(32)
    };
    assert!(matches!(
        encode_tiff(&f32_data, w, h, &with_predictor),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn gray_ssimulacra2_matches_repeated_rgb() {
    let repeat = |gray: &[u8]| -> Vec<u8> { gray.iter().flat_map(|&v| [v; 3]).collect() };
    // Every scale count, and widths around the 16-sample blocks.
    for (w, h) in [(8, 8), (9, 17), (31, 33), (48, 65), (129, 100), (300, 257)] {
        let gray: Vec<u8> = (0..w * h).map(|i| (i % w * 3 + i / w * 5) as u8).collect();
        let distorted: Vec<u8> = gray.iter().map(|v| v / 32 * 32).collect();
        let score = ssimulacra2_gray(&gray, &distorted, w, h).expect("gray");
        let rgb = ssimulacra2(&repeat(&gray), &repeat(&distorted), w, h).expect("rgb");
        assert!((score - rgb).abs() < 0.05, "{w}x{h}: {score} vs {rgb}");
        assert_eq!(ssimulacra2_gray(&gray, &gray, w, h).expect("same"), 100.0);
    }
}

#[test]
fn optimizers_and_metrics_and_estimators_work() {
    let (w, h) = (32, 32);
    let pixels = rgb8(w, h);
    let distorted: Vec<u8> = pixels.iter().map(|b| b ^ 1).collect();

    let score = ssimulacra2(&pixels, &pixels, w, h).expect("identical ssimu2");
    assert!((score - 100.0).abs() < 1e-6);
    let dist_score = ssimulacra2(&pixels, &distorted, w, h).expect("distorted ssimu2");
    assert!(dist_score < 100.0);

    let png_bytes = encode_png(
        &pixels,
        w,
        h,
        &png::PngOptions::default().with_compression(1),
    )
    .expect("png");
    let opt_png = optimize_png(&png_bytes, &PngOptimizeOptions::default().with_level(1))
        .expect("optimize png");
    assert!(opt_png.len() <= png_bytes.len());

    let jpeg_bytes = encode_jpeg(
        &pixels,
        w,
        h,
        &jpegli::JpegOptions::default().with_quality(85),
    )
    .expect("jpeg");
    let opt_jpeg = optimize_jpeg(&jpeg_bytes, &JpegOptimizeOptions::default()).expect("opt jpeg");
    assert!(opt_jpeg.len() <= jpeg_bytes.len());

    let avif_bytes = encode_libaom(
        &pixels,
        w,
        h,
        &libaom::LibaomOptions::default()
            .with_quality(65)
            .with_speed(8),
    )
    .expect("libaom");
    let webp_bytes = encode_webp(
        &pixels,
        w,
        h,
        &webp::WebpOptions::default().with_quality(80.0),
    )
    .expect("webp");

    let jpeg_est = estimate_jpeg_quality(&jpeg_bytes).expect("jpeg est");
    assert_eq!(jpeg_est.quality, Some(85));
    let avif_est =
        estimate_avif_quality(&avif_bytes, libaom::AvifEncoder::Libaom, libaom::Tune::Iq)
            .expect("avif est");
    assert_eq!(avif_est.quality, (64, 65));
    let webp_est = estimate_webp_quantizers(&webp_bytes).expect("webp est");
    assert!(webp_est.quality.is_some_and(|q| (q - 80.0).abs() < 0.5));

    let temp = std::env::temp_dir().join(format!("lukisan_test_{}", std::process::id()));
    std::fs::create_dir_all(&temp).expect("mkdir temp");
    let jpeg_path = temp.join("sample.jpg");
    let avif_path = temp.join("sample.avif");
    let webp_path = temp.join("sample.webp");
    std::fs::write(&jpeg_path, &jpeg_bytes).expect("write jpeg");
    std::fs::write(&avif_path, &avif_bytes).expect("write avif");
    std::fs::write(&webp_path, &webp_bytes).expect("write webp");

    assert_eq!(
        estimate_jpeg_quality_file(&jpeg_path)
            .expect("jpeg file est")
            .quality,
        Some(85)
    );
    assert_eq!(
        estimate_avif_quality_file(&avif_path, libaom::AvifEncoder::Libaom, libaom::Tune::Iq)
            .expect("avif file est")
            .quality,
        (64, 65)
    );
    assert!(
        estimate_webp_quantizers_file(&webp_path)
            .expect("webp file est")
            .quality
            .is_some_and(|q| (q - 80.0).abs() < 0.5)
    );

    let missing = estimate_jpeg_quality_file(temp.join("missing.jpg"));
    assert!(matches!(missing, Err(Error::Io { .. })));
    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn rejects_invalid_options_and_lengths() {
    let pixels = gray8(16, 16);
    assert!(matches!(
        encode_jxl(
            &pixels,
            16,
            16,
            &jxl::JxlOptions::new(jxl::JxlFormat::Gray8).with_quality(0.0),
        ),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_jxl(
            &pixels[..10],
            16,
            16,
            &jxl::JxlOptions::new(jxl::JxlFormat::Gray8),
        ),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_jpeg(
            &pixels,
            16,
            16,
            &jpegli::JpegOptions {
                rgb: Some(true),
                yuv: Some(true),
                ..jpegli::JpegOptions::new(jpegli::JpegFormat::Gray)
            },
        ),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_maroontree(
            &pixels,
            16,
            16,
            &maroontree::MaroontreeOptions {
                codec: maroontree::MaroontreeCodec::Av2,
                cdef: Some(true),
                ..maroontree::MaroontreeOptions::new(maroontree::MaroontreeFormat::Gray)
            },
        ),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn png_pack_gray_uses_native_depth_or_luminance_sorted_palette() {
    let (w, h) = (13, 5);
    let make =
        |shades: &[u8]| -> Vec<u8> { (0..w * h).map(|i| shades[i % shades.len()]).collect() };

    // Exact uniform shades stay Grayscale (colour type 0) at 1, 2, and 4 bits.
    for (shades, expected_depth) in [
        (vec![0u8, 255], 1u8),
        (vec![0u8, 85, 170, 255], 2u8),
        ((0u8..16).map(|i| i * 17).collect::<Vec<_>>(), 4u8),
    ] {
        let pixels = make(&shades);
        let opts = png::PngOptions::new(png::PngFormat::Gray).with_pack_gray(true);
        let out = encode_png(&pixels, w, h, &opts).expect("packed uniform gray");
        assert_eq!(&out[24..26], &[expected_depth, 0]);
        assert!(!out.windows(4).any(|chunk| chunk == b"PLTE"));
    }

    // Non-uniform shades (like Lloyd-Max centroids) become Indexed (colour type 3) with a
    // luminance-sorted PLTE chunk at 1, 2, or 4 bits.
    for (shades, expected_depth) in [
        (vec![200u8, 12], 1u8),
        (vec![240u8, 15, 90, 180], 2u8),
        ((0u8..10).map(|i| i * 23 + 7).collect::<Vec<_>>(), 4u8),
    ] {
        let pixels = make(&shades);
        let opts = png::PngOptions::new(png::PngFormat::Gray)
            .with_pack_gray(true)
            .with_color(png::PngColor::Srgb);
        let out = encode_png(&pixels, w, h, &opts).expect("packed indexed gray");
        assert_eq!(&out[24..26], &[expected_depth, 3]);
        let cicp_pos = out.windows(4).position(|c| c == b"cICP").expect("cICP");
        let plte_pos = out.windows(4).position(|c| c == b"PLTE").expect("PLTE");
        assert!(cicp_pos < plte_pos);
        // PLTE entries are sorted ascending by shade.
        let mut sorted = shades.clone();
        sorted.sort_unstable();
        let plte_len = u32::from_be_bytes(out[plte_pos - 4..plte_pos].try_into().unwrap()) as usize;
        assert_eq!(plte_len, sorted.len() * 3);
        let expected_plte: Vec<u8> = sorted.iter().flat_map(|&v| [v, v, v]).collect();
        assert_eq!(&out[plte_pos + 4..plte_pos + 4 + plte_len], &expected_plte);
    }

    // More than 16 distinct shades stay 8-bit Grayscale.
    let many = make(&(0u8..17).map(|i| i * 15).collect::<Vec<_>>());
    let opts = png::PngOptions::new(png::PngFormat::Gray).with_pack_gray(true);
    let out = encode_png(&many, w, h, &opts).expect("8-bit gray");
    assert_eq!(&out[24..26], &[8, 0]);

    // Transparent colour key keeps 8-bit Grayscale so tRNS stays exact.
    let two = make(&[0, 255]);
    let opts = png::PngOptions {
        transparent_color: Some(png::TransparentColor::Gray(255)),
        ..png::PngOptions::new(png::PngFormat::Gray).with_pack_gray(true)
    };
    let out = encode_png(&two, w, h, &opts).expect("transparent gray");
    assert_eq!(&out[24..26], &[8, 0]);
}
