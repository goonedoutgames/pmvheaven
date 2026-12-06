//! PMVHaven HTTP client (Better Auth cookie session).

use crate::error::{Error, Result};
use crate::model::{self, Account, Page, Video, VideoDetail};
use crate::secrets::Secrets;
use parking_lot::RwLock;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, COOKIE, ORIGIN, REFERER, SET_COOKIE};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

pub const SITE: &str = "https://pmvhaven.com";
pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const AUTH_PREFIXES: &[&str] = &["better-auth.", "__Secure-better-auth."];
const SECRET_KEY: &str = "pmvhaven";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Session {
    cookies: BTreeMap<String, String>,
    email: Option<String>,
    /// Only kept when the user opts into automatic re-login.
    password: Option<String>,
    account: Option<Account>,
}

pub struct Pmv {
    http: reqwest::Client,
    secrets: Arc<Secrets>,
    session: RwLock<Session>,
    relogin: tokio::sync::Mutex<()>,
}

impl Pmv {
    pub fn new(http: reqwest::Client, secrets: Arc<Secrets>) -> Self {
        let session = secrets.get_as::<Session>(SECRET_KEY).unwrap_or_default();
        Self { http, secrets, session: RwLock::new(session), relogin: tokio::sync::Mutex::new(()) }
    }

    pub fn build_http() -> reqwest::Client {
        reqwest::Client::builder()
            .user_agent(UA)
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(12))
            .pool_idle_timeout(Duration::from_secs(90))
            .gzip(true)
            .build()
            .expect("http client")
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn signed_in(&self) -> bool {
        !self.session.read().cookies.is_empty()
    }

    pub fn account(&self) -> Option<Account> {
        let s = self.session.read();
        if s.cookies.is_empty() { None } else { s.account.clone() }
    }

    fn save(&self) {
        let s = self.session.read().clone();
        if s.cookies.is_empty() && s.email.is_none() {
            self.secrets.remove(SECRET_KEY);
        } else {
            self.secrets.set(SECRET_KEY, serde_json::to_value(s).unwrap_or(Value::Null));
        }
    }

