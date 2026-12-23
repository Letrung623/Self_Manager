//! "Your own look": the owner describes a look, an AI answers with a theme file, and the app
//! draws itself from it. Layout and features never change, and no code comes from the AI.
//!
//! The look in use for each kind of device and the pictures are rows of `setting`, so a phone
//! look designed on the laptop reaches the phone by sync. Earlier looks stay on the device.

pub mod color;
pub mod pictures;
pub mod presets;
pub mod prompt;
pub mod schema;

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{json, Value};
use sqlx::{Sqlite, Transaction};

use crate::error::{AppError, AppResult};
use crate::service::CoreService;
use crate::settings::{get_raw_setting, set_raw_setting};
pub use schema::{Device, Theme};

const KEEP_VERSIONS: i64 = 10;
const MAX_IMAGES: usize = 12;
const MAX_IMAGES_ASKED: usize = 4;
const MAX_WISH: usize = 1000;
/// The first answer and two corrections.
const TRIES: usize = 3;
const FILE_KEY: &str = "self_manager_theme";
const MAX_FILE: usize = 16 * 1024 * 1024;

/// Every `setting` row of this module starts with this; the ordinary settings skip them.
pub(crate) const PREFIX: &str = "theme";

fn theme_key(device: Device) -> String {
    format!("{PREFIX}_{}", device.as_str())
}

fn image_key(id: &str) -> String {
    format!("{PREFIX}_image:{id}")
}

/// A checked theme with the CSS values the page sets.
#[derive(Debug, Clone, Serialize)]
pub struct Look {
    pub theme: Theme,
    pub tokens: BTreeMap<&'static str, String>,
}

impl From<Theme> for Look {
    fn from(theme: Theme) -> Self {
        Self { tokens: theme.tokens(), theme }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Version {
    pub id: String,
    pub created_at: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThemeState {
    /// None: the app's own look.
    pub look: Option<Look>,
    pub versions: Vec<Version>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThemeImage {
    pub id: String,
    pub name: String,
    pub width: i64,
    pub height: i64,
}

async fn list_images(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<ThemeImage>> {
    let rows: Vec<(String, Option<String>, Option<i64>, Option<i64>)> = sqlx::query_as(
        "SELECT substr(id, length(?1) + 1), json_extract(value, '$.name'), json_extract(value, '$.width'), json_extract(value, '$.height')
         FROM setting
         WHERE substr(id, 1, length(?1)) = ?1 AND deleted_at IS NULL AND value <> 'null' AND json_valid(value)
         ORDER BY created_at, id",
    )
    .bind(image_key(""))
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, width, height)| ThemeImage {
            id,
            name: name.unwrap_or_default(),
            width: width.unwrap_or(0),
            height: height.unwrap_or(0),
        })
        .collect())
}

async fn image_ids(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<String>> {
    Ok(list_images(tx).await?.into_iter().map(|i| i.id).collect())
}

async fn image_row(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<Value> {
    get_raw_setting(tx, &image_key(id))
        .await?
        .filter(|v| v["data"].is_string())
        .ok_or_else(|| AppError::not_found("Không tìm thấy ảnh này", "theme_image_not_found"))
}

fn text<'v>(v: &'v Value, key: &str) -> &'v str {
    v[key].as_str().unwrap_or_default()
}

/// The theme in use. A row another device wrote in a way this version cannot read counts as none.
async fn current(tx: &mut Transaction<'_, Sqlite>, device: Device) -> AppResult<Option<Theme>> {
    let Some(raw) = get_raw_setting(tx, &theme_key(device)).await?.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    Ok(Theme::read(&raw, device, &image_ids(tx).await?).ok())
}

async fn versions(tx: &mut Transaction<'_, Sqlite>, device: Device) -> AppResult<Vec<Version>> {
    let rows: Vec<(String, i64, String)> = sqlx::query_as(
        "SELECT id, created_at, name FROM theme_version WHERE device = ? ORDER BY created_at DESC, id DESC",
    )
    .bind(device.as_str())
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.into_iter().map(|(id, created_at, name)| Version { id, created_at, name }).collect())
}

fn invalid(problems: &[String]) -> AppError {
    AppError::validation(
        format!("File giao diện không hợp lệ: {}", problems.first().map(String::as_str).unwrap_or("?")),
        "invalid_theme",
    )
}

fn clean_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
    let name = name.trim();
    if name.is_empty() { "Ảnh".into() } else { name.into() }
}

