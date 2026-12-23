//! The owner's pictures for themes. Every picture is decoded and written anew, so EXIF data and
//! anything hidden behind the image is gone, and only pixels are ever shown.

use std::io::Cursor;

use base64::prelude::{Engine, BASE64_STANDARD};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};

use crate::crypto;
use crate::error::{AppError, AppResult};

pub const MAX_INPUT: usize = 5 * 1024 * 1024;
const MAX_PIXELS: u64 = 60_000_000;
/// A photo can fill the screen; a picture with see-through parts is a sticker.
const PHOTO_SIDE: u32 = 1600;
const STICKER_SIDE: u32 = 512;
/// Kept small: pictures travel to the other device inside one sync message.
const MAX_STORED: usize = 800 * 1024;

pub struct Stored {
    pub id: String,
    pub mime: &'static str,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

fn damaged() -> AppError {
    AppError::unsupported("Ảnh bị hỏng hoặc không đúng định dạng", "file_damaged").with_field("data")
}

fn too_large() -> AppError {
    AppError::unsupported("Ảnh lớn hơn 5 MB", "image_too_large").with_field("data")
}

fn open(bytes: &[u8]) -> AppResult<DynamicImage> {
    if bytes.len() > MAX_INPUT {
        return Err(too_large());
    }
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| damaged())?;
    // Goes by content, not by file name. SVG can hold code and is not accepted.
    if !matches!(reader.format(), Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)) {
        return Err(AppError::unsupported("Chỉ nhận ảnh PNG, JPG hoặc WebP", "unsupported_type").with_field("data"));
    }
    let mut decoder = reader.into_decoder().map_err(|_| damaged())?;
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(AppError::unsupported("Ảnh quá lớn", "image_too_large").with_field("data"));
    }
    // Phones store photos sideways with a note in EXIF, which is about to be dropped.
    let orientation = decoder.orientation().map_err(|_| damaged())?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| damaged())?;
    img.apply_orientation(orientation);
    Ok(img)
}

fn jpeg(img: &DynamicImage) -> AppResult<Vec<u8>> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 82).encode_image(&img.to_rgb8()).map_err(|_| damaged())?;
    Ok(out)
}

fn fit(img: DynamicImage, side: u32) -> DynamicImage {
    if img.width().max(img.height()) > side { img.resize(side, side, FilterType::Triangle) } else { img }
}

pub fn prepare(bytes: &[u8]) -> AppResult<Stored> {
    let img = open(bytes)?;
    let see_through = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p[3] < 255);
    let mut img = fit(img, if see_through { STICKER_SIDE } else { PHOTO_SIDE });
    let (mime, bytes) = loop {
        let (mime, out) = if see_through {
            let mut out = Vec::new();
            DynamicImage::ImageRgba8(img.to_rgba8())
                .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
                .map_err(|_| damaged())?;
            ("image/png", out)
        } else {
            ("image/jpeg", jpeg(&img)?)
        };
        if out.len() <= MAX_STORED {
            break (mime, out);
        }
        let side = img.width().max(img.height()) * 4 / 5;
        img = fit(img, side);
    };
    let id = crypto::hex(&Sha256::digest(&bytes)[..8]);
    Ok(Stored { id, mime, width: img.width(), height: img.height(), bytes })
}

/// One JPEG with the chosen pictures side by side, in order: AI programs take a single image.
pub fn contact_sheet(pictures: &[Vec<u8>]) -> AppResult<Vec<u8>> {
    const HEIGHT: u32 = 384;
    let thumbs: Vec<_> = pictures
        .iter()
        .map(|b| {
            let img = image::load_from_memory(b).map_err(|_| damaged())?;
            Ok(img.resize(HEIGHT * 2, HEIGHT, FilterType::Triangle).to_rgba8())
        })
        .collect::<AppResult<_>>()?;
    let width = thumbs.iter().map(|t| t.width() + 8).sum::<u32>().max(1);
    let mut sheet = image::RgbaImage::from_pixel(width, HEIGHT, image::Rgba([255, 255, 255, 255]));
    let mut x = 0;
    for t in &thumbs {
        image::imageops::overlay(&mut sheet, t, x, 0);
        x += i64::from(t.width() + 8);
    }
    jpeg(&DynamicImage::ImageRgba8(sheet))
}

pub fn data_url(mime: &str, data: &str) -> String {
    // The type comes from a row that may have been written by another device.
    let mime = if mime == "image/png" { "image/png" } else { "image/jpeg" };
    format!("data:{mime};base64,{data}")
}

pub fn encode(bytes: &[u8]) -> String {
    BASE64_STANDARD.encode(bytes)
}

pub fn decode(data: &str) -> AppResult<Vec<u8>> {
    BASE64_STANDARD.decode(data).map_err(|_| damaged())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(img: DynamicImage) -> Vec<u8> {
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn photos_become_small_jpegs_and_stickers_stay_see_through() {
        let photo = png(DynamicImage::ImageRgb8(image::RgbImage::from_pixel(3200, 1600, image::Rgb([9, 90, 200]))));
        let s = prepare(&photo).unwrap();
        assert_eq!((s.mime, s.width, s.height), ("image/jpeg", 1600, 800));
        assert_eq!(s.id, prepare(&photo).unwrap().id);

        let sticker = png(DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(700, 700, image::Rgba([9, 90, 200, 80]))));
        let s = prepare(&sticker).unwrap();
        assert_eq!((s.mime, s.width), ("image/png", 512));
        assert_eq!(image::load_from_memory(&s.bytes).unwrap().to_rgba8().get_pixel(5, 5)[3], 80);
    }

    #[test]
    fn a_noisy_picture_still_fits_the_limit() {
        let mut n = 1u32;
        let img = image::RgbImage::from_fn(1100, 1100, |_, _| {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgb([(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8])
        });
        let s = prepare(&png(DynamicImage::ImageRgb8(img))).unwrap();
        assert!(s.bytes.len() <= MAX_STORED);
    }

    #[test]
    fn webp_is_read_and_everything_else_is_refused() {
        let mut webp = Vec::new();
        DynamicImage::ImageRgb8(image::RgbImage::from_pixel(20, 20, image::Rgb([1, 2, 3])))
            .write_to(&mut Cursor::new(&mut webp), ImageFormat::WebP)
            .unwrap();
        assert!(prepare(&webp).is_ok());
        for bad in [&b"<svg xmlns='http://www.w3.org/2000/svg'><script/></svg>"[..], b"GIF89a....", b"", b"\x89PNG\r\n\x1a\nxx"] {
            assert!(prepare(bad).is_err());
        }
        assert!(prepare(&vec![0; MAX_INPUT + 1]).is_err());
    }
}