    fn headers(&self, auth: bool) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(ACCEPT, HeaderValue::from_static("application/json"));
        h.insert(REFERER, HeaderValue::from_static("https://pmvhaven.com/"));
        h.insert(ORIGIN, HeaderValue::from_static(SITE));
        if auth {
            let s = self.session.read();
            if !s.cookies.is_empty() {
                let c = s.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
                if let Ok(v) = HeaderValue::from_str(&c) {
                    h.insert(COOKIE, v);
                }
            }
        }
        h
    }

    fn absorb_cookies(&self, headers: &HeaderMap) {
        let mut changed = false;
        {
            let mut s = self.session.write();
            for val in headers.get_all(SET_COOKIE) {
                let Ok(line) = val.to_str() else { continue };
                let first = line.split(';').next().unwrap_or("");
                let Some((name, value)) = first.split_once('=') else { continue };
                let name = name.trim();
                if !AUTH_PREFIXES.iter().any(|p| name.starts_with(p)) {
                    continue;
                }
                let expired = line.to_ascii_lowercase().contains("max-age=0") || value.trim().is_empty();
                if expired {
                    changed |= s.cookies.remove(name).is_some();
                } else if s.cookies.get(name).map(String::as_str) != Some(value.trim()) {
                    s.cookies.insert(name.to_string(), value.trim().to_string());
                    changed = true;
                }
            }
        }
        if changed {
            self.save();
        }
    }

    async fn send(&self, method: Method, path: &str, query: &[(String, String)], body: Option<&Value>, auth: bool) -> Result<reqwest::Response> {
        self.send_with(method, path, query, body, auth, None).await
    }

    async fn send_with(
        &self,
        method: Method,
        path: &str,
        query: &[(String, String)],
        body: Option<&Value>,
        auth: bool,
        timeout: Option<Duration>,
    ) -> Result<reqwest::Response> {
        let url = format!("{SITE}/api{path}");
        let mut req = self.http.request(method, url).headers(self.headers(auth)).query(query);
        if let Some(t) = timeout {
            req = req.timeout(t);
        }
        if let Some(b) = body {
            req = req.json(b);
        }
        let res = req.send().await?;
        if auth {
            self.absorb_cookies(res.headers());
        }
        Ok(res)
    }

    /// JSON request. Auth requests that come back 401/403 trigger one silent
    /// re-login (when the user allowed storing the password) and a retry.
    pub async fn call(&self, method: Method, path: &str, query: &[(String, String)], body: Option<Value>, auth: bool) -> Result<Value> {
        self.call_with(method, path, query, body, auth, None).await
    }

    /// `call` with a per-request total timeout, for the few site endpoints that
    /// are slow server-side (e.g. playlists sorted by views take ~25s).
    pub async fn call_with(
        &self,
        method: Method,
        path: &str,
        query: &[(String, String)],
        body: Option<Value>,
        auth: bool,
        timeout: Option<Duration>,
    ) -> Result<Value> {
        let auth = auth && self.signed_in();
        let mut res = self.send_with(method.clone(), path, query, body.as_ref(), auth, timeout).await?;
        if auth && matches!(res.status().as_u16(), 401 | 403) && self.try_relogin().await {
            res = self.send_with(method, path, query, body.as_ref(), true, timeout).await?;
        }
        let status = res.status();
        let text = res.text().await?;
        let data: Value = serde_json::from_str(&text).unwrap_or(Value::String(text));
        if !status.is_success() {
            let msg = data
                .get("message")
                .or_else(|| data.get("statusMessage"))
                .and_then(|m| m.as_str())
                .unwrap_or("request failed")
                .to_string();
            if status.as_u16() == 401 && auth {
                return Err(Error::NotSignedIn);
            }
            return Err(Error::Status(status.as_u16(), msg));
        }
        Ok(data)
    }

    pub async fn get(&self, path: &str, query: &[(String, String)], auth: bool) -> Result<Value> {
        self.call(Method::GET, path, query, None, auth).await
    }

    /* ------------------------------- auth ------------------------------- */

    pub async fn sign_in(&self, email: &str, password: &str, remember_password: bool) -> Result<Account> {
        let body = json!({ "email": email, "password": password, "rememberMe": true });
        let res = self.send(Method::POST, "/auth/sign-in/email", &[], Some(&body), false).await?;
        let status = res.status();
        // Capture cookies even though this was an unauthenticated request.
        {
            let mut s = self.session.write();
            s.cookies.clear();
        }
        self.absorb_cookies(res.headers());
        let data: Value = res.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            let msg = data.get("message").and_then(|m| m.as_str()).unwrap_or("Invalid email or password");
            return Err(Error::msg(msg));
        }
        {
            let mut s = self.session.write();
            if s.cookies.is_empty() {
                if let Some(t) = data.get("token").and_then(|t| t.as_str()) {
                    s.cookies.insert("__Secure-better-auth.session_token".into(), t.to_string());
                }
            }
            s.email = Some(email.to_string());
            s.password = remember_password.then(|| password.to_string());
            if let Some(u) = data.get("user").filter(|u| u.is_object()) {
                s.account = Some(model::normalize_account(u));
            }
        }
        self.save();
        if !self.signed_in() {
            return Err(Error::msg("Sign-in succeeded but no session cookie was returned"));
        }
        Ok(self.refresh_account().await.ok().flatten().or_else(|| self.account()).unwrap_or_default())
    }

    pub async fn sign_out(&self) {
        if self.signed_in() {
            let _ = self.send(Method::POST, "/auth/sign-out", &[], Some(&json!({})), true).await;
        }
        *self.session.write() = Session::default();
        self.save();
    }

    async fn try_relogin(&self) -> bool {
        let _guard = self.relogin.lock().await;
        let (email, password) = {
            let s = self.session.read();
            match (&s.email, &s.password) {
                (Some(e), Some(p)) => (e.clone(), p.clone()),
                _ => return false,
            }
        };
        let body = json!({ "email": email, "password": password, "rememberMe": true });
        let Ok(res) = self.send(Method::POST, "/auth/sign-in/email", &[], Some(&body), false).await else { return false };
        if !res.status().is_success() {
            return false;
        }
        self.absorb_cookies(res.headers());
        log::info!("re-authenticated PMVHaven session");
        true
    }

    /// Full `/auth/session` payload (includes watch history + progress).
    pub async fn session_payload(&self) -> Result<Value> {
        if !self.signed_in() {
            return Err(Error::NotSignedIn);
        }
        self.get("/auth/session", &[], true).await
    }

    pub async fn refresh_account(&self) -> Result<Option<Account>> {
        let data = self.session_payload().await?;
        let Some(u) = data.get("user").filter(|u| u.is_object()) else {
            // Server no longer recognizes the session.
            self.session.write().cookies.clear();
            self.save();
            return Ok(None);
        };
        let acct = model::normalize_account(u);
        self.session.write().account = Some(acct.clone());
        self.save();
        Ok(Some(acct))
    }

    /* ------------------------------ videos ------------------------------ */

    /// `/videos` with the site's filter query. Personal filters need the session.
    pub async fn videos(&self, query: Vec<(String, String)>) -> Result<Page<Video>> {
        let personal = query.iter().any(|(k, v)| {
            v == "true" && matches!(k.as_str(), "watchedOnly" | "excludeWatched" | "favoritesOnly" | "subscribedOnly" | "personalizedOnly")
        });
        let page = page_of(&query);
        let data = self.get("/videos", &query, personal || self.signed_in()).await?;
        Ok(model::page_from(&data, page))
    }

    pub async fn search(&self, query: Vec<(String, String)>) -> Result<Page<Video>> {
        let page = page_of(&query);
        let data = self.get("/videos/search", &query, self.signed_in()).await?;
        Ok(model::page_from(&data, page))
    }

    pub async fn video(&self, id: &str) -> Result<VideoDetail> {
        let data = self.get(&format!("/videos/{id}"), &[], self.signed_in()).await?;
        let raw = data.get("data").filter(|d| d.is_object()).unwrap_or(&data);
        let raw = raw.get("video").filter(|d| d.is_object()).unwrap_or(raw);
        let d = model::normalize_detail(raw);
        if d.video.id.is_empty() {
            return Err(Error::msg("Video not found"));
        }
        Ok(d)
    }

    pub async fn list(&self, path: &str, query: Vec<(String, String)>, auth: bool) -> Result<Page<Video>> {
        let page = page_of(&query);
        let data = self.get(path, &query, auth).await?;
        Ok(model::page_from(&data, page))
    }

    pub async fn bulk(&self, ids: &[String]) -> Result<Vec<Video>> {
        let mut out = Vec::with_capacity(ids.len());
        for chunk in ids.chunks(100) {
            let q = vec![("ids".to_string(), chunk.join(","))];
            match self.get("/videos/bulk", &q, false).await {
                Ok(d) => out.extend(model::pick_list(&d).iter().map(model::normalize_video).filter(|v| !v.id.is_empty())),
                Err(e) => log::warn!("bulk lookup failed: {e}"),
            }
        }
        Ok(out)
    }

    /// Bump the view counter and add to the account's watch history.
    pub async fn record_view(&self, id: &str) {
        let auth = self.signed_in();
        let _ = self
            .call(Method::POST, &format!("/videos/{id}/view"), &[], Some(json!({ "source": "pmvheaven-desktop" })), auth)
            .await;
        if auth {
            let _ = self.call(Method::PUT, &format!("/videos/{id}/watched"), &[], Some(json!({})), true).await;
        }
    }

    pub async fn push_progress(&self, id: &str, position: f64, duration: f64) -> Result<()> {
        if !self.signed_in() || duration <= 0.0 {
            return Ok(());
        }
        let pct = ((position / duration) * 100.0).round().clamp(0.0, 100.0) as u32;
        self.call(
            Method::PUT,
            "/users/watch-progress",
            &[],
            Some(json!({ "videoId": id, "progress": pct, "duration": duration.round() as u32 })),
            true,
        )
        .await?;
        Ok(())
    }

    pub async fn set_flag(&self, id: &str, what: &str, on: bool) -> Result<Value> {
        if !self.signed_in() {
            return Err(Error::NotSignedIn);
        }
        let path = match what {
            "fav" => format!("/videos/{id}/favorite"),
            "wl" => format!("/videos/{id}/watch-later"),
            _ => return Err(Error::msg("unknown flag")),
        };
        self.call(if on { Method::POST } else { Method::DELETE }, &path, &[], None, true).await
    }

    /// like | unlike | dislike | undislike
    pub async fn rate(&self, id: &str, action: &str) -> Result<Value> {
        if !self.signed_in() {
            return Err(Error::NotSignedIn);
        }
        let (path, act) = match action {
            "like" | "unlike" => (format!("/videos/{id}/like"), action),
            "dislike" => (format!("/videos/{id}/dislike"), "dislike"),
            "undislike" => (format!("/videos/{id}/dislike"), "undislike"),
            _ => return Err(Error::msg("unknown rating action")),
        };
        self.call(Method::PUT, &path, &[], Some(json!({ "action": act })), true).await
    }
}

