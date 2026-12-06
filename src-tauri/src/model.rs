//! Normalized PMVHaven models shared with the frontend (camelCase JSON).
//!
//! The site API is loosely typed (fields come and go between endpoints), so
//! everything is parsed from `serde_json::Value` with tolerant helpers.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub uploader: String,
    pub uploader_id: Option<String>,
    pub uploader_avatar_url: Option<String>,
    pub thumbnail_url: String,
    /// Smaller thumbnail for dense grids, when the API ships sized variants.
    pub thumbnail_sm: Option<String>,
    pub preview_url: Option<String>,
    pub views: u64,
    pub duration_seconds: u32,
    pub aspect_ratio: f64,
    pub width: u32,
    pub height: u32,
    pub likes: u64,
    pub dislikes: u64,
    pub rating: f64,
    pub tags: Vec<String>,
    pub stars: Vec<String>,
    pub music: Vec<MusicTrack>,
    pub upload_date: String,
    pub is_remix: bool,
    pub has_voice_over: bool,
    pub has_extreme_content: bool,
    pub hls_master_playlist_url: Option<String>,
    pub video_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct MusicTrack {
    pub artist: String,
    pub song: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct HlsVariant {
    pub resolution: String,
    pub width: u32,
    pub height: u32,
    pub bandwidth: u32,
    pub playlist_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TimelineThumb {
    pub url: String,
    pub time: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VideoDetail {
    #[serde(flatten)]
    pub video: Video,
    pub description: String,
    pub hls_enabled: bool,
    pub hls_variants: Vec<HlsVariant>,
    pub favorites: u64,
    pub creators: Vec<String>,
    pub timeline_thumbnails: Vec<TimelineThumb>,
    /// Fraction 0–1 from the signed-in account.
    pub watch_progress: f64,
    pub is_liked: bool,
    pub is_disliked: bool,
    pub is_favorited: bool,
    pub is_watch_later: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: u32,
    pub total: u64,
    pub total_pages: u32,
    pub has_next: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub username: String,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
}

/* ------------------------------ helpers ------------------------------ */

pub fn num(v: &Value, key: &str) -> f64 {
    v.get(key)
        .and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok())))
        .unwrap_or(0.0)
}

pub fn s(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(x) = v.get(*k).and_then(|x| x.as_str()) {
            if !x.is_empty() {
                return x.to_string();
            }
        }
    }
    String::new()
}

pub fn opt(v: &Value, keys: &[&str]) -> Option<String> {
    let x = s(v, keys);
    (!x.is_empty()).then_some(x)
}

