//! Localhost media proxy.
//!
//! PMVHaven's CDN expects a site Referer, and hls.js fetches over XHR which
//! needs CORS. The webview loads media from `http://127.0.0.1:<port>/<token>/m?u=`.
//! Playlists are rewritten so every segment/key also flows through here.
//! The random per-launch token keeps other local processes from using the
//! proxy, and only allow-listed HTTPS CDN hosts are fetched (no SSRF).

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::TryStreamExt;
use serde::Deserialize;
use std::sync::Arc;

const ALLOWED_SUFFIXES: &[&str] = &[
    "pmvhaven.com",
    ".io.cloud.ovh.net",
    ".cloudflarestorage.com",
    ".r2.dev",
    ".cloudfront.net",
    ".amazonaws.com",
    ".b-cdn.net",
    ".bunnycdn.com",
    ".backblazeb2.com",
    ".digitaloceanspaces.com",
    ".googleapis.com",
    ".googleusercontent.com",
    ".fastly.net",
    ".akamaized.net",
];

#[derive(Clone)]
struct Ctx {
    http: reqwest::Client,
    token: Arc<String>,
    base: Arc<String>,
}

#[derive(Deserialize)]
struct Q {
    u: String,
}

pub struct Proxy {
    pub base: String,
}

pub fn host_allowed(url: &url::Url) -> bool {
    if url.scheme() != "https" {
        return false;
    }
    let h = url.host_str().unwrap_or("").to_ascii_lowercase();
    ALLOWED_SUFFIXES.iter().any(|s| {
        let bare = s.trim_start_matches('.');
        h == bare || h.ends_with(&format!(".{bare}"))
    })
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

pub fn rewrite_playlist(text: &str, base_url: &str, proxy_prefix: &str) -> String {
    let base = url::Url::parse(base_url).ok();
    let rw = |uri: &str| -> String {
        let abs = base
            .as_ref()
            .and_then(|b| b.join(uri).ok())
            .map(|u| u.to_string())
            .unwrap_or_else(|| uri.to_string());
        format!("{proxy_prefix}?u={}", enc(&abs))
    };
    let mut out = String::with_capacity(text.len() * 2);
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            out.push_str(line);
        } else if t.starts_with('#') {
            // Rewrite URI="..." attributes (keys, maps, media renditions).
            let mut rest = line;
            while let Some(i) = rest.find("URI=\"") {
                out.push_str(&rest[..i + 5]);
                rest = &rest[i + 5..];
                match rest.find('"') {
                    Some(end) => {
                        out.push_str(&rw(&rest[..end]));
                        rest = &rest[end..];
                    }
                    None => break,
                }
            }
            out.push_str(rest);
        } else {
            out.push_str(&rw(t));
        }
        out.push('\n');
    }
    out
}

async fn media(State(ctx): State<Ctx>, Path(token): Path<String>, Query(q): Query<Q>, headers: HeaderMap) -> Response {
    if token != *ctx.token {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(url) = url::Url::parse(&q.u) else {
        return (StatusCode::BAD_REQUEST, "bad url").into_response();
    };
    if !host_allowed(&url) {
        log::warn!("proxy rejected host {:?}", url.host_str());
        return (StatusCode::FORBIDDEN, "host not allowed").into_response();
    }
    let mut req = ctx
        .http
        .get(url.as_str())
        .header("Referer", "https://pmvhaven.com/")
        .header("Origin", "https://pmvhaven.com")
        .header("Accept", "*/*");
    if let Some(r) = headers.get("range") {
        req = req.header("Range", r.as_bytes());
    }
    let up = match req.send().await {
        Ok(r) => r,
        Err(e) => return (StatusCode::BAD_GATEWAY, e.to_string()).into_response(),
    };
    let status = StatusCode::from_u16(up.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let ctype = up.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let is_playlist = url.path().ends_with(".m3u8") || ctype.contains("mpegurl");

    if is_playlist && status.is_success() {
        let text = match up.text().await {
            Ok(t) => t,
            Err(e) => return (StatusCode::BAD_GATEWAY, e.to_string()).into_response(),
        };
        let prefix = format!("{}/{}/m", ctx.base, ctx.token);
        let body = rewrite_playlist(&text, url.as_str(), &prefix);
        return Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "application/vnd.apple.mpegurl")
            .header("cache-control", "no-store")
            .header("access-control-allow-origin", "*")
            .body(Body::from(body))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    let mut b = Response::builder().status(status);
    for name in ["content-type", "content-length", "content-range", "accept-ranges", "cache-control", "etag", "last-modified"] {
        if let Some(v) = up.headers().get(name) {
            if let Ok(v) = HeaderValue::from_bytes(v.as_bytes()) {
                b = b.header(name, v);
            }
        }
    }
    if !up.headers().contains_key("accept-ranges") {
        b = b.header("accept-ranges", "bytes");
    }
    b = b.header("access-control-allow-origin", "*").header("access-control-expose-headers", "content-length, content-range");
    let stream = up.bytes_stream().map_err(std::io::Error::other);
    b.body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub async fn start(http: reqwest::Client) -> std::io::Result<Proxy> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let base = format!("http://{}", listener.local_addr()?);
    let token = {
        use rand::RngCore;
        let mut b = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut b);
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    };
    let ctx = Ctx { http, token: Arc::new(token.clone()), base: Arc::new(base.clone()) };
    let app = Router::new().route("/{token}/m", get(media)).with_state(ctx);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            log::error!("media proxy stopped: {e}");
        }
    });
    Ok(Proxy { base: format!("{base}/{token}/m") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist() {
        let ok = url::Url::parse("https://pmvhavencloud.s3.eu-west-par.io.cloud.ovh.net/x.m3u8").unwrap();
        assert!(host_allowed(&ok));
        assert!(host_allowed(&url::Url::parse("https://pmvhaven.com/a").unwrap()));
        assert!(!host_allowed(&url::Url::parse("https://evilpmvhaven.com/a").unwrap()));
        assert!(!host_allowed(&url::Url::parse("http://pmvhaven.com/a").unwrap()));
        assert!(!host_allowed(&url::Url::parse("https://127.0.0.1/a").unwrap()));
    }

    #[test]
    fn rewrites_segments_and_uris() {
        let pl = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"\n#EXTINF:4,\nseg0.ts\n";
        let out = rewrite_playlist(pl, "https://cdn.pmvhaven.com/v/720/index.m3u8", "http://p/t/m");
        assert!(out.contains("URI=\"http://p/t/m?u=https%3A%2F%2Fcdn.pmvhaven.com%2Fv%2F720%2Fkey.bin\""));
        assert!(out.contains("http://p/t/m?u=https%3A%2F%2Fcdn.pmvhaven.com%2Fv%2F720%2Fseg0.ts"));
    }
}
