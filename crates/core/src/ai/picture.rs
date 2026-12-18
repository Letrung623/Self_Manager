//! Shrinks a timetable picture before it leaves the device. Re-encoding drops EXIF and every
//! other piece of metadata (place, camera, time) along with anything hidden after the image.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;

use crate::error::{AppError, AppResult};

const MAX_PIXELS: u64 = 60_000_000;
/// Long enough for small timetable text, short enough to keep the upload light.
const MAX_SIDE: u32 = 2000;
const QUALITY: u8 = 85;
const MAX_JPEG: usize = 4 * 1024 * 1024;

fn damaged() -> AppError {
    AppError::unsupported("File bị hỏng hoặc không đúng định dạng", "file_damaged").with_field("source")
}

/// PNG or JPEG in, a plain JPEG of at most `MAX_SIDE` pixels per side out.
pub fn prepare(bytes: &[u8]) -> AppResult<Vec<u8>> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| damaged())?;
    let (w, h) = reader.into_dimensions().map_err(|_| damaged())?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(AppError::unsupported("Ảnh quá lớn", "image_too_large").with_field("source"));
    }
    let img = image::load_from_memory(bytes).map_err(|_| damaged())?;
    // Transparent screenshots are read on white.
    let mut rgba = img.to_rgba8();
    for p in rgba.pixels_mut() {
        let a = u32::from(p[3]);
        for i in 0..3 {
            p[i] = ((u32::from(p[i]) * a + 255 * (255 - a)) / 255) as u8;
        }
    }
    let mut rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
    if w.max(h) > MAX_SIDE {
        let scale = f64::from(MAX_SIDE) / f64::from(w.max(h));
        let (nw, nh) = (
            ((f64::from(w) * scale).round() as u32).max(1),
            ((f64::from(h) * scale).round() as u32).max(1),
        );
        rgb = image::imageops::resize(&rgb, nw, nh, FilterType::Triangle);
    }
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, QUALITY)
        .encode_image(&rgb)
        .map_err(|_| damaged())?;
    if out.len() > MAX_JPEG {
        return Err(AppError::unsupported("Ảnh quá lớn", "image_too_large").with_field("source"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_pictures_shrink_and_lose_metadata() {
        let img = image::RgbImage::from_pixel(3000, 1500, image::Rgb([200, 200, 200]));
        let mut png = Vec::new();
        img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let jpeg = prepare(&png).unwrap();
        let back = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((back.width(), back.height()), (2000, 1000));
        assert!(jpeg.starts_with(&[0xff, 0xd8, 0xff]));
        assert!(!jpeg.windows(4).any(|w| w == b"Exif"));
    }
}
