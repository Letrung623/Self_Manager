use std::collections::BTreeSet;
use std::io::Cursor;

use base64::prelude::{Engine, BASE64_STANDARD};
use image::{ImageDecoder, ImageFormat};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use super::{next_stamp, writer};
use crate::crypto;
use crate::db::{next_local_seq, stamp_wall};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::sync::merge::{self, Row, IMAGE_UNIT};

const MAX_BYTES: usize = 2 * 1024 * 1024;
const FOLDER: &str = "images/";
const ID_LEN: usize = 32;
const KEEP_UNUSED_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NoteImage {
    pub mime: String,
    pub data: String,
}

pub struct ImageFile {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub extension: &'static str,
}

fn not_an_image() -> AppError {
    AppError::validation("Chỉ nhận ảnh PNG, JPG, WebP hoặc GIF", "note_image_invalid")
}

fn too_large() -> AppError {
    AppError::validation("Ảnh này lớn quá", "note_image_too_large")
}

fn missing() -> AppError {
    AppError::not_found("Ảnh này chưa có trên máy", "note_image_not_found")
}

fn read(data: &str) -> AppResult<ImageFile> {
    if data.len() > MAX_BYTES.div_ceil(3) * 4 {
        return Err(too_large());
    }
    let bytes = BASE64_STANDARD.decode(data).map_err(|_| not_an_image())?;
    let (mime, extension) = match image::guess_format(&bytes) {
        Ok(ImageFormat::Png) => ("image/png", "png"),
        Ok(ImageFormat::Jpeg) => ("image/jpeg", "jpg"),
        Ok(ImageFormat::WebP) => ("image/webp", "webp"),
        Ok(ImageFormat::Gif) => ("image/gif", "gif"),
        _ => return Err(not_an_image()),
    };
    Ok(ImageFile { bytes, mime, extension })
}

pub(super) fn fit(bytes: Vec<u8>) -> Option<Vec<u8>> {
    let format = image::guess_format(&bytes).ok()?;
    if bytes.len() <= MAX_BYTES {
        return Some(bytes);
    }
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP) {
        return None;
    }
    let mut decoder = image::ImageReader::with_format(Cursor::new(&bytes), format).into_decoder().ok()?;
    let turned = decoder.orientation().ok()?;
    let mut picture = image::DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(turned);
    let mut flat = image::RgbaImage::from_pixel(picture.width(), picture.height(), image::Rgba([255; 4]));
    image::imageops::overlay(&mut flat, &picture.to_rgba8(), 0, 0);
    let flat = image::DynamicImage::ImageRgba8(flat);
    [(2048, 85), (1600, 75), (1200, 65)].into_iter().find_map(|(side, quality)| {
        let small = if flat.width().max(flat.height()) > side { flat.thumbnail(side, side) } else { flat.clone() };
        let mut out = Vec::new();
        small.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)).ok()?;
        (out.len() <= MAX_BYTES).then_some(out)
    })
}

fn id_of(bytes: &[u8]) -> String {
    crypto::hex(&Sha256::digest(bytes)[..ID_LEN / 2]).to_lowercase()
}

pub fn check(row: &Row) -> AppResult<()> {
    let file = read(row.get("data").and_then(Value::as_str).unwrap_or_default())?;
    if row.get("id").and_then(Value::as_str) != Some(id_of(&file.bytes).as_str()) {
        return Err(not_an_image());
    }
    Ok(())
}

pub async fn send_new(tx: &mut Transaction<'_, Sqlite>, before: &str, body: &str) -> AppResult<()> {
    let had = used_in(before);
    let new: Vec<String> = used_in(body).into_iter().filter(|id| !had.contains(id)).map(str::to_string).collect();
    send_again(tx, &new).await
}

pub fn used_in(body: &str) -> BTreeSet<&str> {
    body.match_indices(FOLDER)
        .filter_map(|(at, _)| {
            let rest = &body[at + FOLDER.len()..];
            let id = rest.get(..ID_LEN)?;
            let hex = id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            (hex && rest[ID_LEN..].starts_with('.')).then_some(id)
        })
        .collect()
}

pub async fn add(tx: &mut Transaction<'_, Sqlite>, data: &str, plat: &Platform) -> AppResult<String> {
    let file = read(data)?;
    let id = id_of(&file.bytes);
    let name = format!("{id}.{}", file.extension);
    if merge::row_of(tx, "note_image", &id).await?.is_some() {
        return Ok(name);
    }
    let stamp = next_stamp(tx, plat).await?;
    let Value::Object(row) = json!({
        "id": id,
        "created_at": plat.clock.now_ms(),
        "updated_at": stamp_wall(&stamp),
        "updated_by": writer(&stamp),
        "deleted_at": null,
        "versions": { IMAGE_UNIT: stamp },
        "data": data,
    }) else {
        unreachable!()
    };
    merge::put_row(tx, "note_image", &row).await?;
    Ok(name)
}

async fn data_of(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<String> {
    sqlx::query_scalar("SELECT data FROM note_image WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(missing)
}

pub async fn get(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<NoteImage> {
    let data = data_of(tx, id).await?;
    let mime = read(&data)?.mime.to_string();
    Ok(NoteImage { mime, data })
}

pub async fn file(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<ImageFile> {
    read(&data_of(tx, id).await?)
}

async fn send_again(tx: &mut Transaction<'_, Sqlite>, ids: &[String]) -> AppResult<()> {
    for id in ids {
        let seq = next_local_seq(tx).await?;
        sqlx::query("UPDATE note_image SET local_seq = ?, unused_since = NULL WHERE id = ?")
            .bind(seq)
            .bind(id)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

pub async fn sweep(tx: &mut Transaction<'_, Sqlite>, now: i64) -> AppResult<()> {
    let known: Vec<(String, Option<i64>)> =
        sqlx::query_as("SELECT id, unused_since FROM note_image").fetch_all(&mut **tx).await?;
    if known.is_empty() {
        return Ok(());
    }
    let bodies: Vec<String> =
        sqlx::query_scalar("SELECT body FROM note WHERE deleted_at IS NULL AND instr(body, ?) > 0")
            .bind(FOLDER)
            .fetch_all(&mut **tx)
            .await?;
    let used: BTreeSet<&str> = bodies.iter().flat_map(|b| used_in(b)).collect();
    for (id, unused_since) in &known {
        match (used.contains(id.as_str()), unused_since) {
            (true, Some(_)) => {
                sqlx::query("UPDATE note_image SET unused_since = NULL WHERE id = ?").bind(id).execute(&mut **tx).await?;
            }
            (false, None) => {
                sqlx::query("UPDATE note_image SET unused_since = ? WHERE id = ?")
                    .bind(now)
                    .bind(id)
                    .execute(&mut **tx)
                    .await?;
            }
            (false, Some(since)) if now - since >= KEEP_UNUSED_MS => {
                sqlx::query("DELETE FROM note_image WHERE id = ?").bind(id).execute(&mut **tx).await?;
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_whole_image_links() {
        let (a, b) = ("a".repeat(32), "0".repeat(32));
        let body = format!("x ![](images/{a}.jpg)\n![|200](images/{b}.png) images/{a}.jpg images/abc.png images/{}ế.png", &a[..31]);
        assert_eq!(used_in(&body), BTreeSet::from([a.as_str(), b.as_str()]));
    }
}
