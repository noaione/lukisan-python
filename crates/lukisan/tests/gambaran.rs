#![cfg(feature = "gambaran")]

//! Integration tests for encoding `gambaran_dasar` `Raster` and `Picture` images.

use gambaran_dasar::color::Cicp;
use gambaran_dasar::raster::{Picture, Raster};
use lukisan::Error;
use lukisan::gambaran::{
    GambaranImage, encode_jhm17, encode_jpeg, encode_jxl, encode_libaom, encode_maroontree,
    encode_png, encode_tiff, encode_webp,
};
use lukisan::{jhm17, jpegli, jxl, libaom, maroontree, png, tiff, webp};

fn rgb_raster(width: u32, height: u32) -> Raster {
    let mut data = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            data.push(((x * 7 + y * 3) & 0xFF) as u8);
            data.push((((x * 5) ^ (y * 11)) & 0xFF) as u8);
            data.push(((x + y * 2) & 0xFF) as u8);
        }
    }
    Raster {
        width,
        height,
        channels: 3,
        bit_depth: 8,
        float: false,
        signed: false,
        data,
    }
}

fn yuv_picture(width: u32, height: u32, site: (f64, f64), cicp: Cicp, alpha: bool) -> Picture {
    let luma = Raster {
        width,
        height,
        channels: 1,
        bit_depth: 8,
        float: false,
        signed: false,
        data: vec![126u8; (width * height) as usize],
    };
    let cw = width.div_ceil(2);
    let ch = height.div_ceil(2);
    let u = Raster {
        width: cw,
        height: ch,
        channels: 1,
        bit_depth: 8,
        float: false,
        signed: false,
        data: vec![128u8; (cw * ch) as usize],
    };
    let v = Raster {
        width: cw,
        height: ch,
        channels: 1,
        bit_depth: 8,
        float: false,
        signed: false,
        data: vec![200u8; (cw * ch) as usize],
    };
    let mut planes = vec![luma, u, v];
    if alpha {
        planes.push(Raster {
            width,
            height,
            channels: 1,
            bit_depth: 8,
            float: false,
            signed: false,
            data: vec![77u8; (width * height) as usize],
        });
    }
    Picture {
        planes,
        palette: None,
        cicp: Some(cicp),
        site,
    }
}

#[test]
fn every_encoder_accepts_rgb_raster() {
    let raster = rgb_raster(16, 16);
    let exif = b"Exif\0\0MM\0*\0\0\0\x08\0\0";
    let image = GambaranImage::from_raster(&raster).with_exif(exif);

    assert!(encode_jxl(&raster, &jxl::JxlOptions::default()).is_ok());
    assert!(encode_jxl(image, &jxl::JxlOptions::default()).is_ok());
    assert!(encode_jpeg(image, &jpegli::JpegOptions::default()).is_ok());
    assert!(encode_jhm17(image, &jhm17::Jhm17Options::default()).is_ok());
    assert!(encode_maroontree(image, &maroontree::MaroontreeOptions::default()).is_ok());
    assert!(encode_libaom(image, &libaom::LibaomOptions::default()).is_ok());
    let png_out = encode_png(image, &png::PngOptions::default()).expect("png");
    assert!(png_out.windows(4).any(|w| w == b"eXIf"));
    assert!(encode_tiff(image, &tiff::TiffOptions::default()).is_ok());
    assert!(encode_webp(image, &webp::WebpOptions::default()).is_ok());
}

