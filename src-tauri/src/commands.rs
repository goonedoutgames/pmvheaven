//! Tauri commands (the frontend's whole backend API).

use crate::account::{self, AccountSyncReport};
use crate::error::{Error, Result};
use crate::import_v2::{self, ImportReport};
use crate::model::{Account, Page, Video, VideoDetail};
use crate::pmv::passthrough_allowed;
use crate::state::{AppState, SyncStatus};
use crate::store::{HistoryItem, MarkItem};
use crate::sync::{self, oauth, SyncConfig, SyncReport};
use reqwest::Method;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

type S<'a> = State<'a, Arc<AppState>>;
type Query = Vec<(String, String)>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    proxy_base: String,
    device: String,
    device_name: String,
    data_dir: String,
    account: Option<Account>,
    platform: &'static str,
    v2_db_found: bool,
}

#[tauri::command]
pub fn app_info(st: S<'_>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        proxy_base: st.proxy_base.clone(),
        device: st.device.clone(),
        device_name: st.device_name.clone(),
        data_dir: st.data_dir.display().to_string(),
        account: st.pmv.account(),
        platform: std::env::consts::OS,
        v2_db_found: st.data_dir.join("pmvheaven_v2.db").exists(),
    }
}

/* -------------------------------- auth -------------------------------- */

#[tauri::command]
pub async fn auth_sign_in(st: S<'_>, email: String, password: String, remember: bool) -> Result<Account> {
    let acct = st.pmv.sign_in(email.trim(), &password, remember).await?;
    let st2 = st.inner().clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = account::sync(&st2).await {
            log::warn!("post-login account sync failed: {e}");
        }
    });
    Ok(acct)
}

#[tauri::command]
pub async fn auth_sign_out(st: S<'_>) -> Result<()> {
    st.pmv.sign_out().await;
    Ok(())
}

#[tauri::command]
pub async fn auth_refresh(st: S<'_>) -> Result<Option<Account>> {
    if !st.pmv.signed_in() {
        return Ok(None);
    }
    st.pmv.refresh_account().await
}

#[tauri::command]
pub async fn account_sync(st: S<'_>) -> Result<AccountSyncReport> {
    account::sync(&st).await
}

/* ------------------------------- browsing ------------------------------- */

#[tauri::command]
pub async fn videos_list(st: S<'_>, query: Query) -> Result<Page<Video>> {
    st.pmv.videos(query).await
}

#[tauri::command]
pub async fn videos_search(st: S<'_>, query: Query) -> Result<Page<Video>> {
    st.pmv.search(query).await
}

/// Any endpoint that returns a video list (trending, random, related, user lists…).
#[tauri::command]
pub async fn videos_from(st: S<'_>, path: String, query: Query, auth: bool) -> Result<Page<Video>> {
    if !passthrough_allowed(&Method::GET, &path) {
        return Err(Error::msg("endpoint not allowed"));
    }
    st.pmv.list(&path, query, auth).await
}

#[tauri::command]
pub async fn video_get(st: S<'_>, id: String) -> Result<VideoDetail> {
    let d = st.pmv.video(&id).await?;
    st.store.cache_videos(std::slice::from_ref(&d.video))?;
    Ok(d)
}

#[tauri::command]
pub async fn videos_bulk(st: S<'_>, ids: Vec<String>) -> Result<Vec<Video>> {
    let v = st.pmv.bulk(&ids).await?;
    st.store.cache_videos(&v)?;
    Ok(v)
}

/// Generic, allow-listed API passthrough for the long tail of endpoints
/// (comments, playlists, subscriptions, notifications, autocomplete…).
#[tauri::command]
pub async fn api(
    st: S<'_>,
    method: String,
    path: String,
    query: Option<Query>,
    body: Option<Value>,
    timeout_ms: Option<u64>,
) -> Result<Value> {
    let m = Method::from_bytes(method.to_uppercase().as_bytes()).map_err(|_| Error::msg("bad method"))?;
    if !passthrough_allowed(&m, &path) {
        return Err(Error::msg(format!("endpoint not allowed: {method} {path}")));
    }
    let auth = st.pmv.signed_in();
    if m != Method::GET && !auth {
        return Err(Error::NotSignedIn);
    }
    // Capped so a page can't hold a request open indefinitely.
    let timeout = timeout_ms.map(|ms| std::time::Duration::from_millis(ms.clamp(1_000, 120_000)));
    st.pmv.call_with(m, &path, &query.unwrap_or_default(), body, auth, timeout).await
}

#[tauri::command]
pub async fn video_rate(st: S<'_>, id: String, action: String) -> Result<Value> {
    st.pmv.rate(&id, &action).await
}

/* ------------------------------- playback ------------------------------- */

#[tauri::command]
pub async fn play_started(st: S<'_>, video: Video) -> Result<()> {
    st.store.cache_videos(std::slice::from_ref(&video))?;
    let ev = st.new_event("watch", &video.id, json!({ "s": AppState::snapshot(&video) }));
    st.emit(vec![ev])?;
    let pmv = st.pmv.clone();
    let id = video.id.clone();
    tauri::async_runtime::spawn(async move { pmv.record_view(&id).await });
    Ok(())
}