fn page_of(q: &[(String, String)]) -> u32 {
    q.iter().find(|(k, _)| k == "page").and_then(|(_, v)| v.parse().ok()).unwrap_or(1)
}

/// Endpoints the frontend may reach through the generic passthrough. Writes
/// are limited to the user's own social/library actions.
pub fn passthrough_allowed(method: &Method, path: &str) -> bool {
    let p = path.split('?').next().unwrap_or("");
    if p.contains("..") || !p.starts_with('/') {
        return false;
    }
    const READ: &[&str] = &[
        "/videos", "/tags/", "/music/", "/creators/", "/models/", "/users/", "/user/", "/playlists",
        "/notifications", "/saved-searches", "/xp/", "/achievements",
    ];
    const WRITE: &[&str] = &[
        "/playlists", "/users/", "/notifications", "/saved-searches", "/videos/",
    ];
    if *method == Method::GET {
        return READ.iter().any(|r| p.starts_with(r)) && !p.starts_with("/user/avatar");
    }
    let ok_prefix = WRITE.iter().any(|w| p.starts_with(w));
    // Guard against destructive account-level endpoints.
    let denied = ["/delete-account", "/users/block", "/report", "/upload", "/edit-lock", "/visibility", "/release-time"];
    ok_prefix
        && !denied.iter().any(|d| p.contains(d))
        && !(p.starts_with("/videos/") && *method == Method::DELETE && p.matches('/').count() == 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_rules() {
        assert!(passthrough_allowed(&Method::GET, "/videos/abc/comments"));
        assert!(passthrough_allowed(&Method::PUT, "/playlists/1/add-video"));
        assert!(passthrough_allowed(&Method::POST, "/users/1/subscribe"));
        assert!(!passthrough_allowed(&Method::DELETE, "/videos/abc"));
        assert!(!passthrough_allowed(&Method::POST, "/auth/delete-account"));
        assert!(!passthrough_allowed(&Method::GET, "/admin/dashboard-stats"));
        assert!(!passthrough_allowed(&Method::GET, "/videos/../admin"));
    }
}
