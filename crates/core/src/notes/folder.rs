use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use tokio::sync::Mutex;

use super::folder_text::{file_stem, named_after, pictures, title_of};
use super::{clean_body, images, Note};
use crate::crypto;
use crate::db::{get_meta, set_meta};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::service::CoreService;

const META_FOLDER: &str = "note_folder";
const IMAGES: &str = "images";
const EXTENSION: &str = "md";
const PICTURE_MAX: u64 = 40 * 1024 * 1024;
pub const CHANGED_EVENT: &str = "note_folder_changed";

pub type Trash = fn(&Path) -> io::Result<()>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissingFile {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderProblem {
    Unavailable,
    WriteFailed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FolderStatus {
    pub path: Option<String>,
    pub problem: Option<FolderProblem>,
    pub skipped: Vec<String>,
    pub missing: Vec<MissingFile>,
}

type Stat = (SystemTime, u64);
type Listing = BTreeMap<String, Stat>;

#[derive(Default)]
struct Known {
    listing: Option<Listing>,
    hashes: HashMap<String, (Stat, String)>,
    pictures: HashMap<PathBuf, (Stat, Option<String>)>,
    missing_since: HashMap<String, Instant>,
    status: FolderStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
struct Link {
    note_id: String,
    file_name: String,
    file_hash: String,
    body_hash: String,
    version: String,
}

#[derive(sqlx::FromRow)]
struct Head {
    id: String,
    title: String,
    version: String,
    deleted_at: Option<i64>,
}

pub struct NoteFolder {
    svc: Arc<CoreService>,
    trash: Trash,
    settle: Duration,
    missing_after: Duration,
    known: Mutex<Known>,
}

fn hash(bytes: &[u8]) -> String {
    crypto::hex(&Sha256::digest(bytes))
}

fn stat_of(path: &Path) -> io::Result<Stat> {
    let meta = std::fs::metadata(path)?;
    Ok((meta.modified()?, meta.len()))
}

fn list(folder: &Path) -> io::Result<Listing> {
    let mut found = Listing::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else { continue };
        let markdown = Path::new(&name).extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION));
        if !markdown || name.starts_with('.') {
            continue;
        }
        match std::fs::metadata(entry.path()) {
            Ok(meta) if meta.is_file() => {
                found.insert(name, (meta.modified()?, meta.len()));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(found)
}

fn put(folder: &Path, name: &str, bytes: &[u8], replaces: Option<Stat>) -> io::Result<Stat> {
    let target = folder.join(name);
    let draft = folder.join(format!(".{}.tmp", hash(name.as_bytes())));
    let written = (|| {
        std::fs::write(&draft, bytes)?;
        let stat = stat_of(&draft)?;
        let now = match stat_of(&target) {
            Ok(now) => Some(now),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if now != replaces {
            return Err(io::Error::new(io::ErrorKind::ResourceBusy, "changed meanwhile"));
        }
        std::fs::rename(&draft, &target)?;
        Ok(stat)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    written
}

fn text_of(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    clean_body(text.strip_prefix('\u{feff}').unwrap_or(text)).ok()
}

fn free_name(title: &str, taken: &HashSet<String>) -> String {
    let stem = file_stem(title);
    (1u32..)
        .map(|n| if n == 1 { format!("{stem}.{EXTENSION}") } else { format!("{stem} ({n}).{EXTENSION}") })
        .find(|name| !taken.contains(&name.to_lowercase()))
        .unwrap_or_default()
}

async fn put_link(tx: &mut Transaction<'_, Sqlite>, link: &Link) -> AppResult<()> {
    sqlx::query("INSERT OR REPLACE INTO note_file (note_id, file_name, file_hash, body_hash, version) VALUES (?, ?, ?, ?, ?)")
        .bind(&link.note_id)
        .bind(&link.file_name)
        .bind(&link.file_hash)
        .bind(&link.body_hash)
        .bind(&link.version)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

fn no_folder() -> AppError {
    AppError::validation("Không dùng được thư mục này", "note_folder_unusable")
}

struct Pass<'a> {
    svc: &'a CoreService,
    trash: Trash,
    settle: Duration,
    missing_after: Duration,
    folder: PathBuf,
    known: &'a mut Known,
    listing: Listing,
    links: Vec<Link>,
    heads: HashMap<String, Head>,
    skipped: Vec<String>,
    write_failed: bool,
    unsettled: bool,
    notes_changed: bool,
}

impl NoteFolder {
    pub fn new(svc: Arc<CoreService>, trash: Trash) -> Self {
        Self {
            svc,
            trash,
            settle: Duration::from_millis(1000),
            missing_after: Duration::from_secs(3),
            known: Mutex::default(),
        }
    }

    #[cfg(test)]
    fn at_once(svc: Arc<CoreService>, trash: Trash) -> Self {
        Self { settle: Duration::ZERO, missing_after: Duration::ZERO, ..Self::new(svc, trash) }
    }

    async fn path(&self) -> AppResult<Option<String>> {
        let mut tx = self.svc.pool.begin().await?;
        Ok(get_meta(&mut tx, META_FOLDER).await?.filter(|p| !p.is_empty()))
    }

    pub async fn status(&self) -> AppResult<FolderStatus> {
        let path = self.path().await?;
        let known = self.known.lock().await;
        Ok(FolderStatus { path, ..known.status.clone() })
    }

    pub async fn count(&self, path: &str) -> AppResult<usize> {
        list(Path::new(path)).map(|l| l.len()).map_err(|_| no_folder())
    }

    pub async fn choose(&self, path: Option<&str>) -> AppResult<FolderStatus> {
        if let Some(path) = path {
            let folder = Path::new(path);
            let probe = folder.join(".self-manager.tmp");
            if !folder.is_absolute() || std::fs::write(&probe, b"").and_then(|()| std::fs::remove_file(&probe)).is_err() {
                return Err(no_folder());
            }
        }
        {
            let mut known = self.known.lock().await;
            if self.path().await?.as_deref() != path {
                let _guard = self.svc.write_lock.lock().await;
                let mut tx = self.svc.pool.begin().await?;
                sqlx::query("DELETE FROM note_file").execute(&mut *tx).await?;
                set_meta(&mut tx, META_FOLDER, path.unwrap_or_default()).await?;
                tx.commit().await?;
                *known = Known::default();
            }
        }
        self.run(true).await?;
        let status = self.status().await?;
        self.announce(&status);
        Ok(status)
    }

    pub async fn settle_missing(&self, ids: &[String], delete: bool) -> AppResult<FolderStatus> {
        let path = self.path().await?;
        for id in ids {
            let mut known = self.known.lock().await;
            let still_missing = known.status.missing.iter().any(|m| m.id == *id);
            let file: Option<String> = sqlx::query_scalar("SELECT file_name FROM note_file WHERE note_id = ?")
                .bind(id)
                .fetch_optional(&self.svc.pool)
                .await?;
            let (Some(folder), Some(file), true) = (&path, file, still_missing) else { continue };
            let folder = Path::new(folder);
            if !folder.is_dir() || folder.join(file).exists() {
                continue;
            }
            if delete {
                match self.svc.note_delete(id).await {
                    Err(e) if e.code != ErrorCode::NotFound => return Err(e),
                    _ => {}
                }
            }
            let _guard = self.svc.write_lock.lock().await;
            sqlx::query("DELETE FROM note_file WHERE note_id = ?").bind(id).execute(&self.svc.pool).await?;
            known.missing_since.remove(id);
        }
        self.run(true).await?;
        self.status().await
    }

    fn announce(&self, status: &FolderStatus) {
        let payload = serde_json::to_value(status).unwrap_or_default();
        self.svc.plat.events.emit(CHANGED_EVENT, payload);
    }

    pub async fn run(&self, notes_changed: bool) -> AppResult<()> {
        let mut known = self.known.lock().await;
        let Some(path) = self.path().await? else { return Ok(()) };
        let folder = PathBuf::from(&path);
        let before = known.status.clone();
        let Ok(listing) = list(&folder) else {
            known.listing = None;
            known.status = FolderStatus { path: Some(path), problem: Some(FolderProblem::Unavailable), ..Default::default() };
            if known.status != before {
                self.announce(&known.status);
            }
            return Ok(());
        };
        if !notes_changed && known.listing.as_ref() == Some(&listing) {
            return Ok(());
        }

        let mut pass = Pass::start(self, folder, &mut known, listing).await?;
        let done = pass.go().await;
        let (missing, skipped) = (pass.missing(), std::mem::take(&mut pass.skipped));
        let (listing, settled) = (std::mem::take(&mut pass.listing), !pass.unsettled && !pass.write_failed);
        let (write_failed, touched) = (pass.write_failed, pass.notes_changed);
        known.listing = (settled && done.is_ok()).then_some(listing);
        known.status = FolderStatus {
            path: Some(path),
            problem: write_failed.then_some(FolderProblem::WriteFailed),
            skipped,
            missing,
        };
        if known.status != before {
            self.announce(&known.status);
        }
        drop(known);
        if touched {
            self.svc.emit_data_changed(&["notes"]);
        }
        done
    }
}

impl<'a> Pass<'a> {
    async fn start(owner: &'a NoteFolder, folder: PathBuf, known: &'a mut Known, listing: Listing) -> AppResult<Self> {
        let mut tx = owner.svc.pool.begin().await?;
        let links = sqlx::query_as("SELECT note_id, file_name, file_hash, body_hash, version FROM note_file ORDER BY file_name")
            .fetch_all(&mut *tx)
            .await?;
        let heads: Vec<Head> =
            sqlx::query_as("SELECT id, title, json_extract(versions, '$.note') AS version, deleted_at FROM note ORDER BY created_at, id")
                .fetch_all(&mut *tx)
                .await?;
        Ok(Self {
            svc: &owner.svc,
            trash: owner.trash,
            settle: owner.settle,
            missing_after: owner.missing_after,
            folder,
            known,
            listing,
            links,
            heads: heads.into_iter().map(|h| (h.id.clone(), h)).collect(),
            skipped: Vec::new(),
            write_failed: false,
            unsettled: false,
            notes_changed: false,
        })
    }

    async fn go(&mut self) -> AppResult<()> {
        self.known.hashes.retain(|name, _| self.listing.contains_key(name));
        self.forget_unknown_notes().await?;
        self.follow_names().await?;
        for link in self.links.clone() {
            if self.listing.contains_key(&link.file_name) {
                self.compare(link).await?;
            }
        }
        self.take_new_files().await?;
        self.write_new_notes().await?;
        self.write_pictures().await
    }

    fn missing(&self) -> Vec<MissingFile> {
        self.links
            .iter()
            .filter(|l| self.known.missing_since.get(&l.note_id).is_some_and(|t| t.elapsed() >= self.missing_after))
            .filter_map(|l| self.heads.get(&l.note_id))
            .map(|h| MissingFile { id: h.id.clone(), title: h.title.clone() })
            .collect()
    }

    fn live(&self, id: &str) -> bool {
        self.heads.get(id).is_some_and(|h| h.deleted_at.is_none())
    }

    async fn keep(&mut self, link: Link) -> AppResult<()> {
        let _guard = self.svc.write_lock.lock().await;
        let mut tx = self.svc.pool.begin().await?;
        put_link(&mut tx, &link).await?;
        tx.commit().await?;
        drop(_guard);
        self.remember(link);
        Ok(())
    }

    fn remember(&mut self, link: Link) {
        self.links.retain(|l| l.note_id != link.note_id);
        self.links.push(link);
    }

    async fn drop_link(&mut self, id: &str) -> AppResult<()> {
        let _guard = self.svc.write_lock.lock().await;
        sqlx::query("DELETE FROM note_file WHERE note_id = ?").bind(id).execute(&self.svc.pool).await?;
        self.links.retain(|l| l.note_id != id);
        self.known.missing_since.remove(id);
        Ok(())
    }

    fn hash_of(&mut self, name: &str) -> Option<String> {
        let stat = *self.listing.get(name)?;
        if let Some((seen, hash)) = self.known.hashes.get(name) {
            if *seen == stat {
                return Some(hash.clone());
            }
        }
        let age = SystemTime::now().duration_since(stat.0).unwrap_or(Duration::MAX);
        if age < self.settle {
            self.unsettled = true;
            return None;
        }
        match std::fs::read(self.folder.join(name)) {
            Ok(bytes) => {
                let hash = hash(&bytes);
                self.known.hashes.insert(name.to_string(), (stat, hash.clone()));
                Some(hash)
            }
            Err(_) => {
                self.unsettled = true;
                None
            }
        }
    }

    fn read(&mut self, name: &str) -> Option<(String, String)> {
        let expected = self.hash_of(name)?;
        let bytes = std::fs::read(self.folder.join(name)).ok()?;
        if hash(&bytes) != expected {
            self.unsettled = true;
            return None;
        }
        let Some(text) = text_of(&bytes) else {
            self.skipped.push(name.to_string());
            return None;
        };
        Some((expected, text))
    }

    async fn forget_unknown_notes(&mut self) -> AppResult<()> {
        for link in self.links.clone() {
            let there = self.listing.keys().any(|n| n.to_lowercase() == link.file_name.to_lowercase());
            if !self.heads.contains_key(&link.note_id) || (!there && !self.live(&link.note_id)) {
                self.drop_link(&link.note_id).await?;
            }
        }
        Ok(())
    }

    async fn follow_names(&mut self) -> AppResult<()> {
        let linked: HashSet<String> = self.links.iter().map(|l| l.file_name.clone()).collect();
        let mut unknown: Vec<String> = self.listing.keys().filter(|n| !linked.contains(*n)).cloned().collect();
        let absent: Vec<Link> = self.links.iter().filter(|l| !self.listing.contains_key(&l.file_name)).cloned().collect();
        let gone: HashSet<&str> = absent.iter().map(|l| l.note_id.as_str()).collect();
        self.known.missing_since.retain(|id, _| gone.contains(id.as_str()));
        for link in &absent {
            let same_name = unknown.iter().find(|n| n.to_lowercase() == link.file_name.to_lowercase()).cloned();
            let new_name = match same_name {
                Some(name) => Some(name),
                None => {
                    let mut same = Vec::new();
                    for name in &unknown {
                        if self.hash_of(name).as_deref() == Some(&link.file_hash) {
                            same.push(name.clone());
                        }
                    }
                    let alone = absent.iter().filter(|l| l.file_hash == link.file_hash).count() == 1;
                    (alone && same.len() == 1).then(|| same.remove(0))
                }
            };
            let Some(name) = new_name else {
                let since = self.known.missing_since.entry(link.note_id.clone()).or_insert_with(Instant::now);
                self.unsettled |= since.elapsed() < self.missing_after;
                continue;
            };
            unknown.retain(|n| *n != name);
            self.known.missing_since.remove(&link.note_id);
            let mut link = link.clone();
            if self.live(&link.note_id) {
                let note = self.svc.note_get(&link.note_id).await?;
                let had_the_latest = note.version == link.version;
                let named = self.save(&note, &title_of(&name), &note.body, &note.version, None).await?;
                if had_the_latest {
                    link.version = named.version;
                }
            }
            link.file_name = name;
            self.keep(link).await?;
        }
        Ok(())
    }

    async fn save(
        &mut self,
        old: &Note,
        title: &str,
        body: &str,
        version: &str,
        link: Option<(&str, &str)>,
    ) -> AppResult<Note> {
        let guard = self.svc.write_lock.lock().await;
        let mut tx = self.svc.pool.begin().await?;
        let saved = super::save(&mut tx, &old.id, title, body, version, &self.svc.plat).await?;
        let link = link.map(|(file_name, file_hash)| Link {
            note_id: old.id.clone(),
            file_name: file_name.to_string(),
            file_hash: file_hash.to_string(),
            body_hash: hash(saved.note.body.as_bytes()),
            version: saved.note.version.clone(),
        });
        if let Some(link) = &link {
            put_link(&mut tx, link).await?;
        }
        tx.commit().await?;
        drop(guard);
        self.notes_changed |= saved.note.version != old.version;
        self.heads.insert(
            old.id.clone(),
            Head {
                id: old.id.clone(),
                title: saved.note.title.clone(),
                version: saved.note.version.clone(),
                deleted_at: None,
            },
        );
        if let Some(link) = link {
            self.remember(link);
        }
        Ok(saved.note)
    }

    async fn compare(&mut self, link: Link) -> AppResult<()> {
        let Some(now) = self.hash_of(&link.file_name) else { return Ok(()) };
        let live = self.live(&link.note_id);
        if now != link.file_hash {
            let Some((hash_now, text)) = self.read(&link.file_name) else { return Ok(()) };
            let body = self.with_app_pictures(&text).await;
            let (note, base) = if live {
                let note = self.svc.note_get(&link.note_id).await?;
                let text_untouched = hash(note.body.as_bytes()) == link.body_hash;
                let base = if text_untouched { note.version.clone() } else { link.version.clone() };
                (note, base)
            } else {
                let title = title_of(&link.file_name);
                let gone = Note { id: link.note_id.clone(), title, body: String::new(), version: String::new(), updated_at: 0, color: None };
                (gone, link.version.clone())
            };
            return match self.save(&note, &note.title, &body, &base, Some((&link.file_name, &hash_now))).await {
                Ok(saved) if !named_after(&link.file_name, &saved.title) => {
                    match self.links.iter().find(|l| l.note_id == saved.id).cloned() {
                        Some(link) => self.write_changed(link).await,
                        None => Ok(()),
                    }
                }
                Ok(_) => Ok(()),
                Err(e) if e.code == ErrorCode::Validation => {
                    self.skipped.push(link.file_name);
                    Ok(())
                }
                Err(e) => Err(e),
            };
        }
        if !live {
            let path = self.folder.join(&link.file_name);
            if (self.trash)(&path).is_err() || path.exists() {
                self.write_failed = true;
                return Ok(());
            }
            self.listing.remove(&link.file_name);
            return self.drop_link(&link.note_id).await;
        }
        if self.heads.get(&link.note_id).is_some_and(|h| h.version != link.version) {
            self.write_changed(link).await?;
        }
        Ok(())
    }

    async fn write_changed(&mut self, mut link: Link) -> AppResult<()> {
        let note = self.svc.note_get(&link.note_id).await?;
        if !named_after(&link.file_name, &note.title) {
            let mut taken = self.taken();
            taken.remove(&link.file_name.to_lowercase());
            let name = free_name(&note.title, &taken);
            let (from, to) = (self.folder.join(&link.file_name), self.folder.join(&name));
            let only_case = name.to_lowercase() == link.file_name.to_lowercase();
            if (!only_case && to.exists()) || std::fs::rename(from, to).is_err() {
                self.write_failed = true;
                return Ok(());
            }
            if let Some(stat) = self.listing.remove(&link.file_name) {
                self.listing.insert(name.clone(), stat);
                self.known.hashes.insert(name.clone(), (stat, link.file_hash.clone()));
            }
            link.file_name = name;
            self.keep(link.clone()).await?;
        }
        let body_hash = hash(note.body.as_bytes());
        if body_hash != link.body_hash {
            let old = self.listing.get(&link.file_name).copied();
            if !self.write(&link.file_name, &note.body, old) {
                return Ok(());
            }
            link.file_hash = body_hash.clone();
            link.body_hash = body_hash;
        }
        link.version = note.version;
        self.keep(link).await
    }

    fn write(&mut self, name: &str, body: &str, replaces: Option<Stat>) -> bool {
        match put(&self.folder, name, body.as_bytes(), replaces) {
            Ok(stat) => {
                self.listing.insert(name.to_string(), stat);
                self.known.hashes.insert(name.to_string(), (stat, hash(body.as_bytes())));
                true
            }
            Err(e) if e.kind() == io::ErrorKind::ResourceBusy => {
                self.unsettled = true;
                false
            }
            Err(_) => {
                self.write_failed = true;
                false
            }
        }
    }

    fn taken(&self) -> HashSet<String> {
        let links = self.links.iter().map(|l| l.file_name.to_lowercase());
        self.listing.keys().map(|n| n.to_lowercase()).chain(links).collect()
    }

    fn unlinked_notes(&self) -> Vec<String> {
        let linked: HashSet<&str> = self.links.iter().map(|l| l.note_id.as_str()).collect();
        let mut free: Vec<String> =
            self.heads.values().filter(|h| h.deleted_at.is_none() && !linked.contains(h.id.as_str())).map(|h| h.id.clone()).collect();
        free.sort();
        free
    }

    async fn take_new_files(&mut self) -> AppResult<()> {
        let linked: HashSet<String> = self.links.iter().map(|l| l.file_name.clone()).collect();
        let new: Vec<String> = self.listing.keys().filter(|n| !linked.contains(*n)).cloned().collect();
        for name in new {
            let Some((file_hash, text)) = self.read(&name) else { continue };
            let body = self.with_app_pictures(&text).await;
            let mut same = None;
            for id in self.unlinked_notes() {
                if self.heads.get(&id).is_some_and(|h| named_after(&name, &h.title)) {
                    let note = self.svc.note_get(&id).await?;
                    if note.body == body {
                        same = Some(note);
                        break;
                    }
                }
            }
            if let Some(note) = same {
                let body_hash = hash(note.body.as_bytes());
                self.keep(Link { note_id: note.id, file_name: name, file_hash, body_hash, version: note.version }).await?;
                continue;
            }
            let guard = self.svc.write_lock.lock().await;
            let mut tx = self.svc.pool.begin().await?;
            let note = super::create(&mut tx, &title_of(&name), &body, &self.svc.plat).await?;
            let link = Link {
                note_id: note.id.clone(),
                file_name: name,
                file_hash,
                body_hash: hash(note.body.as_bytes()),
                version: note.version.clone(),
            };
            put_link(&mut tx, &link).await?;
            tx.commit().await?;
            drop(guard);
            self.notes_changed = true;
            self.heads.insert(note.id.clone(), Head { id: note.id, title: note.title, version: note.version, deleted_at: None });
            self.remember(link);
        }
        Ok(())
    }

    async fn write_new_notes(&mut self) -> AppResult<()> {
        if self.unsettled && self.has_unread_files() {
            return Ok(());
        }
        for id in self.unlinked_notes() {
            let note = match self.svc.note_get(&id).await {
                Ok(note) => note,
                Err(e) if e.code == ErrorCode::NotFound => continue,
                Err(e) => return Err(e),
            };
            let name = free_name(&note.title, &self.taken());
            if self.write(&name, &note.body, None) {
                let body_hash = hash(note.body.as_bytes());
                self.keep(Link { note_id: id, file_name: name, file_hash: body_hash.clone(), body_hash, version: note.version })
                    .await?;
            }
        }
        Ok(())
    }

    fn has_unread_files(&self) -> bool {
        self.listing.keys().any(|n| !self.known.hashes.contains_key(n))
    }

    async fn write_pictures(&mut self) -> AppResult<()> {
        let bodies: Vec<String> =
            sqlx::query_scalar("SELECT body FROM note WHERE deleted_at IS NULL AND instr(body, 'images/') > 0")
                .fetch_all(&self.svc.pool)
                .await?;
        let wanted: BTreeSet<&str> = bodies.iter().flat_map(|b| images::used_in(b)).collect();
        if wanted.is_empty() {
            return Ok(());
        }
        let folder = self.folder.join(IMAGES);
        let there: HashSet<String> = std::fs::read_dir(&folder)
            .map(|all| all.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
            .unwrap_or_default();
        for id in wanted {
            if there.iter().any(|name| name.strip_prefix(id).is_some_and(|rest| rest.starts_with('.'))) {
                continue;
            }
            let image = match self.svc.note_image_file(id).await {
                Ok(image) => image,
                Err(e) if e.code == ErrorCode::NotFound => continue,
                Err(e) => return Err(e),
            };
            let name = format!("{id}.{}", image.extension);
            if std::fs::create_dir_all(&folder).and_then(|()| put(&folder, &name, &image.bytes, None)).is_err() {
                self.write_failed = true;
            }
        }
        Ok(())
    }

    async fn with_app_pictures(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut from = 0;
        for picture in pictures(text) {
            let Some(name) = self.take_picture(&picture.target).await else { continue };
            if picture.target == format!("{IMAGES}/{name}") {
                continue;
            }
            out.push_str(&text[from..picture.from]);
            out.push_str(&format!("![]({IMAGES}/{name})"));
            from = picture.to;
        }
        out.push_str(&text[from..]);
        out
    }

    fn find_picture(&self, target: &str) -> Option<PathBuf> {
        let target = Path::new(target);
        if !target.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
            return None;
        }
        let root = self.folder.canonicalize().ok()?;
        [self.folder.join(target), self.folder.join(IMAGES).join(target)]
            .into_iter()
            .filter_map(|p| p.canonicalize().ok())
            .find(|p| p.starts_with(&root) && p.is_file())
    }

    async fn take_picture(&mut self, target: &str) -> Option<String> {
        let path = self.find_picture(target)?;
        let stat = stat_of(&path).ok()?;
        if let Some((seen, name)) = self.known.pictures.get(&path) {
            if *seen == stat {
                return name.clone();
            }
        }
        let name = if stat.1 > PICTURE_MAX {
            None
        } else {
            let bytes = std::fs::read(&path).ok()?;
            let small = tokio::task::spawn_blocking(move || images::fit(bytes)).await.ok()?;
            match small {
                Some(bytes) => self.svc.note_image_add(&BASE64_STANDARD.encode(bytes)).await.ok(),
                None => None,
            }
        };
        self.known.pictures.insert(path, (stat, name.clone()));
        name
    }
}

#[cfg(test)]
#[path = "folder_tests.rs"]
mod tests;