#[test]
fn signed_and_32bit_raster_only_accepted_by_tiff() {
    let samples: Vec<u8> = (-1000i16..=-937i16).flat_map(i16::to_ne_bytes).collect();
    let signed = Raster {
        width: 8,
        height: 8,
        channels: 1,
        bit_depth: 16,
        float: false,
        signed: true,
        data: samples,
    };
    let image = GambaranImage::from(&signed);
    assert!(encode_tiff(image, &tiff::TiffOptions::default()).is_ok());
    assert!(matches!(
        encode_jxl(image, &jxl::JxlOptions::default()),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_jpeg(image, &jpegli::JpegOptions::default()),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_jhm17(image, &jhm17::Jhm17Options::default()),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_maroontree(image, &maroontree::MaroontreeOptions::default()),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_libaom(image, &libaom::LibaomOptions::default()),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_png(image, &png::PngOptions::default()),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        encode_webp(image, &webp::WebpOptions::default()),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn cmyk_raster_encodes_with_jpeg_jhm17_and_tiff() {
    let raster = Raster {
        width: 16,
        height: 16,
        channels: 4,
        bit_depth: 8,
        float: false,
        signed: false,
        data: [200u8, 40, 0, 10].repeat(256),
    };
    let image = GambaranImage::from_raster(&raster).with_cmyk(true);
    assert!(encode_jpeg(image, &jpegli::JpegOptions::default()).is_ok());
    assert!(encode_jhm17(image, &jhm17::Jhm17Options::default()).is_ok());
    assert!(encode_tiff(image, &tiff::TiffOptions::default()).is_ok());
    assert!(matches!(
        encode_png(image, &png::PngOptions::default()),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn yuv_picture_encodes_directly_with_avif_and_webp() {
    let avif_pic = yuv_picture(
        16,
        16,
        (0.0, 0.5),
        Cicp {
            primaries: 1,
            transfer: 13,
            matrix: 6,
            full_range: false,
        },
        true,
    );
    let avif_image = GambaranImage::from_picture(&avif_pic);
    let mt = encode_maroontree(avif_image, &maroontree::MaroontreeOptions::default())
        .expect("maroontree yuv");
    assert_eq!(&mt[4..12], b"ftypavif");
    let aom = encode_libaom(avif_image, &libaom::LibaomOptions::default()).expect("libaom yuv");
    assert_eq!(&aom[4..12], b"ftypavif");

    let webp_pic = yuv_picture(
        16,
        16,
        (0.5, 0.5),
        Cicp {
            primaries: 2,
            transfer: 2,
            matrix: 6,
            full_range: false,
        },
        true,
    );
    let webp_image = GambaranImage::from_picture(&webp_pic);
    let out = encode_webp(webp_image, &webp::WebpOptions::default()).expect("webp yuv");
    assert_eq!(&out[8..12], b"WEBP");
}

#[test]
fn indexed_picture_stays_indexed_in_png() {
    let indices = Raster {
        width: 16,
        height: 16,
        channels: 1,
        bit_depth: 8,
        float: false,
        signed: false,
        data: (0..256).map(|i| (i % 3) as u8).collect(),
    };
    let palette = Raster {
        width: 4,
        height: 3,
        channels: 1,
        bit_depth: 8,
        float: false,
        signed: false,
        data: vec![10, 20, 30, 0, 40, 50, 60, 255, 70, 80, 90, 255],
    };
    let picture = Picture {
        planes: vec![indices],
        palette: Some(palette),
        cicp: None,
        site: (0.0, 0.0),
    };
    let out = encode_png(&picture, &png::PngOptions::default()).expect("indexed png");
    assert_eq!(&out[24..26], &[2, 3]); // bit depth 2, indexed colour type 3
    assert!(out.windows(4).any(|w| w == b"tRNS"));
}

#[test]
fn hdr_cicp_tag_is_carried_or_refused() {
    let raster = rgb_raster(16, 16);
    let hdr = GambaranImage::from(&raster).with_cicp(Cicp {
        primaries: 9,
        transfer: 16,
        matrix: 0,
        full_range: true,
    });
    let png_out = encode_png(hdr, &png::PngOptions::default()).expect("hdr png");
    let at = png_out.windows(4).position(|w| w == b"cICP").expect("cICP");
    assert_eq!(&png_out[at + 4..at + 6], &[9, 16]);
    assert!(matches!(
        encode_webp(hdr, &webp::WebpOptions::default()),
        Err(Error::InvalidInput(_))
    ));
    let with_icc = hdr.with_icc_profile(b"profile");
    assert!(encode_webp(with_icc, &webp::WebpOptions::default()).is_ok());
}

#[test]
fn gambaran_png_pack_gray_packs_few_shades() {
    let shades = [0u8, 19, 134, 255];
    let raster = Raster {
        width: 13,
        height: 5,
        channels: 1,
        bit_depth: 8,
        float: false,
        signed: false,
        data: (0..65).map(|i| shades[i % shades.len()]).collect(),
    };
    let out = encode_png(&raster, &png::PngOptions::default().with_pack_gray(true))
        .expect("packed gray raster");
    assert_eq!(&out[24..26], &[2, 3]); // 2-bit indexed PLTE
}