impl CoreService {
    async fn remember_theme(&self, tx: &mut Transaction<'_, Sqlite>, theme: &Theme) -> AppResult<()> {
        let device = theme.meta.device.as_str();
        let raw = serde_json::to_string(theme).map_err(|_| AppError::io("Không lưu được giao diện", "theme_json"))?;
        let newest: Option<String> = sqlx::query_scalar(
            "SELECT theme FROM theme_version WHERE device = ? AND theme = ? LIMIT 1",
        )
        .bind(device)
        .bind(&raw)
        .fetch_optional(&mut **tx)
        .await?;
        if newest.is_some() {
            return Ok(());
        }
        let now = self.plat.clock.now_ms();
        sqlx::query("INSERT INTO theme_version (id, device, created_at, name, theme) VALUES (?, ?, ?, ?, ?)")
            .bind(self.plat.random.new_uuid_v7(now))
            .bind(device)
            .bind(now)
            .bind(&theme.meta.name)
            .bind(&raw)
            .execute(&mut **tx)
            .await?;
        sqlx::query(
            "DELETE FROM theme_version WHERE device = ?1 AND id NOT IN
             (SELECT id FROM theme_version WHERE device = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2)",
        )
        .bind(device)
        .bind(KEEP_VERSIONS)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    /// Puts `theme` in use, or the app's own look for None.
    async fn put_theme(&self, tx: &mut Transaction<'_, Sqlite>, device: Device, theme: Option<&Theme>) -> AppResult<()> {
        // A look that came by sync was never applied here; keep it before it is replaced.
        if let Some(old) = current(tx, device).await? {
            self.remember_theme(tx, &old).await?;
        }
        if let Some(new) = theme {
            self.remember_theme(tx, new).await?;
        }
        let value = serde_json::to_value(theme).map_err(|_| AppError::io("Không lưu được giao diện", "theme_json"))?;
        set_raw_setting(tx, &theme_key(device), &value, self.plat.clock.now_ms()).await
    }

    pub async fn theme_get(&self, device: Device) -> AppResult<ThemeState> {
        let mut tx = self.pool.begin().await?;
        Ok(ThemeState {
            look: current(&mut tx, device).await?.map(Look::from),
            versions: versions(&mut tx, device).await?,
        })
    }

    pub fn theme_presets(&self, device: Device) -> Vec<Look> {
        presets::all().iter().filter_map(|p| Theme::read(p, device, &[]).ok()).map(Look::from).collect()
    }

    /// What `theme` becomes after every check, without putting it in use.
    pub async fn theme_check(&self, device: Device, theme: &Value) -> AppResult<Look> {
        let mut tx = self.pool.begin().await?;
        let ids = image_ids(&mut tx).await?;
        Theme::read(theme, device, &ids).map(Look::from).map_err(|p| invalid(&p))
    }

    /// Checks `theme` and puts it in use on every device kind in `devices`.
    pub async fn theme_apply(&self, devices: &[Device], theme: &Value) -> AppResult<()> {
        {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            let ids = image_ids(&mut tx).await?;
            for device in devices {
                let theme = Theme::read(theme, *device, &ids).map_err(|p| invalid(&p))?;
                self.put_theme(&mut tx, *device, Some(&theme)).await?;
            }
            tx.commit().await?;
        }
        self.emit_data_changed(&["settings"]);
        Ok(())
    }

    pub async fn theme_reset(&self, device: Device) -> AppResult<ThemeState> {
        {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            self.put_theme(&mut tx, device, None).await?;
            tx.commit().await?;
        }
        self.emit_data_changed(&["settings"]);
        self.theme_get(device).await
    }

    pub async fn theme_restore(&self, version: &str) -> AppResult<()> {
        {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            let row: Option<(String, String)> =
                sqlx::query_as("SELECT device, theme FROM theme_version WHERE id = ?")
                    .bind(version)
                    .fetch_optional(&mut *tx)
                    .await?;
            let gone = || AppError::not_found("Không tìm thấy phiên bản này", "theme_version_not_found");
            let (device, raw) = row.ok_or_else(gone)?;
            let device = if device == "phone" { Device::Phone } else { Device::Laptop };
            let raw: Value = serde_json::from_str(&raw).map_err(|_| gone())?;
            let theme = Theme::read(&raw, device, &image_ids(&mut tx).await?).map_err(|p| invalid(&p))?;
            self.put_theme(&mut tx, device, Some(&theme)).await?;
            tx.commit().await?;
        }
        self.emit_data_changed(&["settings"]);
        Ok(())
    }

    pub async fn theme_images(&self) -> AppResult<Vec<ThemeImage>> {
        let mut tx = self.pool.begin().await?;
        list_images(&mut tx).await
    }

    pub async fn theme_image_data(&self, id: &str) -> AppResult<String> {
        let mut tx = self.pool.begin().await?;
        let row = image_row(&mut tx, id).await?;
        Ok(pictures::data_url(text(&row, "mime"), text(&row, "data")))
    }

    pub async fn theme_image_add(&self, name: &str, data: &str) -> AppResult<ThemeImage> {
        // Refuse before decoding: base64 is a third longer than the file.
        if data.len() > pictures::MAX_INPUT / 3 * 4 + 8 {
            return Err(AppError::unsupported("Ảnh lớn hơn 5 MB", "image_too_large").with_field("data"));
        }
        let bytes = pictures::decode(data)?;
        let stored = tokio::task::spawn_blocking(move || pictures::prepare(&bytes))
            .await
            .map_err(|_| AppError::io("Không đọc được ảnh", "image_failed"))??;
        let image = ThemeImage {
            id: stored.id.clone(),
            name: clean_name(name),
            width: stored.width.into(),
            height: stored.height.into(),
        };
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let have = image_ids(&mut tx).await?;
        if have.contains(&stored.id) {
            return Ok(image);
        }
        if have.len() >= MAX_IMAGES {
            return Err(AppError::conflict(
                format!("Đã có {MAX_IMAGES} ảnh. Hãy xóa bớt ảnh cũ rồi thêm ảnh mới."),
                "too_many_images",
            ));
        }
        let value = json!({
            "name": image.name, "mime": stored.mime, "width": stored.width, "height": stored.height,
            "data": pictures::encode(&stored.bytes),
        });
        set_raw_setting(&mut tx, &image_key(&stored.id), &value, self.plat.clock.now_ms()).await?;
        tx.commit().await?;
        self.bump_changes();
        Ok(image)
    }

    /// Themes that used the picture simply go without it.
    pub async fn theme_image_delete(&self, id: &str) -> AppResult<()> {
        {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            image_row(&mut tx, id).await?;
            set_raw_setting(&mut tx, &image_key(id), &Value::Null, self.plat.clock.now_ms()).await?;
            tx.commit().await?;
        }
        self.emit_data_changed(&["settings"]);
        Ok(())
    }

    /// The theme in use with its pictures, as one file to share.
    pub async fn theme_export(&self, device: Device) -> AppResult<String> {
        let mut tx = self.pool.begin().await?;
        let theme = current(&mut tx, device)
            .await?
            .ok_or_else(|| AppError::conflict("Đang dùng giao diện mặc định, chưa có gì để xuất", "no_theme"))?;
        let mut images = Vec::new();
        for id in theme.images() {
            let row = image_row(&mut tx, id).await?;
            images.push(json!({ "id": id, "name": text(&row, "name"), "data": text(&row, "data") }));
        }
        let file = json!({ FILE_KEY: schema::SCHEMA, "theme": theme, "images": images });
        serde_json::to_string_pretty(&file).map_err(|_| AppError::io("Không xuất được giao diện", "theme_json"))
    }

    /// Reads a shared file. Its pictures are decoded and stored like any other; the theme is
    /// returned for a preview, not put in use.
    pub async fn theme_import(&self, device: Device, file: &str) -> AppResult<Look> {
        let not_ours = || AppError::validation("Đây không phải file giao diện của Self Manager", "not_a_theme_file");
        if file.len() > MAX_FILE {
            return Err(not_ours());
        }
        let v: Value = serde_json::from_str(file).map_err(|_| not_ours())?;
        if !v[FILE_KEY].is_i64() {
            return Err(not_ours());
        }
        // Problems other than pictures come out before anything is stored.
        Theme::read(&v["theme"], device, &[]).map_err(|p| invalid(&p))?;
        let mut theme = v["theme"].clone();
        for image in v["images"].as_array().into_iter().flatten().take(MAX_IMAGES) {
            let added = self.theme_image_add(text(image, "name"), text(image, "data")).await?;
            rename_image(&mut theme, text(image, "id"), &added.id);
        }
        self.theme_check(device, &theme).await
    }

    /// Asks the AI for a theme: with `pin` the one behind the API key, without it the program
    /// chosen on this computer. `current` is the theme to change, for "again, but …".
    pub async fn theme_design(
        &self,
        device: Device,
        wish: &str,
        images: &[String],
        current: Option<&Value>,
        pin: Option<&str>,
    ) -> AppResult<Look> {
        let wish = crate::util::clean_required_text(wish, MAX_WISH, "wish")?;
        if images.len() > MAX_IMAGES_ASKED {
            return Err(AppError::validation(
                format!("Chọn tối đa {MAX_IMAGES_ASKED} ảnh cho một lần thiết kế"),
                "too_many_images",
            )
            .with_field("images"));
        }
        let current = match current {
            Some(v) => serde_json::to_value(self.theme_check(device, v).await?.theme).ok(),
            None => None,
        };
        let (mut names, mut files) = (Vec::new(), Vec::new());
        {
            let mut tx = self.pool.begin().await?;
            for id in images {
                let row = image_row(&mut tx, id).await?;
                names.push((id.clone(), text(&row, "name").to_string()));
                files.push(pictures::decode(text(&row, "data"))?);
            }
        }
        let mut sheet = match files.is_empty() {
            true => None,
            false => Some(
                tokio::task::spawn_blocking(move || pictures::contact_sheet(&files))
                    .await
                    .map_err(|_| AppError::io("Không đọc được ảnh", "image_failed"))??,
            ),
        };

        let system = prompt::system(device);
        let first = prompt::request(&wish, &names, current.as_ref());
        let mut ask = first.clone();
        for _ in 0..TRIES {
            let answer = match self.theme_ask(pin, &system, &ask, sheet.as_deref()).await {
                // Most likely a model that takes no pictures: their names still help.
                Err(e) if sheet.is_some() && e.details.reason == "ai_bad_request" => {
                    sheet = None;
                    self.theme_ask(pin, &system, &ask, None).await?
                }
                other => other?,
            };
            let mut tx = self.pool.begin().await?;
            let ids = image_ids(&mut tx).await?;
            drop(tx);
            let problems = match prompt::find_json(&answer) {
                Some(v) => match Theme::read(&v, device, &ids) {
                    Ok(theme) => return Ok(theme.into()),
                    Err(problems) => problems,
                },
                None => vec!["The answer held no JSON object".to_string()],
            };
            ask = prompt::again(&first, &answer, &problems);
        }
        Err(AppError::network(
            "AI trả về giao diện chưa đúng chuẩn sau 3 lần thử. Giao diện cũ vẫn giữ nguyên, hãy mô tả lại rồi thử tiếp.",
            "ai_bad_theme",
        ))
    }

    async fn theme_ask(&self, pin: Option<&str>, system: &str, text: &str, jpeg: Option<&[u8]>) -> AppResult<String> {
        match pin {
            Some(pin) => self.ai_call(pin, system, text, jpeg).await,
            // Claude Code takes its system prompt on the command line, which is short and
            // single-line when it was installed as a .cmd file: the brief goes in the message.
            None => self.agent_call(prompt::BRIEF, &format!("{system}\n\n{text}"), jpeg).await,
        }
    }
}

fn rename_image(theme: &mut Value, from: &str, to: &str) {
    let swap = |v: Option<&mut Value>| {
        if let Some(v) = v.filter(|v| v.as_str() == Some(from)) {
            *v = to.into();
        }
    };
    swap(theme.pointer_mut("/background/image"));
    if let Some(list) = theme.get_mut("decorations").and_then(Value::as_array_mut) {
        for d in list {
            swap(d.get_mut("image"));
        }
    }
}