fn b(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

fn strs(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|i| i.as_str().map(str::to_string).or_else(|| i.get("name").and_then(|n| n.as_str()).map(str::to_string)))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Parse display durations like `3:45`, `1:02:03`, `45s`, `12m`.
pub fn parse_duration(raw: &str) -> u32 {
    let t = raw.trim().to_ascii_lowercase();
    if t.is_empty() {
        return 0;
    }
    if let Ok(n) = t.parse::<f64>() {
        return n as u32;
    }
    if let Some(r) = t.strip_suffix('s').filter(|r| !r.contains(':')) {
        return r.trim().parse().unwrap_or(0);
    }
    if let Some(r) = t.strip_suffix('m').filter(|r| !r.contains(':')) {
        return r.trim().parse::<u32>().unwrap_or(0) * 60;
    }
    t.split(':')
        .map(|p| p.trim().parse::<u32>().unwrap_or(0))
        .fold(0u32, |acc, p| acc.saturating_mul(60).saturating_add(p))
}

/// Make relative PMVHaven asset paths absolute.
pub fn abs_url(raw: Option<String>) -> Option<String> {
    let s = raw?.trim().to_string();
    if s.is_empty() {
        None
    } else if s.starts_with("http://") || s.starts_with("https://") || s.starts_with("data:") {
        Some(s)
    } else if let Some(rest) = s.strip_prefix("//") {
        Some(format!("https://{rest}"))
    } else {
        Some(format!("https://pmvhaven.com/{}", s.trim_start_matches('/')))
    }
}

pub fn pick_list(r: &Value) -> Vec<Value> {
    for k in ["videoDetails", "data", "videos", "results", "items"] {
        if let Some(a) = r.get(k).and_then(|v| v.as_array()) {
            return a.clone();
        }
    }
    if let Some(a) = r.as_array() {
        return a.clone();
    }
    // `{ data: { videos: [...] } }`
    if let Some(d) = r.get("data") {
        if d.is_object() {
            return pick_list(d);
        }
    }
    vec![]
}

pub fn normalize_video(v: &Value) -> Video {
    let mut tags = strs(v, "tags");
    if tags.is_empty() {
        tags = strs(v, "top5Tags");
    }
    let mut duration_seconds = num(v, "durationSeconds") as u32;
    if duration_seconds == 0 {
        duration_seconds = parse_duration(&s(v, &["duration"]));
    }
    let width = num(v, "width") as u32;
    let height = num(v, "height") as u32;
    let mut aspect_ratio = num(v, "aspectRatio");
    if width > 0 && height > 0 {
        aspect_ratio = width as f64 / height as f64;
    }
    if aspect_ratio <= 0.0 {
        aspect_ratio = 16.0 / 9.0;
    }
    let sized = |size: &str| {
        v.get("thumbnailSizes")
            .and_then(|t| t.get(size))
            .and_then(|t| t.get("url"))
            .and_then(|u| u.as_str())
            .map(str::to_string)
    };
    let music = v
        .get("music")
        .and_then(|m| m.as_array())
        .map(|a| {
            a.iter()
                .map(|m| MusicTrack { artist: s(m, &["artist"]), song: s(m, &["song"]) })
                .filter(|m| !m.artist.is_empty() || !m.song.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let mut rating = num(v, "bayesianRating");
    if rating == 0.0 {
        rating = num(v, "rating");
    }
    Video {
        id: s(v, &["_id", "id"]),
        title: {
            let t = s(v, &["title"]);
            if t.is_empty() { "Untitled".into() } else { t.trim().to_string() }
        },
        uploader: s(v, &["uploaderUsername", "uploader"]),
        uploader_id: opt(v, &["uploaderId"]),
        uploader_avatar_url: abs_url(opt(v, &["uploaderAvatarUrl"])),
        thumbnail_url: s(v, &["thumbnailUrl"]),
        thumbnail_sm: sized("md").or_else(|| sized("sm")),
        preview_url: opt(v, &["previewUrl"]),
        views: num(v, "views") as u64,
        duration_seconds,
        aspect_ratio,
        width,
        height,
        likes: num(v, "likes") as u64,
        dislikes: num(v, "dislikes") as u64,
        rating,
        tags,
        stars: strs(v, "starsTags"),
        music,
        upload_date: s(v, &["releaseDate", "uploadDate"]),
        is_remix: b(v, "isRemix"),
        has_voice_over: b(v, "hasVoiceOver"),
        has_extreme_content: b(v, "hasExtremeContent"),
        hls_master_playlist_url: opt(v, &["hlsMasterPlaylistUrl"]),
        video_url: opt(v, &["videoUrl"]),
    }
}

pub fn normalize_detail(v: &Value) -> VideoDetail {
    let hls_variants = v
        .get("hlsVariants")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|h| HlsVariant {
                    resolution: s(h, &["resolution"]),
                    width: num(h, "width") as u32,
                    height: num(h, "height") as u32,
                    bandwidth: num(h, "bandwidth") as u32,
                    playlist_url: s(h, &["playlistUrl"]),
                })
                .collect()
        })
        .unwrap_or_default();
    let timeline_thumbnails = v
        .get("timelineThumbnails")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|t| TimelineThumb { url: s(t, &["url"]), time: num(t, "captureTime") })
                .filter(|t| !t.url.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let mut wp = num(v, "watchProgress");
    if wp > 1.0 {
        wp /= 100.0; // some payloads send percent
    }
    VideoDetail {
        video: normalize_video(v),
        description: s(v, &["description"]),
        hls_enabled: b(v, "hlsEnabled"),
        hls_variants,
        favorites: num(v, "favorites") as u64,
        creators: strs(v, "creator"),
        timeline_thumbnails,
        watch_progress: wp.clamp(0.0, 1.0),
        is_liked: b(v, "isLiked") || b(v, "userHasLiked"),
        is_disliked: b(v, "isDisliked") || b(v, "userHasDisliked"),
        is_favorited: b(v, "isFavorited"),
        is_watch_later: b(v, "isWatchLater"),
    }
}

pub fn page_from(data: &Value, page_hint: u32) -> Page<Video> {
    let items: Vec<Video> = pick_list(data)
        .iter()
        .map(normalize_video)
        .filter(|v| !v.id.is_empty())
        .collect();
    let p = data.get("pagination").or_else(|| data.get("meta"));
    let g = |k: &str| p.and_then(|x| x.get(k)).and_then(|x| x.as_u64());
    let page = g("page").unwrap_or(page_hint as u64) as u32;
    let total_pages = g("totalPages").unwrap_or(0) as u32;
    let has_next = p
        .and_then(|x| x.get("hasNext").or_else(|| x.get("hasMore")))
        .and_then(|x| x.as_bool())
        .unwrap_or(if total_pages > 0 { page < total_pages } else { !items.is_empty() });
    Page {
        total: g("total").or_else(|| g("totalVideos")).unwrap_or(items.len() as u64),
        page,
        total_pages,
        has_next,
        items,
    }
}

pub fn normalize_account(u: &Value) -> Account {
    Account {
        id: s(u, &["id", "_id"]),
        username: s(u, &["username", "name", "displayName", "email"]),
        email: opt(u, &["email"]),
        avatar_url: abs_url(opt(u, &["avatarUrl", "image", "avatar", "profileImage"])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("3:45"), 225);
        assert_eq!(parse_duration("1:02:03"), 3723);
        assert_eq!(parse_duration("45s"), 45);
        assert_eq!(parse_duration("12m"), 720);
        assert_eq!(parse_duration("235"), 235);
        assert_eq!(parse_duration(""), 0);
    }

    #[test]
    fn normalizes_live_shape() {
        let v: Value = serde_json::json!({
            "_id": "abc", "title": " T ", "uploaderUsername": "u", "duration": "3:55",
            "width": 1080, "height": 1920, "top5Tags": ["a"],
            "thumbnailSizes": {"md": {"url": "https://x/md.webp"}},
            "music": [{"artist": "A", "song": "S"}]
        });
        let n = normalize_video(&v);
        assert_eq!(n.title, "T");
        assert_eq!(n.duration_seconds, 235);
        assert!((n.aspect_ratio - 0.5625).abs() < 1e-6);
        assert_eq!(n.tags, vec!["a"]);
        assert_eq!(n.thumbnail_sm.as_deref(), Some("https://x/md.webp"));
        assert_eq!(n.music.len(), 1);
    }

    #[test]
    fn playlist_video_details() {
        let d = serde_json::json!({"data": {"videos": ["a", "b"], "videoDetails": [{"_id": "a"}]}, "pagination": {"page": 1, "hasMore": true}});
        let p = page_from(&d, 1);
        assert_eq!(p.items.len(), 1);
        assert!(p.has_next);
    }

    #[test]
    fn pages_meta_and_pagination() {
        let d = serde_json::json!({"data": [{"_id": "1"}], "meta": {"page": 1, "totalPages": 3, "hasMore": true, "total": 70}});
        let p = page_from(&d, 1);
        assert!(p.has_next);
        assert_eq!(p.total, 70);
        let d = serde_json::json!({"videos": [{"_id": "1"}], "pagination": {"page": 3, "totalPages": 3}});
        assert!(!page_from(&d, 3).has_next);
    }
}
