//! Self-update. Windows is in [`windows`]; the rest of this file is the Android app, updated from this repository's GitHub Releases.
//!
//! Trust comes from three checks: the manifest and the APK are fetched only from GitHub's
//! hosts over HTTPS (every redirect hop is checked), the APK must match the manifest's
//! SHA-256, and Android refuses an APK that is not signed with the app's own release key.

#[cfg(windows)]
pub mod windows;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

const MANIFEST_URL: &str =
    "https://github.com/Letrung623/Self_Manager/releases/latest/download/android-latest.json";
const GITHUB_HOSTS: &[&str] =
    &["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
pub const CHECK_EVERY_MS: i64 = 24 * 60 * 60 * 1000;
pub const MAX_APK_BYTES: u64 = 200 * 1024 * 1024;

pub const META_ENABLED: &str = "auto_update";
pub const META_CHECKED_AT: &str = "auto_update_checked_at";
pub const META_LAST: &str = "auto_update_last";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub apk_url: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatus {
    pub available: bool,
    pub enabled: bool,
    pub version: String,
    /// The page may ask for a check now and install when the user says so (Windows).
    pub can_check: bool,
    /// Downloaded and ready to install.
    pub ready_version: Option<String>,
}

pub fn manifest_url() -> &'static str {
    #[cfg(debug_assertions)]
    if let Some(url) = option_env!("SM_UPDATE_MANIFEST_URL") {
        return url;
    }
    MANIFEST_URL
}

pub fn allowed_url(url: &str) -> bool {
    let Ok(u) = Url::parse(url) else { return false };
    let host = u.host_str().unwrap_or("");
    if u.scheme() == "https" && u.port().is_none() && GITHUB_HOSTS.contains(&host) {
        return true;
    }
    // Debug builds may test against the development machine: the emulator's 10.0.2.2, or
    // 127.0.0.1 forwarded with `adb reverse` (newer Android blocks apps from the local network).
    // Release builds never allow either.
    cfg!(debug_assertions) && u.scheme() == "http" && matches!(host, "10.0.2.2" | "127.0.0.1")
}

fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut parts = v.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

pub fn is_newer(current: &str, offered: &str) -> bool {
    matches!((parse_version(current), parse_version(offered)), (Some(c), Some(o)) if o > c)
}

pub fn parse_manifest(bytes: &[u8]) -> Result<Manifest, String> {
    let m: Manifest = serde_json::from_slice(bytes).map_err(|_| "manifest is not valid JSON".to_string())?;
    if parse_version(&m.version).is_none() {
        return Err(format!("bad version {:?}", m.version));
    }
    if !allowed_url(&m.apk_url) {
        return Err("APK address is not on GitHub".to_string());
    }
    if m.sha256.len() != 64 || !m.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("bad SHA-256".to_string());
    }
    Ok(Manifest { sha256: m.sha256.to_ascii_lowercase(), ..m })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn check_due(now_ms: i64, last_ms: Option<i64>) -> bool {
    last_ms.is_none_or(|t| now_ms < t || now_ms - t >= CHECK_EVERY_MS)
}

