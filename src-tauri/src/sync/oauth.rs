//! OAuth 2.0 authorization-code + PKCE with a loopback redirect
//! (RFC 8252). Tokens are kept in the encrypted device-local secrets store.

use crate::error::{Error, Result};
use crate::secrets::Secrets;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64U, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Fixed loopback port: Dropbox requires the exact redirect URI to be
/// registered, so it cannot be random. Google accepts any loopback port.
pub const REDIRECT_PORT: u16 = 47811;
pub fn redirect_uri() -> String {
    format!("http://127.0.0.1:{REDIRECT_PORT}/callback")
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Provider {
    Dropbox,
    Google,
}

impl Provider {
    pub fn secret_key(self) -> &'static str {
        match self {
            Provider::Dropbox => "oauth.dropbox",
            Provider::Google => "oauth.google",
        }
    }
    fn token_url(self) -> &'static str {
        match self {
            Provider::Dropbox => "https://api.dropboxapi.com/oauth2/token",
            Provider::Google => "https://oauth2.googleapis.com/token",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Unix seconds.
    pub expires_at: i64,
}

fn random_b64(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand::thread_rng().fill_bytes(&mut b);
    B64U.encode(b)
}

pub fn authorize_url(p: Provider, client_id: &str, challenge: &str, state: &str) -> String {
    let redirect = redirect_uri();
    let mut u = match p {
        Provider::Dropbox => url::Url::parse("https://www.dropbox.com/oauth2/authorize").unwrap(),
        Provider::Google => url::Url::parse("https://accounts.google.com/o/oauth2/v2/auth").unwrap(),
    };
    {
        let mut q = u.query_pairs_mut();
        q.append_pair("client_id", client_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &redirect)
            .append_pair("code_challenge", challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", state);
        match p {
            Provider::Dropbox => {
                q.append_pair("token_access_type", "offline");
            }
            Provider::Google => {
                q.append_pair("scope", "https://www.googleapis.com/auth/drive.file")
                    .append_pair("access_type", "offline")
                    .append_pair("prompt", "consent");
            }
        }
    }
    u.to_string()
}

const DONE_PAGE: &str = "<!doctype html><meta charset=utf-8><title>PMVHeaven</title>\
<body style=\"font-family:system-ui;background:#0b0b10;color:#eee;display:grid;place-items:center;height:100vh;margin:0\">\
<div style=text-align:center><h2>PMVHeaven is linked</h2><p>You can close this tab and return to the app.</p></div>";

/// Wait for the provider to redirect back with `?code=…&state=…`.
async fn wait_for_code(listener: tokio::net::TcpListener, state: &str) -> Result<String> {
    loop {
        let (mut sock, _) = listener.accept().await?;
        let mut buf = vec![0u8; 8192];
        let n = sock.read(&mut buf).await.unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/");
        if !path.starts_with("/callback") {
            let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").await;
            continue;
        }
        let url = url::Url::parse(&format!("http://localhost{path}")).map_err(|e| Error::msg(e.to_string()))?;
        let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        let (status, body) = if q.get("error").is_some() {
            ("400 Bad Request", "<p>Linking was cancelled. You can close this tab.</p>".to_string())
        } else {
            ("200 OK", DONE_PAGE.to_string())
        };
        let resp = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = sock.write_all(resp.as_bytes()).await;
        if let Some(e) = q.get("error") {
            return Err(Error::msg(format!("Authorization denied: {e}")));
        }
        if q.get("state").map(String::as_str) != Some(state) {
            return Err(Error::msg("OAuth state mismatch"));
        }
        return q.get("code").cloned().ok_or_else(|| Error::msg("No authorization code returned"));
    }
}

/// Full interactive flow. `open` launches the system browser.
pub async fn link(
    http: &reqwest::Client,
    secrets: &Secrets,
    p: Provider,
    client_id: &str,
    client_secret: &str,
    open: impl FnOnce(String) -> Result<()>,
) -> Result<()> {
    if client_id.trim().is_empty() {
        return Err(Error::msg("No OAuth client id configured for this provider (see Settings → Sync → Advanced)"));
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", REDIRECT_PORT))
        .await
        .map_err(|e| Error::msg(format!("Could not listen on 127.0.0.1:{REDIRECT_PORT}: {e}")))?;
    let verifier = random_b64(48);
    let challenge = B64U.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_b64(16);
    open(authorize_url(p, client_id, &challenge, &state))?;
    let code = tokio::time::timeout(Duration::from_secs(300), wait_for_code(listener, &state))
        .await
        .map_err(|_| Error::msg("Timed out waiting for the browser sign-in"))??;

    let redirect = redirect_uri();
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("code_verifier", verifier.as_str()),
        ("client_id", client_id),
        ("redirect_uri", redirect.as_str()),
    ];
    if !client_secret.is_empty() {
        form.push(("client_secret", client_secret));
    }
    let tokens = exchange(http, p, &form, None).await?;
    secrets.set(p.secret_key(), serde_json::to_value(tokens)?);
    Ok(())
}

async fn exchange(http: &reqwest::Client, p: Provider, form: &[(&str, &str)], keep_refresh: Option<String>) -> Result<Tokens> {
    let res = http.post(p.token_url()).form(form).send().await?;
    let status = res.status();
    let v: Value = res.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("token request failed");
        return Err(Error::msg(format!("OAuth: {msg}")));
    }
    let access = v["access_token"].as_str().ok_or_else(|| Error::msg("OAuth: no access token"))?;
    let expires_in = v["expires_in"].as_i64().unwrap_or(3600);
    Ok(Tokens {
        access_token: access.to_string(),
        refresh_token: v["refresh_token"].as_str().map(str::to_string).or(keep_refresh),
        expires_at: chrono::Utc::now().timestamp() + expires_in - 60,
    })
}

/// A valid access token, refreshing it when it's about to expire.
pub async fn access_token(http: &reqwest::Client, secrets: &Secrets, p: Provider, client_id: &str, client_secret: &str) -> Result<String> {
    let t: Tokens = secrets
        .get_as(p.secret_key())
        .ok_or_else(|| Error::msg("Cloud account is not linked"))?;
    if t.expires_at > chrono::Utc::now().timestamp() {
        return Ok(t.access_token);
    }
    let refresh = t.refresh_token.clone().ok_or_else(|| Error::msg("Cloud link expired; link the account again"))?;
    let mut form = vec![("grant_type", "refresh_token"), ("refresh_token", refresh.as_str()), ("client_id", client_id)];
    if !client_secret.is_empty() {
        form.push(("client_secret", client_secret));
    }
    let fresh = exchange(http, p, &form, Some(refresh.clone())).await?;
    secrets.set(p.secret_key(), serde_json::to_value(&fresh)?);
    Ok(fresh.access_token)
}

pub async fn revoke(http: &reqwest::Client, secrets: &Secrets, p: Provider) {
    if let Some(t) = secrets.get_as::<Tokens>(p.secret_key()) {
        let _ = match p {
            Provider::Dropbox => http.post("https://api.dropboxapi.com/2/auth/token/revoke").bearer_auth(&t.access_token).send().await,
            Provider::Google => {
                let tok = t.refresh_token.unwrap_or(t.access_token);
                http.post("https://oauth2.googleapis.com/revoke").form(&[("token", tok)]).send().await
            }
        };
    }
    secrets.remove(p.secret_key());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_authorize_urls() {
        let u = authorize_url(Provider::Google, "cid", "chal", "st");
        assert!(u.contains("drive.file"));
        assert!(u.contains("code_challenge_method=S256"));
        assert!(u.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A47811%2Fcallback"));
        let d = authorize_url(Provider::Dropbox, "cid", "chal", "st");
        assert!(d.contains("token_access_type=offline"));
    }
}
