use thiserror::Error;
use url::Url;

/// Strict allowlist of official YouTube HTTPS hosts.
pub const ALLOWED_YOUTUBE_HOSTS: &[&str] = &["youtube.com", "www.youtube.com", "youtu.be"];

/// Errors returned by URL validation and browser launching.
#[derive(Debug, Error)]
pub enum UrlSecurityError {
    #[error("invalid URL: {0}")]
    InvalidUrl(#[from] url::ParseError),

    #[error("only https:// URLs are allowed (got {0})")]
    InsecureScheme(String),

    #[error("URL host is not in the official YouTube allowlist: {0}")]
    DisallowedHost(String),

    #[error("URL must not contain embedded userinfo credentials")]
    UserInfoForbidden,

    #[error("failed to launch browser: {0}")]
    LaunchFailed(String),
}

/// Validate a URL strictly against the official YouTube HTTPS allowlist.
pub fn validate_official_youtube_url(raw: &str) -> Result<Url, UrlSecurityError> {
    let parsed = Url::parse(raw.trim())?;

    if parsed.scheme() != "https" {
        return Err(UrlSecurityError::InsecureScheme(parsed.scheme().to_string()));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(UrlSecurityError::UserInfoForbidden);
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| UrlSecurityError::DisallowedHost("<missing>".to_string()))?
        .to_ascii_lowercase();

    if !ALLOWED_YOUTUBE_HOSTS.contains(&host.as_str()) {
        return Err(UrlSecurityError::DisallowedHost(host));
    }

    Ok(parsed)
}

/// Build an official YouTube watch URL, optionally with a timestamp in seconds.
pub fn build_watch_url(video_id: &str, timestamp_sec: Option<u32>) -> Result<String, UrlSecurityError> {
    let mut url = Url::parse("https://www.youtube.com/watch")?;
    url.query_pairs_mut().append_pair("v", video_id.trim());
    if let Some(ts) = timestamp_sec {
        url.query_pairs_mut().append_pair("t", &format!("{ts}s"));
    }
    let validated = validate_official_youtube_url(url.as_str())?;
    Ok(validated.to_string())
}

/// Build an official YouTube channel URL.
pub fn build_channel_url(channel_id: &str) -> Result<String, UrlSecurityError> {
    let raw = format!("https://www.youtube.com/channel/{}", channel_id.trim());
    let validated = validate_official_youtube_url(&raw)?;
    Ok(validated.to_string())
}

/// Extract a canonical YouTube video ID from any official YouTube link
/// (`watch?v=...`, `youtu.be/...`, `/shorts/...`, `/live/...`, `/embed/...`).
pub fn extract_youtube_video_id(raw: &str) -> Option<String> {
    let parsed = validate_official_youtube_url(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host == "youtu.be" {
        let id = parsed.path().trim_matches('/').split('/').next()?;
        return (!id.is_empty() && id.len() >= 8).then(|| id.to_string());
    }
    if let Some((_, v)) = parsed.query_pairs().find(|(k, _)| k == "v") {
        let id = v.trim();
        return (!id.is_empty() && id.len() >= 8).then(|| id.to_string());
    }
    for prefix in ["/shorts/", "/live/", "/embed/"] {
        if let Some(rest) = parsed.path().strip_prefix(prefix) {
            let id = rest.split('/').next()?;
            return (!id.is_empty() && id.len() >= 8).then(|| id.to_string());
        }
    }
    None
}

/// Extract a canonical YouTube channel identifier or handle from an official
/// YouTube channel URL (`/channel/UC...`, `/@handle`, `/c/name`, `/user/name`).
/// Returns `None` for video links and non-YouTube URLs.
pub fn extract_youtube_channel_query(raw: &str) -> Option<String> {
    if extract_youtube_video_id(raw).is_some() {
        return None;
    }
    let parsed = validate_official_youtube_url(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host == "youtu.be" {
        return None;
    }
    let mut segs = parsed.path().split('/').filter(|s| !s.is_empty());
    let first = segs.next()?;
    if first.starts_with('@') && first.len() >= 2 {
        return Some(first.to_string());
    }
    match first.to_ascii_lowercase().as_str() {
        "channel" => {
            let id = segs.next()?;
            (id.starts_with("UC") && id.len() >= 10).then(|| id.to_string())
        }
        "c" | "user" => {
            let name = segs.next()?;
            (!name.is_empty()).then(|| name.to_string())
        }
        _ => None,
    }
}

/// Validate and open an official YouTube URL in the user's default browser.
pub fn open_official_youtube_url(raw: &str) -> Result<(), UrlSecurityError> {
    let validated = validate_official_youtube_url(raw)?;
    open::that(validated.as_str()).map_err(|err| UrlSecurityError::LaunchFailed(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validator_should_accept_official_youtube_hosts() {
        assert!(validate_official_youtube_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ").is_ok());
        assert!(validate_official_youtube_url("https://youtube.com/channel/UC123").is_ok());
        assert!(validate_official_youtube_url("https://youtu.be/dQw4w9WgXcQ").is_ok());
    }

    #[test]
    fn channel_url_extractor_should_parse_channel_handle_custom_and_user_links() {
        assert_eq!(
            extract_youtube_channel_query("https://www.youtube.com/channel/UCX6OQ3DkcsbYNE6H8uQQuVA"),
            Some("UCX6OQ3DkcsbYNE6H8uQQuVA".to_string())
        );
        assert_eq!(
            extract_youtube_channel_query("https://www.youtube.com/@MrBeast/videos"),
            Some("@MrBeast".to_string())
        );
        assert_eq!(
            extract_youtube_channel_query("https://youtube.com/c/Veritasium"),
            Some("Veritasium".to_string())
        );
        assert_eq!(
            extract_youtube_channel_query("https://www.youtube.com/user/Kurzgesagt"),
            Some("Kurzgesagt".to_string())
        );
        // Video links must not be treated as channel links.
        assert_eq!(
            extract_youtube_channel_query("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            None
        );
    }

    #[test]
    fn validator_should_reject_http_scheme() {
        let err = validate_official_youtube_url("http://www.youtube.com/watch?v=abc");
        assert!(matches!(err, Err(UrlSecurityError::InsecureScheme(_))));
    }

    #[test]
    fn validator_should_reject_spoofed_hosts() {
        assert!(validate_official_youtube_url("https://youtube.com.evil.example/watch?v=abc").is_err());
        assert!(validate_official_youtube_url("https://notyoutube.com/watch?v=abc").is_err());
        assert!(validate_official_youtube_url("https://evil.example/?next=youtube.com").is_err());
    }

    #[test]
    fn validator_should_reject_userinfo_credentials() {
        let err = validate_official_youtube_url("https://user@www.youtube.com/watch?v=abc");
        assert!(matches!(err, Err(UrlSecurityError::UserInfoForbidden)));
    }

    #[test]
    fn build_watch_url_should_include_optional_timestamp() {
        let url = build_watch_url("abc123", Some(95)).expect("valid watch url");
        assert_eq!(url, "https://www.youtube.com/watch?v=abc123&t=95s");
    }
}