/// `commit` = also write a synced progress event and update the site
/// (on pause, video change, close). Otherwise only the local cache changes.
#[tauri::command]
pub async fn play_progress(st: S<'_>, id: String, position: f64, duration: f64, commit: bool) -> Result<()> {
    st.store.set_position(&id, position, duration)?;
    if commit {
        let ev = st.new_event("progress", &id, json!({ "p": (position * 10.0).round() / 10.0, "dur": duration.round() }));
        st.emit(vec![ev])?;
        let pmv = st.pmv.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = pmv.push_progress(&id, position, duration).await {
                log::debug!("progress push failed: {e}");
            }
        });
    }
    Ok(())
}

#[tauri::command]
pub fn resume_position(st: S<'_>, id: String) -> Option<(f64, f64)> {
    st.store.position(&id)
}

/* ------------------------------- library ------------------------------- */

#[tauri::command]
pub fn history_list(st: S<'_>, limit: u32, offset: u32, q: Option<String>) -> Result<Vec<HistoryItem>> {
    let q = q.filter(|s| !s.trim().is_empty());
    st.store.history(limit.min(500), offset, q.as_deref())
}

#[tauri::command]
pub fn history_remove(st: S<'_>, ids: Vec<String>) -> Result<()> {
    let evs = ids.iter().map(|id| st.new_event("hist_del", id, Value::Null)).collect();
    st.emit(evs)
}

#[tauri::command]
pub async fn history_clear(st: S<'_>, also_site: bool) -> Result<()> {
    let ev = st.new_event("hist_clear", "", Value::Null);
    st.emit(vec![ev])?;
    if also_site && st.pmv.signed_in() {
        st.pmv.call(Method::DELETE, "/user/history", &[], None, true).await?;
    }
    Ok(())
}

#[tauri::command]
pub fn progress_map(st: S<'_>) -> Result<serde_json::Map<String, Value>> {
    st.store.progress_map()
}

#[tauri::command]
pub fn marks_list(st: S<'_>, kind: String) -> Result<Vec<MarkItem>> {
    st.store.marks(&kind)
}

#[tauri::command]
pub fn mark_keys(st: S<'_>, kind: String) -> Result<Vec<String>> {
    st.store.mark_keys(&kind)
}

