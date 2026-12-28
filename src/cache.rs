use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Client;
use url::Url;

/// Strict allowlist of official YouTube / Google image CDN hosts.
const ALLOWED_IMAGE_HOSTS: &[&str] = &[
    "i.ytimg.com",
    "img.youtube.com",
    "yt3.ggpht.com",
    "yt3.googleusercontent.com",
];

/// Maximum accepted image response size (2 MB) to bound disk/memory usage.
const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;

fn cache_root() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("yt-outlier-radar").join("cache")
}

/// Sanitize an identifier so it can never traverse outside the cache directory.
fn safe_cache_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect()
}

pub fn thumb_cache_path(video_id: &str) -> PathBuf {
    cache_root()
        .join("thumbs")
        .join(format!("{}.jpg", safe_cache_key(video_id)))
}

pub fn avatar_cache_path(channel_id: &str) -> PathBuf {
    cache_root()
        .join("avatars")
        .join(format!("{}.jpg", safe_cache_key(channel_id)))
}

/// Return `Some(path)` if the cached image file already exists and is non-empty.
pub fn existing_cached_file(path: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.is_file() && meta.len() > 0 {
        Some(path.to_path_buf())
    } else {
        None
    }
}

/// Fast directory scan of cached thumbnail & avatar files (2 `read_dir` calls
/// instead of 10,000+ individual `stat` calls on startup).
pub fn list_cached_images() -> (
    std::collections::HashMap<String, PathBuf>,
    std::collections::HashMap<String, PathBuf>,
) {
    fn scan_dir(dir: PathBuf) -> std::collections::HashMap<String, PathBuf> {
        let mut map = std::collections::HashMap::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return map;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("jpg")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                && !stem.is_empty()
            {
                map.insert(stem.to_string(), path);
            }
        }
        map
    }
    let root = cache_root();
    (scan_dir(root.join("thumbs")), scan_dir(root.join("avatars")))
}

/// Validate that a thumbnail/avatar URL is HTTPS on an official YouTube CDN host.
pub fn validate_image_url(raw: &str) -> Option<Url> {
    let parsed = Url::parse(raw.trim()).ok()?;
    if parsed.scheme() != "https" {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    if ALLOWED_IMAGE_HOSTS.contains(&host.as_str()) {
        Some(parsed)
    } else {
        None
    }
}

/// Build a reliable YouTube video thumbnail URL fallback from a `video_id`.
pub fn default_video_thumbnail_url(video_id: &str) -> String {
    format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", safe_cache_key(video_id))
}

/// Ordered fallback YouTube thumbnail URLs to guarantee every video loads an image.
pub fn video_thumbnail_fallback_urls(video_id: &str) -> Vec<String> {
    let key = safe_cache_key(video_id);
    vec![
        format!("https://i.ytimg.com/vi/{key}/hqdefault.jpg"),
        format!("https://i.ytimg.com/vi/{key}/mqdefault.jpg"),
        format!("https://i.ytimg.com/vi/{key}/0.jpg"),
    ]
}

/// Download an image to `dest` if it isn't already cached on disk.
/// Uses atomic write (`.tmp` -> rename) so GPUI never reads a half-written JPEG.
pub async fn download_image_if_missing(
    client: &Client,
    raw_url: &str,
    dest: &Path,
) -> Option<PathBuf> {
    if let Some(existing) = existing_cached_file(dest) {
        return Some(existing);
    }
    let valid_url = validate_image_url(raw_url)?;
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let resp = client
        .get(valid_url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }

    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return None;
    }

    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = dest.with_extension(format!("{unique:x}.tmp"));
    std::fs::write(&tmp, &bytes).ok()?;
    let rename_res = std::fs::rename(&tmp, dest);
    if rename_res.is_err() {
        let _ = std::fs::remove_file(&tmp);
        if existing_cached_file(dest).is_some() {
            return Some(dest.to_path_buf());
        }
        return None;
    }
    Some(dest.to_path_buf())
}

/// Read `(width, height)` from a locally cached thumbnail file without any
/// network requests or external image-decoding crates. Supports JPEG SOF and PNG IHDR.
pub fn cached_thumbnail_dimensions(video_id: &str) -> Option<(u32, u32)> {
    let path = thumb_cache_path(video_id);
    let bytes = std::fs::read(path).ok()?;
    parse_image_dimensions(&bytes)
}

/// Parse `(width, height)` from raw JPEG or PNG header bytes.
pub fn parse_image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    // PNG: 8-byte signature + IHDR chunk (width at 16..20, height at 20..24)
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return (w > 0 && h > 0).then_some((w, h));
    }

    // JPEG: walk markers starting after SOI (0xFF, 0xD8) until a SOF0..SOF3/SOF5..SOF7/SOF9..SOF11/SOF13..SOF15 marker
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    while i + 3 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let marker = bytes[i];
        i += 1;
        // Standalone markers with no length field
        if marker == 0xD8 || marker == 0xD9 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if i + 2 > bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }
        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof && seg_len >= 7 && i + 7 <= bytes.len() {
            let h = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
            let w = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            return (w > 0 && h > 0).then_some((w, h));
        }
        i += seg_len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_image_dimensions_should_read_png_and_jpeg_headers() {
        // Minimal PNG header (180x320 portrait)
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&180u32.to_be_bytes());
        png.extend_from_slice(&320u32.to_be_bytes());
        assert_eq!(parse_image_dimensions(&png), Some((180, 320)));

        // Minimal JPEG SOI + SOF0 segment (320x180 landscape)
        let jpeg = [
            0xFF, 0xD8, // SOI
            0xFF, 0xC0, // SOF0
            0x00, 0x0B, // length = 11
            0x08, // precision
            0x00, 0xB4, // height = 180
            0x01, 0x40, // width = 320
            0x01, 0x01, 0x11, 0x00,
        ];
        assert_eq!(parse_image_dimensions(&jpeg), Some((320, 180)));
    }
}
