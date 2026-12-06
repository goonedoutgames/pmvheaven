//! Storage backends for the sync folder: a local (externally synced) folder,
//! Dropbox (app folder) and Google Drive (`drive.file` scope).
//!
//! Every backend exposes the same flat namespace of immutable files.

use super::oauth::{self, Provider, Tokens};
use crate::error::{Error, Result};
use crate::secrets::Secrets;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

pub const DRIVE_FOLDER: &str = "PMVHeaven Sync";

#[derive(Debug, Clone)]
pub struct RemoteFile {
    pub name: String,
    /// Backend handle (Drive file id, Dropbox path, or local path).
    pub handle: String,
}

pub enum Backend {
    Local { root: PathBuf },
    Dropbox { http: reqwest::Client, secrets: Arc<Secrets>, client_id: String },
    Drive { http: reqwest::Client, secrets: Arc<Secrets>, client_id: String, client_secret: String, folder: tokio::sync::OnceCell<String> },
}

impl Backend {
    pub fn id(&self) -> &'static str {
        match self {
            Backend::Local { .. } => "local",
            Backend::Dropbox { .. } => "dropbox",
            Backend::Drive { .. } => "gdrive",
        }
    }

    async fn token(&self) -> Result<String> {
        match self {
            Backend::Local { .. } => Ok(String::new()),
            Backend::Dropbox { http, secrets, client_id } => {
                oauth::access_token(http, secrets, Provider::Dropbox, client_id, "").await
            }
            Backend::Drive { http, secrets, client_id, client_secret, .. } => {
                oauth::access_token(http, secrets, Provider::Google, client_id, client_secret).await
            }
        }
    }

    pub async fn list(&self) -> Result<Vec<RemoteFile>> {
        match self {
            Backend::Local { root } => {
                let dir = root.join("events");
                tokio::fs::create_dir_all(&dir).await?;
                let mut out = vec![];
                let mut rd = tokio::fs::read_dir(&dir).await?;
                while let Some(e) = rd.next_entry().await? {
                    let name = e.file_name().to_string_lossy().to_string();
                    // Skip temp files and conflict copies made by sync clients.
                    if name.ends_with(".jsonl") && !name.contains(' ') {
                        out.push(RemoteFile { handle: e.path().to_string_lossy().to_string(), name });
                    }
                }
                Ok(out)
            }
            Backend::Dropbox { http, .. } => {
                let tok = self.token().await?;
                let mut out = vec![];
                let mut res = http
                    .post("https://api.dropboxapi.com/2/files/list_folder")
                    .bearer_auth(&tok)
                    .json(&json!({ "path": "/events", "recursive": false, "limit": 2000 }))
                    .send()
                    .await?;
                loop {
                    if res.status().as_u16() == 409 {
                        return Ok(out); // folder doesn't exist yet
                    }
                    let v: Value = checked(res).await?;
                    for e in v["entries"].as_array().into_iter().flatten() {
                        if e[".tag"] == "file" {
                            let name = e["name"].as_str().unwrap_or("").to_string();
                            if name.ends_with(".jsonl") {
                                out.push(RemoteFile { handle: e["path_lower"].as_str().unwrap_or("").to_string(), name });
                            }
                        }
                    }
                    if !v["has_more"].as_bool().unwrap_or(false) {
                        return Ok(out);
                    }
                    res = http
                        .post("https://api.dropboxapi.com/2/files/list_folder/continue")
                        .bearer_auth(&tok)
                        .json(&json!({ "cursor": v["cursor"] }))
                        .send()
                        .await?;
                }
            }
            Backend::Drive { http, .. } => {
                let tok = self.token().await?;
                let folder = self.drive_folder(&tok).await?;
                let mut out = vec![];
                let mut page: Option<String> = None;
                loop {
                    let mut q = vec![
                        ("q", format!("'{folder}' in parents and trashed = false")),
                        ("fields", "nextPageToken,files(id,name)".into()),
                        ("pageSize", "1000".into()),
                        ("spaces", "drive".into()),
                    ];
                    if let Some(p) = &page {
                        q.push(("pageToken", p.clone()));
                    }
                    let v: Value = checked(http.get("https://www.googleapis.com/drive/v3/files").bearer_auth(&tok).query(&q).send().await?).await?;
                    for f in v["files"].as_array().into_iter().flatten() {
                        let name = f["name"].as_str().unwrap_or("").to_string();
                        if name.ends_with(".jsonl") {
                            out.push(RemoteFile { handle: f["id"].as_str().unwrap_or("").to_string(), name });
                        }
                    }
                    match v["nextPageToken"].as_str() {
                        Some(p) => page = Some(p.to_string()),
                        None => return Ok(out),
                    }
                }
            }
        }
    }

    pub async fn get(&self, f: &RemoteFile) -> Result<Vec<u8>> {
        match self {
            Backend::Local { .. } => Ok(tokio::fs::read(&f.handle).await?),
            Backend::Dropbox { http, .. } => {
                let tok = self.token().await?;
                let res = http
                    .post("https://content.dropboxapi.com/2/files/download")
                    .bearer_auth(&tok)
                    .header("Dropbox-API-Arg", json!({ "path": f.handle }).to_string())
                    .send()
                    .await?;
                Ok(checked_bytes(res).await?)
            }
            Backend::Drive { http, .. } => {
                let tok = self.token().await?;
                let res = http
                    .get(format!("https://www.googleapis.com/drive/v3/files/{}", f.handle))
                    .query(&[("alt", "media")])
                    .bearer_auth(&tok)
                    .send()
                    .await?;
                Ok(checked_bytes(res).await?)
            }
        }
    }

    pub async fn put(&self, name: &str, bytes: Vec<u8>) -> Result<RemoteFile> {
        match self {
            Backend::Local { root } => {
                let dir = root.join("events");
                tokio::fs::create_dir_all(&dir).await?;
                let path = dir.join(name);
                let tmp = dir.join(format!(".{name}.tmp"));
                tokio::fs::write(&tmp, bytes).await?;
                tokio::fs::rename(&tmp, &path).await?;
                Ok(RemoteFile { name: name.into(), handle: path.to_string_lossy().to_string() })
            }
            Backend::Dropbox { http, .. } => {
                let tok = self.token().await?;
                let path = format!("/events/{name}");
                let res = http
                    .post("https://content.dropboxapi.com/2/files/upload")
                    .bearer_auth(&tok)
                    .header("Dropbox-API-Arg", json!({ "path": path, "mode": "overwrite", "mute": true }).to_string())
                    .header("Content-Type", "application/octet-stream")
                    .body(bytes)
                    .send()
                    .await?;
                let v: Value = checked(res).await?;
                Ok(RemoteFile { name: name.into(), handle: v["path_lower"].as_str().unwrap_or(&path.to_lowercase()).to_string() })
            }
            Backend::Drive { http, .. } => {
                let tok = self.token().await?;
                let folder = self.drive_folder(&tok).await?;
                let boundary = format!("pmvh{}", rand::random::<u64>());
                let meta = json!({ "name": name, "parents": [folder], "mimeType": "application/x-ndjson" }).to_string();
                let mut body = format!(
                    "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: application/x-ndjson\r\n\r\n"
                )
                .into_bytes();
                body.extend(bytes);
                body.extend(format!("\r\n--{boundary}--\r\n").into_bytes());
                let res = http
                    .post("https://www.googleapis.com/upload/drive/v3/files")
                    .query(&[("uploadType", "multipart"), ("fields", "id")])
                    .bearer_auth(&tok)
                    .header("Content-Type", format!("multipart/related; boundary={boundary}"))
                    .body(body)
                    .send()
                    .await?;
                let v: Value = checked(res).await?;
                Ok(RemoteFile { name: name.into(), handle: v["id"].as_str().unwrap_or("").to_string() })
            }
        }
    }

    pub async fn delete(&self, f: &RemoteFile) -> Result<()> {
        match self {
            Backend::Local { .. } => {
                let _ = tokio::fs::remove_file(&f.handle).await;
                Ok(())
            }
            Backend::Dropbox { http, .. } => {
                let tok = self.token().await?;
                let res = http
                    .post("https://api.dropboxapi.com/2/files/delete_v2")
                    .bearer_auth(&tok)
                    .json(&json!({ "path": f.handle }))
                    .send()
                    .await?;
                if res.status().as_u16() != 409 {
                    checked(res).await?;
                }
                Ok(())
            }
            Backend::Drive { http, .. } => {
                let tok = self.token().await?;
                let res = http
                    .delete(format!("https://www.googleapis.com/drive/v3/files/{}", f.handle))
                    .bearer_auth(&tok)
                    .send()
                    .await?;
                if res.status().as_u16() != 404 {
                    checked_bytes(res).await?;
                }
                Ok(())
            }
        }
    }

    /// Human label for the settings screen (account email or folder path).
    pub async fn describe(&self) -> Result<String> {
        match self {
            Backend::Local { root } => Ok(root.display().to_string()),
            Backend::Dropbox { http, .. } => {
                let tok = self.token().await?;
                let v: Value = checked(
                    http.post("https://api.dropboxapi.com/2/users/get_current_account").bearer_auth(&tok).send().await?,
                )
                .await?;
                Ok(format!("{} · Apps/PMVHeaven", v["email"].as_str().unwrap_or("Dropbox")))
            }
            Backend::Drive { http, .. } => {
                let tok = self.token().await?;
                let v: Value = checked(
                    http.get("https://www.googleapis.com/drive/v3/about").query(&[("fields", "user(emailAddress)")]).bearer_auth(&tok).send().await?,
                )
                .await?;
                Ok(format!("{} · My Drive/{DRIVE_FOLDER}", v["user"]["emailAddress"].as_str().unwrap_or("Google Drive")))
            }
        }
    }

    async fn drive_folder(&self, tok: &str) -> Result<String> {
        let Backend::Drive { http, folder, .. } = self else { return Err(Error::msg("not drive")) };
        folder
            .get_or_try_init(|| async {
                let q = format!("name = '{DRIVE_FOLDER}' and mimeType = 'application/vnd.google-apps.folder' and trashed = false");
                let v: Value = checked(
                    http.get("https://www.googleapis.com/drive/v3/files")
                        .query(&[("q", q.as_str()), ("fields", "files(id)"), ("spaces", "drive")])
                        .bearer_auth(tok)
                        .send()
                        .await?,
                )
                .await?;
                if let Some(id) = v["files"][0]["id"].as_str() {
                    return Ok(id.to_string());
                }
                let v: Value = checked(
                    http.post("https://www.googleapis.com/drive/v3/files")
                        .query(&[("fields", "id")])
                        .bearer_auth(tok)
                        .json(&json!({ "name": DRIVE_FOLDER, "mimeType": "application/vnd.google-apps.folder" }))
                        .send()
                        .await?,
                )
                .await?;
                v["id"].as_str().map(str::to_string).ok_or_else(|| Error::msg("Drive did not return a folder id"))
            })
            .await
            .cloned()
    }
}

async fn checked(res: reqwest::Response) -> Result<Value> {
    let status = res.status();
    let text = res.text().await?;
    if !status.is_success() {
        return Err(Error::Status(status.as_u16(), text.chars().take(300).collect()));
    }
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn checked_bytes(res: reqwest::Response) -> Result<Vec<u8>> {
    let status = res.status();
    if !status.is_success() {
        let text = res.text().await.unwrap_or_default();
        return Err(Error::Status(status.as_u16(), text.chars().take(300).collect()));
    }
    Ok(res.bytes().await?.to_vec())
}

#[allow(dead_code)]
pub fn has_tokens(secrets: &Secrets, p: Provider) -> bool {
    secrets.get_as::<Tokens>(p.secret_key()).is_some()
}