/// Set a synced mark. kinds: fav, wl (also mirrored to the site), hide,
/// block (uploader), preset (saved filters), pin (pinned tags) …
#[tauri::command]
pub async fn mark_set(st: S<'_>, kind: String, key: String, on: bool, video: Option<Video>, data: Option<Value>) -> Result<()> {
    if kind.is_empty() || key.is_empty() || kind.contains(':') {
        return Err(Error::msg("bad mark"));
    }
    let mut x = json!({ "on": on });
    if let Some(v) = &video {
        st.store.cache_videos(std::slice::from_ref(v))?;
        x["s"] = AppState::snapshot(v);
    }
    if let Some(d) = data {
        x["data"] = d;
    }
    let ev = st.new_event("mark", &format!("{kind}:{key}"), x);
    st.emit(vec![ev])?;
    if (kind == "fav" || kind == "wl") && st.pmv.signed_in() {
        if let Err(e) = st.pmv.set_flag(&key, &kind, on).await {
            log::warn!("site {kind} update failed: {e}");
        }
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    history: i64,
    favorites: usize,
    watch_later: usize,
    events: i64,
}

#[tauri::command]
pub fn library_stats(st: S<'_>) -> Result<LibraryStats> {
    Ok(LibraryStats {
        history: st.store.history_count(),
        favorites: st.store.mark_keys("fav")?.len(),
        watch_later: st.store.mark_keys("wl")?.len(),
        events: st.store.event_count(),
    })
}

/* --------------------------------- sync --------------------------------- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncInfo {
    config: SyncConfig,
    status: SyncStatus,
    dropbox_ready: bool,
    google_ready: bool,
    redirect_uri: String,
}

#[tauri::command]
pub fn sync_info(st: S<'_>) -> SyncInfo {
    let config = st.sync_config();
    SyncInfo {
        dropbox_ready: !sync::dropbox_key(&config).is_empty(),
        google_ready: !sync::google_client(&config, &st.secrets).0.is_empty(),
        redirect_uri: oauth::redirect_uri(),
        status: st.sync_status.lock().clone(),
        config,
    }
}

#[tauri::command]
pub async fn sync_now(st: S<'_>) -> Result<Option<SyncReport>> {
    st.sync_now().await
}

/// Save advanced OAuth client settings (bring-your-own app keys).
#[tauri::command]
pub fn sync_set_keys(st: S<'_>, dropbox_app_key: Option<String>, google_client_id: Option<String>, google_client_secret: Option<String>) -> Result<()> {
    let mut cfg = st.sync_config();
    cfg.dropbox_app_key = dropbox_app_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    cfg.google_client_id = google_client_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(sec) = google_client_secret {
        st.secrets.set("google_client_secret", Value::String(sec.trim().to_string()));
    }
    st.set_sync_config(&cfg)
}

#[tauri::command]
pub async fn sync_connect(app: tauri::AppHandle, st: S<'_>, provider: String, local_path: Option<String>) -> Result<SyncInfo> {
    let mut cfg = st.sync_config();
    // Leaving the old provider: drop its tokens.
    if let Some(p) = sync::provider_of(&cfg.provider) {
        if cfg.provider != provider {
            oauth::revoke(&st.http_long, &st.secrets, p).await;
        }
    }
    match provider.as_str() {
        "local" => {
            let path = local_path.ok_or_else(|| Error::msg("Choose a folder"))?;
            let root = std::path::PathBuf::from(&path).join("PMVHeaven Sync");
            std::fs::create_dir_all(root.join("events"))?;
            let readme = root.join("README.txt");
            if !readme.exists() {
                let _ = std::fs::write(
                    readme,
                    "This folder holds your PMVHeaven library (watch history, favorites, watch later, presets).\n\
                     Each device appends its own files under events/. Keep this folder synced between devices with\n\
                     any sync tool. Deleting it removes your synced library.\n",
                );
            }
            cfg.local_path = Some(root.display().to_string());
        }
        "dropbox" | "gdrive" => {
            let p = sync::provider_of(&provider).unwrap();
            let (client_id, secret) = if provider == "dropbox" {
                (sync::dropbox_key(&cfg), String::new())
            } else {
                sync::google_client(&cfg, &st.secrets)
            };
            oauth::link(&st.http_long, &st.secrets, p, &client_id, &secret, |url| {
                app.opener().open_url(url, None::<&str>).map_err(|e| Error::msg(e.to_string()))
            })
            .await?;
        }
        "" => {}
        _ => return Err(Error::msg("unknown provider")),
    }
    cfg.provider = provider;
    cfg.label = None;
    st.set_sync_config(&cfg)?;
    st.store.reset_sync_state()?;
    if let Ok(Some(b)) = sync::backend_for(&cfg, &st.http_long, &st.secrets) {
        cfg.label = b.describe().await.ok();
        st.set_sync_config(&cfg)?;
        st.sync_status.lock().label = cfg.label.clone();
        // First sync right away (merge both sides).
        if let Err(e) = st.sync_now().await {
            log::warn!("initial sync failed: {e}");
        }
    }
    Ok(sync_info(st))
}

/* --------------------------------- data --------------------------------- */

/// The v2 app's saved queue and last-playing video, for a one-time merge.
#[tauri::command]
pub fn v2_session(st: S<'_>) -> import_v2::V2Session {
    import_v2::read_session(&st.data_dir)
}

#[tauri::command]
pub fn import_v2(st: S<'_>, path: Option<String>) -> Result<ImportReport> {
    let p = path.map(std::path::PathBuf::from).unwrap_or_else(|| st.data_dir.join("pmvheaven_v2.db"));
    if !p.exists() {
        return Err(Error::msg("No v2 database found"));
    }
    let rep = import_v2::import(&st, &p)?;
    st.store.set_setting("v2_imported", "1")?;
    Ok(rep)
}

/// Write a portable copy of the synced log as JSON Lines (a plain backup the
/// user owns; it can be dropped into any sync folder's `events/`).
#[tauri::command]
pub fn export_library(st: S<'_>, path: String) -> Result<usize> {
    let all = st.store.all_events()?;
    let mut out = String::new();
    for e in &all {
        out.push_str(&serde_json::to_string(e)?);
        out.push('\n');
    }
    std::fs::write(path, out)?;
    Ok(all.len())
}

#[tauri::command]
pub fn import_library(st: S<'_>, path: String) -> Result<usize> {
    let bytes = std::fs::read(path)?;
    let evs = sync::decode(&bytes);
    let n = st.store.ingest(&evs, false)?;
    st.sync_kick.notify_one();
    Ok(n)
}

/// Drop the local cache. With a sync folder linked it rebuilds on next sync.
#[tauri::command]
pub async fn reset_local(st: S<'_>) -> Result<()> {
    let _g = st.sync_lock.lock().await;
    st.store.wipe()
}

#[tauri::command]
pub fn open_external(app: tauri::AppHandle, url: String) -> Result<()> {
    let ok = url.starts_with("https://pmvhaven.com/") || url.starts_with("https://github.com/goonedoutgames/");
    if !ok {
        return Err(Error::msg("refusing to open this url"));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| Error::msg(e.to_string()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    latest: String,
    url: String,
    newer: bool,
}

#[tauri::command]
pub async fn check_update(st: S<'_>) -> Result<Option<UpdateInfo>> {
    let res = st
        .pmv
        .http()
        .get("https://api.github.com/repos/goonedoutgames/pmvheaven/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;
    if !res.status().is_success() {
        return Ok(None);
    }
    let v: Value = res.json().await?;
    let tag = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let url = v["html_url"].as_str().unwrap_or("").to_string();
    let parse = |s: &str| s.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let newer = parse(&tag) > parse(env!("CARGO_PKG_VERSION"));
    Ok(Some(UpdateInfo { latest: tag, url, newer }))
}