#[cfg(target_os = "android")]
pub mod android {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use self_manager_core::db::{get_meta, set_meta};
    use self_manager_core::service::CoreService;
    use serde::Deserialize;
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Runtime, Wry};

    use super::*;

    struct Installer(PluginHandle<Wry>);

    pub fn init() -> TauriPlugin<Wry> {
        Builder::new("self-update")
            .setup(|app, api| {
                let handle = api.register_android_plugin("app.selfmanager.android", "SelfUpdatePlugin")?;
                app.manage(Installer(handle));
                Ok(())
            })
            .build()
    }

    #[derive(Deserialize)]
    struct Granted {
        granted: bool,
    }

    async fn ask<T: for<'de> Deserialize<'de>>(app: &AppHandle, cmd: &str, payload: serde_json::Value) -> Result<T, String> {
        app.state::<Installer>()
            .0
            .run_mobile_plugin_async::<T>(cmd, payload)
            .await
            .map_err(|e| e.to_string())
    }

    async fn can_install(app: &AppHandle) -> bool {
        ask::<Granted>(app, "canInstall", serde_json::json!({})).await.is_ok_and(|g| g.granted)
    }

    async fn request_install(app: &AppHandle) -> bool {
        ask::<Granted>(app, "requestInstallPermission", serde_json::json!({})).await.is_ok_and(|g| g.granted)
    }

    pub(crate) async fn meta(svc: &CoreService, key: &str) -> Option<String> {
        let mut tx = svc.pool.begin().await.ok()?;
        get_meta(&mut tx, key).await.ok().flatten()
    }

    pub(crate) async fn put(svc: &CoreService, key: &str, value: &str) {
        if let Ok(mut tx) = svc.pool.begin().await {
            if set_meta(&mut tx, key, value).await.is_ok() {
                let _ = tx.commit().await;
            }
        }
    }

    fn version<R: Runtime>(app: &AppHandle<R>) -> String {
        app.package_info().version.to_string()
    }

    pub async fn status(app: &AppHandle, svc: &CoreService) -> UpdateStatus {
        UpdateStatus {
            available: true,
            enabled: meta(svc, META_ENABLED).await.as_deref() == Some("on"),
            version: version(app),
            can_check: false,
            ready_version: None,
        }
    }

    pub async fn set_enabled(app: &AppHandle, svc: &Arc<CoreService>, on: bool) -> UpdateStatus {
        let on = on && (can_install(app).await || request_install(app).await);
        put(svc, META_ENABLED, if on { "on" } else { "off" }).await;
        if on {
            tauri::async_runtime::spawn(check(app.clone(), svc.clone(), true));
        }
        status(app, svc).await
    }

    pub async fn on_start(app: AppHandle, svc: Arc<CoreService>) {
        if let Ok(dir) = app.path().app_cache_dir() {
            remove_old_apks(&dir);
        }
        check(app, svc, false).await;
    }

    /// Runs on start, on return to the foreground and when the switch is turned on;
    /// `now` skips the once-a-day limit.
    pub async fn check(app: AppHandle, svc: Arc<CoreService>, now: bool) {
        static RUNNING: AtomicBool = AtomicBool::new(false);
        if RUNNING.swap(true, Ordering::AcqRel) {
            return;
        }
        run_check(&app, &svc, now).await;
        RUNNING.store(false, Ordering::Release);
    }

    async fn run_check(app: &AppHandle, svc: &CoreService, force: bool) {
        let on = match meta(svc, META_ENABLED).await.as_deref() {
            Some("on") => {
                let granted = can_install(app).await;
                if !granted {
                    put(svc, META_ENABLED, "off").await;
                }
                granted
            }
            _ => false,
        };
        if !on {
            return;
        }
        let now = chrono::Utc::now().timestamp_millis();
        let last = meta(svc, META_CHECKED_AT).await.and_then(|v| v.parse().ok());
        if !force && !check_due(now, last) {
            return;
        }
        let unmetered = ask::<serde_json::Value>(app, "unmetered", serde_json::json!({}))
            .await
            .is_ok_and(|v| v["unmetered"] == true);
        if !unmetered {
            return;
        }
        let outcome = match app.path().app_cache_dir() {
            Ok(dir) => check_and_install(app, svc, &dir, now).await,
            Err(_) => Err("no cache folder".into()),
        };
        put(svc, META_LAST, &outcome.unwrap_or_else(|e| format!("error: {e}"))).await;
    }

    async fn check_and_install(app: &AppHandle, svc: &CoreService, dir: &std::path::Path, now: i64) -> Result<String, String> {
        let client = client()?;
        let manifest = parse_manifest(&fetch(&client, manifest_url(), 64 * 1024).await?)?;
        put(svc, META_CHECKED_AT, &now.to_string()).await;
        let current = version(app);
        if !is_newer(&current, &manifest.version) {
            return Ok(format!("up to date ({current})"));
        }
        let apk = fetch(&client, &manifest.apk_url, MAX_APK_BYTES).await?;
        if sha256_hex(&apk) != manifest.sha256 {
            return Err("downloaded APK does not match its SHA-256".into());
        }
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("update-{}.apk", manifest.version));
        std::fs::write(&path, &apk).map_err(|e| e.to_string())?;
        ask::<serde_json::Value>(app, "install", serde_json::json!({ "path": path.to_string_lossy() })).await?;
        Ok(format!("installing {}", manifest.version))
    }

    /// reqwest's own message is only the outer layer ("error sending request"); keep the causes.
    fn chain(e: &dyn std::error::Error) -> String {
        let mut text = e.to_string();
        let mut cause = e.source();
        while let Some(c) = cause {
            text.push_str(": ");
            text.push_str(&c.to_string());
            cause = c.source();
        }
        text
    }

    fn remove_old_apks(dir: &std::path::Path) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("update-") && name.ends_with(".apk") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    fn client() -> Result<reqwest::Client, String> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        reqwest::Client::builder()
            .use_preconfigured_tls(
                rustls::ClientConfig::builder()
                    .with_root_certificates(rustls::RootCertStore {
                        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
                    })
                    .with_no_client_auth(),
            )
            // GitHub answers release downloads with redirects to its file hosts; follow only those.
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 || !allowed_url(attempt.url().as_str()) {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|e| e.to_string())
    }

    async fn fetch(client: &reqwest::Client, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        if !allowed_url(url) {
            return Err("address is not on GitHub".into());
        }
        let mut resp = client.get(url).send().await.map_err(|e| chain(&e))?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status().as_u16()));
        }
        if resp.content_length().is_some_and(|n| n > limit) {
            return Err("file too large".into());
        }
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|e| chain(&e))? {
            body.extend_from_slice(&chunk);
            if body.len() as u64 > limit {
                return Err("file too large".into());
            }
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn only_github_over_https() {
        assert!(allowed_url("https://github.com/Letrung623/Self_Manager/releases/download/v0.2.0/a.apk"));
        assert!(allowed_url("https://objects.githubusercontent.com/x"));
        assert!(allowed_url("https://release-assets.githubusercontent.com/x"));
        assert!(!allowed_url("http://github.com/x"));
        assert!(!allowed_url("https://github.com.evil.example/x"));
        assert!(!allowed_url("https://evil.example/github.com"));
        assert!(!allowed_url("https://github.com:8443/x"));
        assert!(!allowed_url("file:///sdcard/a.apk"));
        assert!(!allowed_url("not a url"));
    }

    #[test]
    fn never_installs_an_older_or_equal_version() {
        assert!(is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("0.9.9", "1.0.0"));
        assert!(is_newer("0.1.0", "v0.2.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.2.0", "0.3"));
        assert!(!is_newer("0.2.0", "0.3.0-beta"));
    }

    #[test]
    fn reads_a_manifest_and_rejects_bad_ones() {
        let ok = format!(
            r#"{{"version":"0.2.0","apk_url":"https://github.com/Letrung623/Self_Manager/releases/download/v0.2.0/SelfManager-0.2.0.apk","sha256":"{}"}}"#,
            SHA.to_uppercase()
        );
        let m = parse_manifest(ok.as_bytes()).unwrap();
        assert_eq!(m.version, "0.2.0");
        assert_eq!(m.sha256, SHA);

        let elsewhere = format!(r#"{{"version":"0.2.0","apk_url":"https://evil.example/a.apk","sha256":"{SHA}"}}"#);
        assert!(parse_manifest(elsewhere.as_bytes()).is_err());
        let short_hash = r#"{"version":"0.2.0","apk_url":"https://github.com/a.apk","sha256":"abc"}"#;
        assert!(parse_manifest(short_hash.as_bytes()).is_err());
        let bad_version = format!(r#"{{"version":"latest","apk_url":"https://github.com/a.apk","sha256":"{SHA}"}}"#);
        assert!(parse_manifest(bad_version.as_bytes()).is_err());
        assert!(parse_manifest(b"<html>").is_err());
    }

    #[test]
    fn hashes_like_sha256sum() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn checks_at_most_once_a_day() {
        let day = CHECK_EVERY_MS;
        assert!(check_due(1_000, None));
        assert!(!check_due(10 * day, Some(10 * day - 1)));
        assert!(check_due(10 * day, Some(9 * day)));
        assert!(check_due(9 * day, Some(10 * day)));
    }

    #[test]
    fn release_builds_ignore_the_emulator_host() {
        assert_eq!(allowed_url("http://10.0.2.2:8000/a.apk"), cfg!(debug_assertions));
        assert_eq!(allowed_url("http://127.0.0.1:8765/a.apk"), cfg!(debug_assertions));
    }
}
