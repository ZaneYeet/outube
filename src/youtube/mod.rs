use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::{Client, StatusCode, header};
use serde_json::Value;
use thiserror::Error;

use crate::models::{Channel, Video};
use crate::security::build_watch_url;

/// Errors returned by YouTube data acquisition sources.
#[derive(Debug, Error)]
pub enum YouTubeError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("xml parse error: {0}")]
    Xml(#[from] roxmltree::Error),

    #[error("missing YouTube API key")]
    MissingApiKey,

    #[error("daily YouTube API quota exceeded")]
    QuotaExceeded,

    #[error("API quota exceeded or rate limited (status {0})")]
    RateLimited(u16),

    #[error("channel not found: {0}")]
    ChannelNotFound(String),

    #[error("unexpected response payload: {0}")]
    InvalidPayload(String),
}

/// Result of fetching a channel's recent uploads.
#[derive(Debug, Clone)]
pub struct ChannelFetchResult {
    pub channel_title: String,
    pub channel_handle: String,
    pub subscriber_count: Option<u64>,
    pub videos: Vec<Video>,
    pub etag: Option<String>,
    /// `true` when the server returned `304 Not Modified` for our ETag.
    pub not_modified: bool,
    pub quota_units_used: u32,
}

fn parse_subscriber_count(item: &Value) -> Option<u64> {
    let stats = &item["statistics"];
    if stats["hiddenSubscriberCount"].as_bool().unwrap_or(false) {
        return None;
    }
    stats["subscriberCount"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| stats["subscriberCount"].as_u64())
}

/// Common trait implemented by YouTube Data API v3 and public RSS sources.
#[async_trait]
pub trait YouTubeSource: Send + Sync {
    async fn fetch_channel_videos(
        &self,
        channel: &Channel,
        max_results: usize,
    ) -> Result<ChannelFetchResult, YouTubeError>;

    async fn fetch_top_comments(
        &self,
        video_id: &str,
        max_results: usize,
    ) -> Result<Vec<String>, YouTubeError>;
}

/// Result of a live 1-unit YouTube quota probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaProbeResult {
    /// Key is valid and has quota remaining (probe consumed 1 unit).
    Available,
    /// YouTube explicitly returned `403 quotaExceeded` / `dailyLimitExceeded`.
    Exhausted,
    /// Network, invalid key, or transient error (do not falsely mark quota as 10,000 used).
    Error(String),
}

/// Definitive zero-quota YouTube Shorts check using `HEAD /shorts/{video_id}`
/// with redirects disabled:
/// - `200 OK` -> `Some(true)` (confirmed Short)
/// - `3xx` redirect to `/watch` -> `Some(false)` (confirmed Long-form)
/// - network error / rate limit / unexpected status -> `None` (leave unchanged)
pub async fn probe_is_youtube_short(client: &Client, video_id: &str) -> Option<bool> {
    let id = video_id.trim();
    if id.is_empty() || id.starts_with("demo_") {
        return None;
    }
    let url = format!("https://www.youtube.com/shorts/{id}");
    let resp = client
        .head(&url)
        .timeout(Duration::from_secs(6))
        .send()
        .await
        .ok()?;
    let status = resp.status();
    if status == StatusCode::OK {
        return Some(true);
    }
    if status.is_redirection() {
        let loc = resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        if loc.contains("/watch") {
            return Some(false);
        }
    }
    None
}

/// Zero-quota final-resort Shorts check using the channel's public Shorts RSS
/// feed (`UC...` -> `UUSH...`). Returns all `video_id`s currently present in
/// that channel's Shorts feed. Never consumes YouTube Data API quota.
pub async fn fetch_channel_shorts_rss_ids(
    client: &Client,
    channel_id: &str,
) -> std::collections::HashSet<String> {
    let mut ids = std::collections::HashSet::new();
    let Some(suffix) = channel_id.trim().strip_prefix("UC") else {
        return ids;
    };
    if suffix.is_empty() {
        return ids;
    }
    let playlist_id = format!("UUSH{suffix}");
    let url = format!("https://www.youtube.com/feeds/videos.xml?playlist_id={playlist_id}");
    let Ok(resp) = client.get(&url).timeout(Duration::from_secs(8)).send().await else {
        return ids;
    };
    if !resp.status().is_success() {
        return ids;
    }
    let Ok(xml) = resp.text().await else {
        return ids;
    };
    let Ok(doc) = roxmltree::Document::parse(&xml) else {
        return ids;
    };
    for node in doc.descendants() {
        if node.tag_name().name() == "videoId"
            && let Some(text) = node.text()
        {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                ids.insert(trimmed.to_string());
            }
        }
    }
    ids
}

/// Probe whether the given YouTube Data API v3 key actually has daily quota left
/// (costs 1 unit via `i18nLanguages`). Use this both when the app thinks quota is
/// exhausted (to detect false reports / fresh PT resets) and before starting big scrapes.
pub async fn probe_youtube_quota(api_key: &str) -> QuotaProbeResult {
    let key = api_key.trim();
    if key.is_empty() {
        return QuotaProbeResult::Error("API key is empty.".to_string());
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("OuTube/0.1")
        .build()
        .unwrap_or_else(|_| Client::new());

    let Ok(mut url) = url::Url::parse("https://www.googleapis.com/youtube/v3/i18nLanguages") else {
        return QuotaProbeResult::Error("Invalid probe URL".to_string());
    };
    url.query_pairs_mut()
        .append_pair("part", "snippet")
        .append_pair("hl", "en")
        .append_pair("key", key);

    let resp = match client.get(url).send().await {
        Ok(r) => r,
        Err(e) => return QuotaProbeResult::Error(format!("Network error: {e}")),
    };

    if resp.status().is_success() {
        return QuotaProbeResult::Available;
    }

    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    if status == 403
        && (body.contains("quotaExceeded") || body.contains("dailyLimitExceeded"))
    {
        return QuotaProbeResult::Exhausted;
    }
    let detail = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| body.chars().take(180).collect());
    QuotaProbeResult::Error(format!("HTTP {status}: {detail}"))
}

/// Validate a YouTube Data API v3 key using the lightweight `i18nLanguages`
/// endpoint (costs only 1 quota unit and verifies the key is active for YouTube Data API v3).
pub async fn validate_youtube_api_key(api_key: &str) -> Result<(), String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("API key is empty.".to_string());
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("OuTube/0.1")
        .build()
        .unwrap_or_else(|_| Client::new());

    let mut url = url::Url::parse("https://www.googleapis.com/youtube/v3/i18nLanguages")
        .map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("part", "snippet")
        .append_pair("hl", "en")
        .append_pair("key", key);

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if resp.status().is_success() {
        return Ok(());
    }

    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| body.chars().take(180).collect());
    Err(format!("HTTP {status}: {detail}"))
}

// ---------------------------------------------------------------------------
// 1. Primary: YouTube Data API v3 (with ETag caching & quota tracking)
// ---------------------------------------------------------------------------

pub struct YouTubeDataApiSource {
    client: Client,
    api_key: String,
    quota_used: AtomicU32,
    max_retries: u32,
}

/// High-outlier `chart=mostPopular` categories (Music `10` & News `25` intentionally excluded).
pub const OUTLIER_CATEGORIES: &[&str] = &[
    "28", // Science & Tech
    "27", // Education
    "26", // Howto & Style
    "22", // People & Blogs
    "20", // Gaming
    "24", // Entertainment
    "23", // Comedy
    "19", // Travel & Events
    "2",  // Autos & Vehicles
    "17", // Sports
    "1",  // Film & Animation
];

/// Curated sub-niche & high-CTR format seeds rotated via `scrape_topic_cursor`.
pub const DISCOVERY_SEEDS: &[&str] = &[
    // Sub-niches
    "ai workflow", "self hosted", "hardware teardown", "coding project",
    "case study", "failed startup", "pricing strategy", "solo founder",
    "unsolved mystery", "internet rabbit hole", "lost media", "disaster explained",
    "rise and fall", "engineering failure", "physics experiment", "space mission",
    "megaproject", "productivity system", "deep work", "career switch",
    "editing breakdown", "ui redesign", "thumbnail psychology", "budget makeover",
    "solo travel", "van build", "restoration", "survival camp",
    "video essay", "speedrun explained", "game devlog", "lore explained",
    "woodworking build", "car restoration", "home lab", "training experiment",
    "nutrition myth", "movie ending explained",
    // High-CTR packaging / format seeds
    "I tried", "I spent 100 hours", "I tested", "for 30 days",
    "cheap vs expensive", "why nobody talks about", "how I built",
    "everything wrong with", "tier list", "iceberg explained",
];

/// Deterministically derive a channel's uploads playlist ID (`UC...` -> `UU...`).
/// Returns `None` if `channel_id` does not start with `UC`.
pub fn channel_id_to_uploads_playlist(channel_id: &str) -> Option<String> {
    let trimmed = channel_id.trim();
    trimmed.strip_prefix("UC").map(|rest| format!("UU{rest}"))
}

/// Output of a streaming discovery scrape including updated rotation cursors.
pub struct DiscoveryOutcome {
    pub quota_used: u32,
    pub next_topic_cursor: usize,
    pub next_category_cursor: usize,
}

impl YouTubeDataApiSource {
    pub fn new(api_key: impl Into<String>) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("OuTube/0.1")
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            api_key: api_key.into(),
            quota_used: AtomicU32::new(0),
            max_retries: 8,
        }
    }

    #[allow(dead_code)]
    pub fn quota_used(&self) -> u32 {
        self.quota_used.load(Ordering::Relaxed)
    }

    /// Fetch a single video by ID with all metadata (views, likes, comments,
    /// duration, language, tags, thumbnail) plus its channel metadata.
    pub async fn fetch_video_by_id(&self, video_id: &str) -> Result<(Channel, Video), YouTubeError> {
        if self.api_key.trim().is_empty() {
            return Err(YouTubeError::MissingApiKey);
        }
        let enc_id = url::form_urlencoded::byte_serialize(video_id.trim().as_bytes()).collect::<String>();
        let enc_key = url::form_urlencoded::byte_serialize(self.api_key.trim().as_bytes()).collect::<String>();
        let vid_url = format!(
            "https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&id={enc_id}&key={enc_key}"
        );
        let (json, _, _) = self.get_json_with_retry(&vid_url, None).await?;
        self.quota_used.fetch_add(1, Ordering::Relaxed);

        let item = json
            .as_ref()
            .and_then(|j| j["items"].as_array())
            .and_then(|a| a.first())
            .ok_or_else(|| YouTubeError::InvalidPayload("video not found".into()))?;
        let ch_id = item["snippet"]["channelId"].as_str().unwrap_or_default();
        let ch_title = item["snippet"]["channelTitle"].as_str().unwrap_or(ch_id);
        let video = parse_api_video(item, ch_id, ch_title)
            .ok_or_else(|| YouTubeError::InvalidPayload("could not parse video".into()))?;

        let channel = Channel {
            channel_id: ch_id.to_string(),
            title: ch_title.to_string(),
            handle: String::new(),
            median_long_views: 0.0,
            median_short_views: 0.0,
            early_vph_median: 0.0,
            last_synced_at: Some(Utc::now()),
            etag: None,
            notes: "Added via video link".to_string(),
            subscriber_count: None,
        };
        Ok((channel, video))
    }

    /// Resolve a user-entered channel name (e.g. "MrBeast"), handle ("@MrBeast"),
    /// or raw channel ID ("UC...") to a real YouTube [`Channel`].
    pub async fn resolve_channel_by_query(&self, query: &str) -> Result<Channel, YouTubeError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Err(YouTubeError::ChannelNotFound("empty query".into()));
        }
        if self.api_key.trim().is_empty() {
            return Err(YouTubeError::MissingApiKey);
        }

        // Direct channel ID fast-path (1 quota unit).
        if trimmed.starts_with("UC") && trimmed.len() >= 20 && !trimmed.contains(' ') {
            let encoded_id = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect::<String>();
            let encoded_key = url::form_urlencoded::byte_serialize(self.api_key.trim().as_bytes()).collect::<String>();
            let url = format!(
                "https://www.googleapis.com/youtube/v3/channels?part=snippet,statistics&id={encoded_id}&key={encoded_key}"
            );
            let (json, _, _) = self.get_json_with_retry(&url, None).await?;
            self.quota_used.fetch_add(1, Ordering::Relaxed);
            if let Some(item) = json.as_ref().and_then(|j| j["items"].as_array()).and_then(|a| a.first()) {
                return Ok(Channel {
                    channel_id: trimmed.to_string(),
                    title: item["snippet"]["title"].as_str().unwrap_or(trimmed).to_string(),
                    handle: item["snippet"]["customUrl"].as_str().unwrap_or("").to_string(),
                    median_long_views: 0.0,
                    median_short_views: 0.0,
                    early_vph_median: 0.0,
                    last_synced_at: None,
                    etag: None,
                    notes: String::new(),
                    subscriber_count: parse_subscriber_count(item),
                });
            }
        }

        // Handle lookup fast-path (1 quota unit).
        if trimmed.starts_with('@') && !trimmed.contains(' ') {
            let encoded = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect::<String>();
            let url = format!(
                "https://www.googleapis.com/youtube/v3/channels?part=snippet,statistics&forHandle={encoded}&key={}",
                self.api_key.trim()
            );
            let (json, _, _) = self.get_json_with_retry(&url, None).await?;
            self.quota_used.fetch_add(1, Ordering::Relaxed);
            if let Some(item) = json.as_ref().and_then(|j| j["items"].as_array()).and_then(|a| a.first())
                && let Some(ch_id) = item["id"].as_str()
            {
                return Ok(Channel {
                    channel_id: ch_id.to_string(),
                    title: item["snippet"]["title"].as_str().unwrap_or(trimmed).to_string(),
                    handle: item["snippet"]["customUrl"].as_str().unwrap_or(trimmed).to_string(),
                    median_long_views: 0.0,
                    median_short_views: 0.0,
                    early_vph_median: 0.0,
                    last_synced_at: None,
                    etag: None,
                    notes: String::new(),
                    subscriber_count: parse_subscriber_count(item),
                });
            }
        }

        // Search by display name (e.g. "MrBeast", "Veritasium", "Gordon Ramsay").
        let encoded = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect::<String>();
        let url = format!(
            "https://www.googleapis.com/youtube/v3/search?part=snippet&type=channel&maxResults=1&q={encoded}&key={}",
            self.api_key.trim()
        );
        let (json, _, _) = self.get_json_with_retry(&url, None).await?;
        self.quota_used.fetch_add(100, Ordering::Relaxed);

        let item = json
            .as_ref()
            .and_then(|j| j["items"].as_array())
            .and_then(|a| a.first())
            .ok_or_else(|| YouTubeError::ChannelNotFound(trimmed.to_string()))?;

        let ch_id = item["id"]["channelId"]
            .as_str()
            .or_else(|| item["snippet"]["channelId"].as_str())
            .ok_or_else(|| YouTubeError::ChannelNotFound(trimmed.to_string()))?;
        let title = item["snippet"]["channelTitle"]
            .as_str()
            .or_else(|| item["snippet"]["title"].as_str())
            .unwrap_or(trimmed);

        Ok(Channel {
            channel_id: ch_id.to_string(),
            title: title.to_string(),
            handle: String::new(),
            median_long_views: 0.0,
            median_short_views: 0.0,
            early_vph_median: 0.0,
            last_synced_at: None,
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        })
    }

    /// Fast topic/niche search (~1.5–3s) that streams each discovered channel's
    /// videos immediately over `progress_tx` as they arrive so the UI updates live.
    pub async fn search_topic_fast_streaming(
        &self,
        query: &str,
        remaining_quota: u32,
        baseline_window_n: usize,
        languages: &[String],
        progress_tx: tokio::sync::mpsc::UnboundedSender<(Channel, Vec<Video>, u32)>,
    ) -> Result<u32, YouTubeError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(0);
        }
        if self.api_key.trim().is_empty() {
            return Err(YouTubeError::MissingApiKey);
        }
        if remaining_quota < 101 {
            return Err(YouTubeError::RateLimited(429));
        }

        let langs: Vec<String> = if languages.is_empty() {
            vec!["en".to_string(), "hi".to_string()]
        } else {
            languages.to_vec()
        };

        let mut spent = 0u32;
        let enc_q = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect::<String>();
        let enc_k = url::form_urlencoded::byte_serialize(self.api_key.trim().as_bytes()).collect::<String>();

        let mut video_ids = Vec::new();
        let mut channel_map = std::collections::HashMap::<String, String>::new();
        for lang in &langs {
            if spent + 100 > remaining_quota {
                break;
            }
            let enc_lang = url::form_urlencoded::byte_serialize(lang.as_bytes()).collect::<String>();
            let search_url = format!(
                "https://www.googleapis.com/youtube/v3/search?part=snippet&type=video&relevanceLanguage={enc_lang}&maxResults=25&q={enc_q}&key={enc_k}"
            );
            if let Ok((Some(search_json), _, _)) = self.get_json_with_retry(&search_url, None).await {
                spent += 100;
                self.quota_used.fetch_add(100, Ordering::Relaxed);
                for item in search_json["items"].as_array().into_iter().flatten() {
                    if let Some(vid) = item["id"]["videoId"].as_str() {
                        video_ids.push(vid.to_string());
                    }
                    if let Some(ch_id) = item["snippet"]["channelId"].as_str() {
                        let title = item["snippet"]["channelTitle"].as_str().unwrap_or(ch_id);
                        channel_map.entry(ch_id.to_string()).or_insert_with(|| title.to_string());
                    }
                }
            }
        }

        // Immediately emit initial search-hit videos grouped by channel so UI updates fast!
        if !video_ids.is_empty() && spent + 1 <= remaining_quota {
            let ids_param = url::form_urlencoded::byte_serialize(video_ids.join(",").as_bytes())
                .collect::<String>();
            let vids_url = format!(
                "https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&id={ids_param}&key={enc_k}"
            );
            if let Ok((Some(vids_json), _, _)) = self.get_json_with_retry(&vids_url, None).await {
                spent += 1;
                self.quota_used.fetch_add(1, Ordering::Relaxed);
                let now = Utc::now();
                let mut grouped: std::collections::HashMap<String, (String, Vec<Video>)> =
                    std::collections::HashMap::new();
                for item in vids_json["items"].as_array().into_iter().flatten() {
                    let ch_id = item["snippet"]["channelId"].as_str().unwrap_or_default();
                    let ch_title = item["snippet"]["channelTitle"].as_str().unwrap_or(ch_id);
                    if let Some(v) = parse_api_video(item, ch_id, ch_title) {
                        grouped
                            .entry(ch_id.to_string())
                            .or_insert_with(|| (ch_title.to_string(), Vec::new()))
                            .1
                            .push(v);
                    }
                }
                for (ch_id, (ch_title, vids)) in grouped {
                    let ch = Channel {
                        channel_id: ch_id,
                        title: ch_title,
                        handle: String::new(),
                        median_long_views: 0.0,
                        median_short_views: 0.0,
                        early_vph_median: 0.0,
                        last_synced_at: Some(now),
                        etag: None,
                        notes: "Auto-tracked from search".to_string(),
                        subscriber_count: None,
                    };
                    let _ = progress_tx.send((ch, vids, spent));
                }
            }
        }

        // Now fetch channel upload baselines concurrently and stream each as soon as it lands.
        let now = Utc::now();
        let mut join_set = tokio::task::JoinSet::new();
        let max_uploads = baseline_window_n.clamp(10, 20);
        for (ch_id, ch_title) in channel_map.into_iter().take(12) {
            if spent + 3 > remaining_quota {
                break;
            }
            spent += 3;
            let key = self.api_key.clone();
            join_set.spawn(async move {
                let api = YouTubeDataApiSource::new(key);
                let mut ch = Channel {
                    channel_id: ch_id,
                    title: ch_title,
                    handle: String::new(),
                    median_long_views: 0.0,
                    median_short_views: 0.0,
                    early_vph_median: 0.0,
                    last_synced_at: Some(now),
                    etag: None,
                    notes: "Auto-tracked from search".to_string(),
                    subscriber_count: None,
                };
                match api.fetch_channel_videos(&ch, max_uploads).await {
                    Ok(fetched) => {
                        ch.title = fetched.channel_title;
                        ch.handle = fetched.channel_handle;
                        ch.subscriber_count = fetched.subscriber_count;
                        ch.etag = fetched.etag;
                        Some((ch, fetched.videos))
                    }
                    Err(_) => None,
                }
            });
        }

        while let Some(res) = join_set.join_next().await {
            if let Ok(Some((ch, ch_vids))) = res {
                let _ = progress_tx.send((ch, ch_vids, spent));
            }
        }

        Ok(spent)
    }

    /// Fast topic/niche search (~1.5–3s) using 1 `search.list` call per selected
    /// language (YouTube handles typos & related searches natively) + batched
    /// `videos.list` + concurrent channel baseline lookups.
    pub async fn search_topic_fast(
        &self,
        query: &str,
        remaining_quota: u32,
        baseline_window_n: usize,
        languages: &[String],
    ) -> Result<(Vec<Channel>, Vec<Video>, u32), YouTubeError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok((Vec::new(), Vec::new(), 0));
        }
        if self.api_key.trim().is_empty() {
            return Err(YouTubeError::MissingApiKey);
        }
        if remaining_quota < 101 {
            return Err(YouTubeError::RateLimited(429));
        }

        let langs: Vec<String> = if languages.is_empty() {
            vec!["en".to_string(), "hi".to_string()]
        } else {
            languages.to_vec()
        };

        let mut spent = 0u32;
        let enc_q = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect::<String>();
        let enc_k = url::form_urlencoded::byte_serialize(self.api_key.trim().as_bytes()).collect::<String>();

        let mut video_ids = Vec::new();
        let mut channel_map = std::collections::HashMap::<String, String>::new();
        for lang in &langs {
            if spent + 100 > remaining_quota {
                break;
            }
            let enc_lang = url::form_urlencoded::byte_serialize(lang.as_bytes()).collect::<String>();
            let search_url = format!(
                "https://www.googleapis.com/youtube/v3/search?part=snippet&type=video&relevanceLanguage={enc_lang}&maxResults=25&q={enc_q}&key={enc_k}"
            );
            if let Ok((Some(search_json), _, _)) = self.get_json_with_retry(&search_url, None).await {
                spent += 100;
                self.quota_used.fetch_add(100, Ordering::Relaxed);
                for item in search_json["items"].as_array().into_iter().flatten() {
                    if let Some(vid) = item["id"]["videoId"].as_str() {
                        video_ids.push(vid.to_string());
                    }
                    if let Some(ch_id) = item["snippet"]["channelId"].as_str() {
                        let title = item["snippet"]["channelTitle"].as_str().unwrap_or(ch_id);
                        channel_map.entry(ch_id.to_string()).or_insert_with(|| title.to_string());
                    }
                }
            }
        }

        let mut videos = Vec::new();
        if !video_ids.is_empty() && spent + 1 <= remaining_quota {
            let ids_param = url::form_urlencoded::byte_serialize(video_ids.join(",").as_bytes())
                .collect::<String>();
            let vids_url = format!(
                "https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&id={ids_param}&key={enc_k}"
            );
            if let Ok((Some(vids_json), _, _)) = self.get_json_with_retry(&vids_url, None).await {
                spent += 1;
                self.quota_used.fetch_add(1, Ordering::Relaxed);
                for item in vids_json["items"].as_array().into_iter().flatten() {
                    let ch_id = item["snippet"]["channelId"].as_str().unwrap_or_default();
                    let ch_title = item["snippet"]["channelTitle"].as_str().unwrap_or(ch_id);
                    if let Some(v) = parse_api_video(item, ch_id, ch_title) {
                        videos.push(v);
                    }
                }
            }
        }

        // Fetch baselines for up to 8 discovered channels CONCURRENTLY so search stays snappy.
        let now = Utc::now();
        let mut join_set = tokio::task::JoinSet::new();
        let max_channels = 8usize;
        let max_uploads = baseline_window_n.clamp(10, 20);
        for (ch_id, ch_title) in channel_map.into_iter().take(max_channels) {
            if spent + 3 > remaining_quota {
                break;
            }
            spent += 3;
            let key = self.api_key.clone();
            join_set.spawn(async move {
                let api = YouTubeDataApiSource::new(key);
                let mut ch = Channel {
                    channel_id: ch_id,
                    title: ch_title,
                    handle: String::new(),
                    median_long_views: 0.0,
                    median_short_views: 0.0,
                    early_vph_median: 0.0,
                    last_synced_at: Some(now),
                    etag: None,
                    notes: "Auto-tracked from search".to_string(),
                    subscriber_count: None,
                };
                match api.fetch_channel_videos(&ch, max_uploads).await {
                    Ok(fetched) => {
                        ch.title = fetched.channel_title;
                        ch.handle = fetched.channel_handle;
                        ch.subscriber_count = fetched.subscriber_count;
                        ch.etag = fetched.etag;
                        Some((ch, fetched.videos))
                    }
                    Err(_) => Some((ch, Vec::new())),
                }
            });
        }

        let mut channels = Vec::new();
        while let Some(res) = join_set.join_next().await {
            if let Ok(Some((ch, ch_vids))) = res {
                channels.push(ch);
                videos.extend(ch_vids);
            }
        }

        // Deduplicate by video_id while keeping the freshest record.
        let mut seen = std::collections::HashSet::new();
        videos.retain(|v| seen.insert(v.video_id.clone()));

        Ok((channels, videos, spent))
    }

    /// Streaming discovery scrape:
    /// - Step 1: rotated `chart=mostPopular` across high-outlier categories (1 unit each)
    /// - Step 2: cursor-rotated sub-niche & format seeds (`~25%` budget, language pre-filtered)
    /// - Step 3: 2-unit `fetch_channel_uploads_fast` harvesting (`~75%` budget, skipping recently-synced channels)
    /// - Emits exact `quota_units_used` (no optimistic pre-increments).
    #[allow(clippy::too_many_arguments)]
    pub async fn discover_outliers_streaming(
        &self,
        niche_query: &str,
        remaining_quota: u32,
        baseline_window_n: usize,
        languages: &[String],
        skip_channel_ids: &std::collections::HashSet<String>,
        topic_cursor: usize,
        category_cursor: usize,
        progress_tx: tokio::sync::mpsc::UnboundedSender<(Option<Channel>, Vec<Video>, u32, usize, usize)>,
    ) -> Result<DiscoveryOutcome, YouTubeError> {
        if self.api_key.trim().is_empty() {
            return Err(YouTubeError::MissingApiKey);
        }
        if remaining_quota < 10 {
            return Err(YouTubeError::RateLimited(429));
        }

        let mut spent = 0u32;
        let mut discovered_channels = std::collections::HashMap::<String, String>::new();
        let enc_k = url::form_urlencoded::byte_serialize(self.api_key.trim().as_bytes()).collect::<String>();
        let langs: Vec<String> = if languages.is_empty() {
            vec!["en".to_string(), "hi".to_string()]
        } else {
            languages.to_vec()
        };

        let mut next_cat_cursor = category_cursor % OUTLIER_CATEGORIES.len();
        let mut next_topic_cursor = topic_cursor % DISCOVERY_SEEDS.len();

        // Step 1: cheap category-filtered `chart=mostPopular` (1 unit each)
        let regions = ["US", "GB", "CA", "AU", "IN"];
        let mut done = 0usize;
        let est_total = 12usize;
        if niche_query.trim().is_empty() {
            let cat_budget = (remaining_quota / 10).clamp(4, 15);
            let mut cat_spent = 0u32;
            for i in 0..cat_budget as usize {
                if spent + 1 > remaining_quota || cat_spent >= cat_budget {
                    break;
                }
                let cat_id = OUTLIER_CATEGORIES[next_cat_cursor % OUTLIER_CATEGORIES.len()];
                next_cat_cursor = (next_cat_cursor + 1) % OUTLIER_CATEGORIES.len();
                let region = regions[i % regions.len()];
                let url = format!(
                    "https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&chart=mostPopular&regionCode={region}&videoCategoryId={cat_id}&maxResults=50&key={enc_k}"
                );
                match self.get_json_with_retry(&url, None).await {
                    Ok((Some(json), _, _)) => {
                        spent += 1;
                        cat_spent += 1;
                        self.quota_used.fetch_add(1, Ordering::Relaxed);
                        let mut batch = Vec::new();
                        for item in json["items"].as_array().into_iter().flatten() {
                            let ch_id = item["snippet"]["channelId"].as_str().unwrap_or_default();
                            let ch_title = item["snippet"]["channelTitle"].as_str().unwrap_or(ch_id);
                            if let Some(video) = parse_api_video(item, ch_id, ch_title)
                                && is_allowed_language(&video.language, &langs)
                            {
                                if !ch_id.is_empty() && !skip_channel_ids.contains(ch_id) {
                                    discovered_channels
                                        .entry(ch_id.to_string())
                                        .or_insert_with(|| ch_title.to_string());
                                }
                                batch.push(video);
                            }
                        }
                        done += 1;
                        let _ = progress_tx.send((None, batch, spent, done, est_total.max(done + 1)));
                    }
                    Err(YouTubeError::QuotaExceeded) => return Err(YouTubeError::QuotaExceeded),
                    _ => {}
                }
            }
        }

        // Step 2: ~25% budget on cursor-rotated sub-niche & format seeds (75% saved for 2-unit baselines)
        let search_budget = (remaining_quota.saturating_sub(spent) as f32 * 0.25) as u32;
        let mut search_spent = 0u32;
        let now = Utc::now();
        let orders = ["relevance", "date", "viewCount"];
        let max_search_calls = if niche_query.trim().is_empty() {
            (search_budget / 100) as usize
        } else {
            (search_budget / 100).clamp(1, 6) as usize
        };

        let mut search_call_idx = 0usize;
        while search_call_idx < max_search_calls
            && search_spent + 100 <= search_budget.max(if niche_query.trim().is_empty() { 0 } else { 100 })
            && spent + 100 <= remaining_quota
        {
            let q = if niche_query.trim().is_empty() {
                let seed = DISCOVERY_SEEDS[next_topic_cursor % DISCOVERY_SEEDS.len()];
                next_topic_cursor = (next_topic_cursor + 1) % DISCOVERY_SEEDS.len();
                seed.to_string()
            } else {
                niche_query.trim().to_string()
            };
            let lang = &langs[search_call_idx % langs.len()];
            let order = orders[search_call_idx % orders.len()];
            let days_back = if order == "date" { 14 } else { 90 };
            let published_after = (now - chrono::Duration::days(days_back)).to_rfc3339();
            let dur_param = match search_call_idx % 3 {
                0 => "&videoDuration=medium",
                1 => "&videoDuration=long",
                _ => "",
            };
            let enc_q = url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>();
            let enc_lang = url::form_urlencoded::byte_serialize(lang.as_bytes()).collect::<String>();
            let enc_after = url::form_urlencoded::byte_serialize(published_after.as_bytes()).collect::<String>();
            let url = format!(
                "https://www.googleapis.com/youtube/v3/search?part=snippet&type=video&order={order}&publishedAfter={enc_after}&relevanceLanguage={enc_lang}{dur_param}&maxResults=50&q={enc_q}&key={enc_k}"
            );
            search_call_idx += 1;

            match self.get_json_with_retry(&url, None).await {
                Ok((Some(json), _, _)) => {
                    search_spent += 100;
                    spent += 100;
                    self.quota_used.fetch_add(100, Ordering::Relaxed);

                    // Batch returned videoIds into a single 1-unit videos.list to language-filter BEFORE spending 2 units/channel!
                    let mut candidate_vids = Vec::new();
                    for item in json["items"].as_array().into_iter().flatten() {
                        if let Some(vid) = item["id"]["videoId"].as_str() {
                            candidate_vids.push(vid.to_string());
                        }
                    }
                    if !candidate_vids.is_empty() && spent + 1 <= remaining_quota {
                        let ids = candidate_vids.join(",");
                        let vurl = format!(
                            "https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&id={ids}&key={enc_k}"
                        );
                        match self.get_json_with_retry(&vurl, None).await {
                            Ok((Some(vjson), _, _)) => {
                                spent += 1;
                                self.quota_used.fetch_add(1, Ordering::Relaxed);
                                for item in vjson["items"].as_array().into_iter().flatten() {
                                    let ch_id = item["snippet"]["channelId"].as_str().unwrap_or_default();
                                    let ch_title = item["snippet"]["channelTitle"].as_str().unwrap_or(ch_id);
                                    if let Some(video) = parse_api_video(item, ch_id, ch_title)
                                        && is_allowed_language(&video.language, &langs)
                                        && !ch_id.is_empty()
                                        && !skip_channel_ids.contains(ch_id)
                                    {
                                        discovered_channels
                                            .entry(ch_id.to_string())
                                            .or_insert_with(|| ch_title.to_string());
                                    }
                                }
                            }
                            Err(YouTubeError::QuotaExceeded) => return Err(YouTubeError::QuotaExceeded),
                            _ => {}
                        }
                    }

                    done += 1;
                    let est_now = done + discovered_channels.len().min((remaining_quota.saturating_sub(spent) / 2) as usize);
                    let _ = progress_tx.send((None, Vec::new(), spent, done, est_now.max(done + 1)));
                }
                Err(YouTubeError::QuotaExceeded) => return Err(YouTubeError::QuotaExceeded),
                _ => {}
            }
        }

        // Step 3: 2-unit fast baseline harvesting (UU... uploads playlist, skips channels.list)
        let max_by_quota = (remaining_quota.saturating_sub(spent) / 2) as usize;
        let channels_to_fetch: Vec<(String, String)> = discovered_channels
            .into_iter()
            .take(max_by_quota)
            .collect();

        // Cheaply batch-fetch subscriber counts & handles (1 unit per 50 channels)
        let sub_ids: Vec<String> = channels_to_fetch.iter().map(|(id, _)| id.clone()).collect();
        let (batch_meta, meta_spent) = if !sub_ids.is_empty()
            && spent + sub_ids.len().div_ceil(50) as u32 <= remaining_quota
        {
            match self.fetch_channels_batch(&sub_ids).await {
                Ok(res) => res,
                Err(YouTubeError::QuotaExceeded) => return Err(YouTubeError::QuotaExceeded),
                Err(_) => (std::collections::HashMap::new(), 0),
            }
        } else {
            (std::collections::HashMap::new(), 0)
        };
        spent = spent.saturating_add(meta_spent);

        let total_steps = (done + channels_to_fetch.len()).max(1);
        let max_uploads = baseline_window_n.clamp(10, 30);

        for chunk in channels_to_fetch.chunks(10) {
            if spent + 2 > remaining_quota {
                break;
            }
            let mut join_set = tokio::task::JoinSet::new();
            let mut launched = 0u32;
            for (ch_id, ch_title) in chunk {
                if spent + launched * 2 + 2 > remaining_quota {
                    break;
                }
                launched += 1;
                let key = self.api_key.clone();
                let ch_id = ch_id.clone();
                let (meta_title, meta_handle, meta_subs) = batch_meta
                    .get(&ch_id)
                    .cloned()
                    .unwrap_or_else(|| (ch_title.clone(), String::new(), None));
                join_set.spawn(async move {
                    let api = YouTubeDataApiSource::new(key);
                    let mut ch = Channel {
                        channel_id: ch_id.clone(),
                        title: meta_title.clone(),
                        handle: meta_handle,
                        median_long_views: 0.0,
                        median_short_views: 0.0,
                        early_vph_median: 0.0,
                        last_synced_at: Some(now),
                        etag: None,
                        notes: "Discovered via Scrape".to_string(),
                        subscriber_count: meta_subs,
                    };
                    match api.fetch_channel_uploads_fast(&ch_id, &meta_title, max_uploads).await {
                        Ok(fetched) => {
                            ch.title = fetched.channel_title;
                            ch.subscriber_count = ch.subscriber_count.or(fetched.subscriber_count);
                            (Some((ch, fetched.videos)), fetched.quota_units_used)
                        }
                        Err(_) => match api.fetch_channel_videos(&ch, max_uploads).await {
                            Ok(fetched) => {
                                ch.title = fetched.channel_title;
                                ch.handle = fetched.channel_handle;
                                ch.subscriber_count = fetched.subscriber_count.or(ch.subscriber_count);
                                ch.etag = fetched.etag;
                                (Some((ch, fetched.videos)), fetched.quota_units_used)
                            }
                            Err(_) => (None, 0),
                        },
                    }
                });
            }

            while let Some(res) = join_set.join_next().await {
                done += 1;
                if let Ok((opt, used)) = res {
                    spent = spent.saturating_add(used);
                    if let Some((ch, vids)) = opt {
                        let _ = progress_tx.send((Some(ch), vids, spent, done, total_steps));
                    } else {
                        let _ = progress_tx.send((None, Vec::new(), spent, done, total_steps));
                    }
                }
            }
        }

        Ok(DiscoveryOutcome {
            quota_used: spent,
            next_topic_cursor,
            next_category_cursor: next_cat_cursor,
        })
    }

    /// Reuses the cursor-rotated, language-aware, 2-unit streaming pipeline for scroll fetches.
    #[allow(clippy::too_many_arguments)]
    pub async fn discover_outliers_with_quota(
        &self,
        niche_query: &str,
        remaining_quota: u32,
        baseline_window_n: usize,
        languages: &[String],
        skip_channel_ids: &std::collections::HashSet<String>,
        topic_cursor: usize,
        category_cursor: usize,
    ) -> Result<(Vec<Channel>, Vec<Video>, DiscoveryOutcome), YouTubeError> {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let outcome = self
            .discover_outliers_streaming(
                niche_query,
                remaining_quota,
                baseline_window_n,
                languages,
                skip_channel_ids,
                topic_cursor,
                category_cursor,
                tx,
            )
            .await?;
        let mut channels = Vec::new();
        let mut videos = Vec::new();
        while let Some((opt_ch, vids, _, _, _)) = rx.recv().await {
            if let Some(ch) = opt_ch {
                channels.push(ch);
            }
            videos.extend(vids);
        }
        Ok((channels, videos, outcome))
    }

    /// Fast 2-unit channel baseline fetch:
    /// `playlistItems.list` (1 unit) + batched `videos.list` up to 50 IDs (1 unit).
    pub async fn fetch_channel_uploads_fast(
        &self,
        channel_id: &str,
        fallback_title: &str,
        max_results: usize,
    ) -> Result<ChannelFetchResult, YouTubeError> {
        if self.api_key.trim().is_empty() {
            return Err(YouTubeError::MissingApiKey);
        }
        let Some(uploads_id) = channel_id_to_uploads_playlist(channel_id) else {
            return Err(YouTubeError::InvalidPayload("non-UC channel id".into()));
        };

        let mut quota_this_call = 0u32;
        let enc_key = url::form_urlencoded::byte_serialize(self.api_key.trim().as_bytes())
            .collect::<String>();
        let pl_url = format!(
            "https://www.googleapis.com/youtube/v3/playlistItems?part=contentDetails&playlistId={uploads_id}&maxResults={}&key={enc_key}",
            max_results.clamp(1, 50),
        );
        let (pl_json, _, _) = self.get_json_with_retry(&pl_url, None).await?;
        quota_this_call += 1;
        self.quota_used.fetch_add(1, Ordering::Relaxed);

        let video_ids: Vec<String> = pl_json
            .as_ref()
            .and_then(|j| j["items"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|it| it["contentDetails"]["videoId"].as_str().map(str::to_string))
            .collect();

        if video_ids.is_empty() {
            return Ok(ChannelFetchResult {
                channel_title: fallback_title.to_string(),
                channel_handle: String::new(),
                subscriber_count: None,
                videos: Vec::new(),
                etag: None,
                not_modified: false,
                quota_units_used: quota_this_call,
            });
        }

        let ids_param = video_ids.join(",");
        let vids_url = format!(
            "https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&id={ids_param}&key={enc_key}"
        );
        let (vids_json, _, _) = self.get_json_with_retry(&vids_url, None).await?;
        quota_this_call += 1;
        self.quota_used.fetch_add(1, Ordering::Relaxed);

        let mut resolved_title = fallback_title.to_string();
        let videos: Vec<Video> = vids_json
            .as_ref()
            .and_then(|j| j["items"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| {
                if (resolved_title.is_empty() || resolved_title == channel_id)
                    && let Some(t) = v["snippet"]["channelTitle"].as_str()
                {
                    resolved_title = t.to_string();
                }
                parse_api_video(v, channel_id, &resolved_title)
            })
            .collect();

        Ok(ChannelFetchResult {
            channel_title: resolved_title,
            channel_handle: String::new(),
            subscriber_count: None,
            videos,
            etag: None,
            not_modified: false,
            quota_units_used: quota_this_call,
        })
    }

    /// Bulk-fetch channel `(title, handle, subscriber_count)` for up to 50 IDs per 1 quota unit.
    pub async fn fetch_channels_batch(
        &self,
        channel_ids: &[String],
    ) -> Result<(std::collections::HashMap<String, (String, String, Option<u64>)>, u32), YouTubeError> {
        let mut out = std::collections::HashMap::new();
        if channel_ids.is_empty() || self.api_key.trim().is_empty() {
            return Ok((out, 0));
        }
        let enc_key = url::form_urlencoded::byte_serialize(self.api_key.trim().as_bytes())
            .collect::<String>();
        let mut spent = 0u32;
        for chunk in channel_ids.chunks(50) {
            let ids = chunk.join(",");
            let url = format!(
                "https://www.googleapis.com/youtube/v3/channels?part=snippet,statistics&id={ids}&key={enc_key}"
            );
            if let Ok((Some(json), _, _)) = self.get_json_with_retry(&url, None).await {
                spent += 1;
                self.quota_used.fetch_add(1, Ordering::Relaxed);
                for item in json["items"].as_array().into_iter().flatten() {
                    if let Some(id) = item["id"].as_str() {
                        let title = item["snippet"]["title"].as_str().unwrap_or(id).to_string();
                        let handle = item["snippet"]["customUrl"].as_str().unwrap_or_default().to_string();
                        let subs = parse_subscriber_count(item);
                        out.insert(id.to_string(), (title, handle, subs));
                    }
                }
            }
        }
        Ok((out, spent))
    }

    async fn get_json_with_retry(
        &self,
        url: &str,
        if_none_match: Option<&str>,
    ) -> Result<(Option<Value>, Option<String>, bool), YouTubeError> {
        let mut backoff = Duration::from_secs(1);
        let max_backoff = Duration::from_secs(20);
        for attempt in 0..=self.max_retries {
            let mut req = self.client.get(url);
            if let Some(etag) = if_none_match {
                req = req.header(header::IF_NONE_MATCH, etag);
            }

            let resp = match req.send().await {
                Ok(r) => r,
                Err(err) => {
                    if attempt < self.max_retries {
                        tracing::warn!(%err, attempt = attempt + 1, "YouTube HTTP error; waiting before retry");
                        tokio::time::sleep(backoff).await;
                        backoff = (backoff * 2).min(max_backoff);
                        continue;
                    }
                    return Err(YouTubeError::Http(err));
                }
            };
            let status = resp.status();

            if status == StatusCode::NOT_MODIFIED {
                return Ok((None, if_none_match.map(str::to_string), true));
            }

            if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
                if attempt < self.max_retries {
                    let retry_after = resp
                        .headers()
                        .get(header::RETRY_AFTER)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.trim().parse::<u64>().ok())
                        .map(|s| Duration::from_secs(s.min(60)));
                    let wait = retry_after.unwrap_or(backoff);
                    tracing::warn!(status = status.as_u16(), attempt = attempt + 1, wait_secs = wait.as_secs(), "YouTube rate limit/server error; waiting and retrying");
                    tokio::time::sleep(wait).await;
                    backoff = (backoff * 2).min(max_backoff);
                    continue;
                }
                return Err(YouTubeError::RateLimited(status.as_u16()));
            }

            if status == StatusCode::FORBIDDEN {
                let body_text = resp.text().await.unwrap_or_default();
                let is_daily_quota = body_text.contains("quotaExceeded")
                    || body_text.contains("dailyLimitExceeded");
                if is_daily_quota {
                    tracing::warn!("YouTube daily quota exhausted (403 quotaExceeded)");
                    return Err(YouTubeError::QuotaExceeded);
                }
                let is_burst_throttle = body_text.contains("userRateLimitExceeded")
                    || body_text.contains("rateLimitExceeded");
                if is_burst_throttle && attempt < self.max_retries {
                    tracing::warn!(attempt = attempt + 1, wait_secs = backoff.as_secs(), "YouTube 403 burst throttle; waiting and retrying");
                    tokio::time::sleep(backoff).await;
                    backoff = (backoff * 2).min(max_backoff);
                    continue;
                }
                return Err(YouTubeError::RateLimited(status.as_u16()));
            }

            let etag = resp
                .headers()
                .get(header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let body: Value = resp.json().await?;
            return Ok((Some(body), etag, false));
        }

        Err(YouTubeError::RateLimited(429))
    }
}

#[async_trait]
impl YouTubeSource for YouTubeDataApiSource {
    async fn fetch_channel_videos(
        &self,
        channel: &Channel,
        max_results: usize,
    ) -> Result<ChannelFetchResult, YouTubeError> {
        if self.api_key.trim().is_empty() {
            return Err(YouTubeError::MissingApiKey);
        }

        let mut quota_this_call = 0u32;

        // Step 1: resolve uploads playlist id & title.
        let enc_ch = url::form_urlencoded::byte_serialize(channel.channel_id.trim().as_bytes()).collect::<String>();
        let enc_key = url::form_urlencoded::byte_serialize(self.api_key.trim().as_bytes()).collect::<String>();
        let ch_url = format!(
            "https://www.googleapis.com/youtube/v3/channels?part=snippet,contentDetails,statistics&id={enc_ch}&key={enc_key}"
        );
        let (ch_json, etag, not_modified) = self
            .get_json_with_retry(&ch_url, channel.etag.as_deref())
            .await?;
        quota_this_call += 1;
        self.quota_used.fetch_add(1, Ordering::Relaxed);

        if not_modified {
            return Ok(ChannelFetchResult {
                channel_title: channel.title.clone(),
                channel_handle: channel.handle.clone(),
                subscriber_count: channel.subscriber_count,
                videos: Vec::new(),
                etag,
                not_modified: true,
                quota_units_used: quota_this_call,
            });
        }

        let ch_json =
            ch_json.ok_or_else(|| YouTubeError::ChannelNotFound(channel.channel_id.clone()))?;
        let item = ch_json["items"]
            .as_array()
            .and_then(|a| a.first())
            .ok_or_else(|| YouTubeError::ChannelNotFound(channel.channel_id.clone()))?;

        let channel_title = item["snippet"]["title"]
            .as_str()
            .unwrap_or(&channel.title)
            .to_string();
        let channel_handle = item["snippet"]["customUrl"]
            .as_str()
            .unwrap_or(&channel.handle)
            .to_string();
        let subscriber_count = parse_subscriber_count(item);
        let uploads_id = item["contentDetails"]["relatedPlaylists"]["uploads"]
            .as_str()
            .ok_or_else(|| YouTubeError::InvalidPayload("missing uploads playlist".into()))?;

        // Step 2: fetch recent video IDs from the uploads playlist.
        let pl_url = format!(
            "https://www.googleapis.com/youtube/v3/playlistItems?part=contentDetails&playlistId={uploads_id}&maxResults={}&key={}",
            max_results.clamp(1, 50),
            self.api_key.trim()
        );
        let (pl_json, _, _) = self.get_json_with_retry(&pl_url, None).await?;
        quota_this_call += 1;
        self.quota_used.fetch_add(1, Ordering::Relaxed);

        let video_ids: Vec<String> = pl_json
            .as_ref()
            .and_then(|j| j["items"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|it| it["contentDetails"]["videoId"].as_str().map(str::to_string))
            .collect();

        if video_ids.is_empty() {
            return Ok(ChannelFetchResult {
                channel_title,
                channel_handle,
                subscriber_count,
                videos: Vec::new(),
                etag,
                not_modified: false,
                quota_units_used: quota_this_call,
            });
        }

        // Step 3: batch-fetch video stats, duration, and snippets (1 quota unit per 50 videos).
        let ids_param = video_ids.join(",");
        let vids_url = format!(
            "https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&id={ids_param}&key={}",
            self.api_key.trim()
        );
        let (vids_json, _, _) = self.get_json_with_retry(&vids_url, None).await?;
        quota_this_call += 1;
        self.quota_used.fetch_add(1, Ordering::Relaxed);

        let videos = vids_json
            .as_ref()
            .and_then(|j| j["items"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| parse_api_video(v, &channel.channel_id, &channel_title))
            .collect();

        Ok(ChannelFetchResult {
            channel_title,
            channel_handle,
            subscriber_count,
            videos,
            etag,
            not_modified: false,
            quota_units_used: quota_this_call,
        })
    }

    async fn fetch_top_comments(
        &self,
        video_id: &str,
        max_results: usize,
    ) -> Result<Vec<String>, YouTubeError> {
        if self.api_key.trim().is_empty() {
            return Err(YouTubeError::MissingApiKey);
        }
        let url = format!(
            "https://www.googleapis.com/youtube/v3/commentThreads?part=snippet&videoId={video_id}&order=relevance&maxResults={}&key={}",
            max_results.clamp(1, 50),
            self.api_key.trim()
        );
        let (json, _, _) = self.get_json_with_retry(&url, None).await?;
        self.quota_used.fetch_add(1, Ordering::Relaxed);

        let comments = json
            .as_ref()
            .and_then(|j| j["items"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|it| {
                it["snippet"]["topLevelComment"]["snippet"]["textOriginal"]
                    .as_str()
                    .map(str::to_string)
            })
            .collect();
        Ok(comments)
    }
}

/// Detect the video's language strictly from YouTube metadata when present,
/// or fall back to Unicode script inspection (never blindly defaulting Tamil/Arabic/CJK to English).
pub fn detect_video_language(snippet: &Value, title: &str) -> String {
    if let Some(code) = snippet["defaultAudioLanguage"]
        .as_str()
        .or_else(|| snippet["defaultLanguage"].as_str())
        .map(|s| s.split('-').next().unwrap_or(s).trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
    {
        return code;
    }

    for ch in title.chars() {
        match ch as u32 {
            // Devanagari (Hindi / Marathi)
            0x0900..=0x097F => return "hi".to_string(),
            // Arabic / Persian / Urdu
            0x0600..=0x06FF => return "ar".to_string(),
            // Cyrillic (Russian / Ukrainian)
            0x0400..=0x04FF => return "ru".to_string(),
            // Hiragana / Katakana (Japanese)
            0x3040..=0x30FF => return "ja".to_string(),
            // Hangul (Korean)
            0xAC00..=0xD7AF => return "ko".to_string(),
            // CJK Unified Ideographs (Chinese)
            0x4E00..=0x9FFF => return "zh".to_string(),
            // Bengali, Gurmukhi/Punjabi, Gujarati, Tamil, Telugu, Kannada, Malayalam, Thai
            0x0980..=0x09FF => return "bn".to_string(),
            0x0A00..=0x0A7F => return "pa".to_string(),
            0x0A80..=0x0AFF => return "gu".to_string(),
            0x0B80..=0x0BFF => return "ta".to_string(),
            0x0C00..=0x0C7F => return "te".to_string(),
            0x0C80..=0x0CFF => return "kn".to_string(),
            0x0D00..=0x0D7F => return "ml".to_string(),
            0x0E00..=0x0E7F => return "th".to_string(),
            _ => {}
        }
    }

    "en".to_string()
}

/// Strict allowlist check: returns true only when a video's language matches
/// one of the user's selected languages (e.g. `["en", "hi"]`).
pub fn is_allowed_language(video_lang: &str, selected_languages: &[String]) -> bool {
    if selected_languages.is_empty() {
        return true;
    }
    let normalized = video_lang.split('-').next().unwrap_or(video_lang).trim();
    selected_languages
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(normalized))
}

fn parse_api_video(item: &Value, channel_id: &str, channel_title: &str) -> Option<Video> {
    let video_id = item["id"].as_str()?.to_string();
    let snippet = &item["snippet"];
    let stats = &item["statistics"];
    let title = snippet["title"].as_str()?.to_string();
    let language = detect_video_language(snippet, &title);
    let published_at = snippet["publishedAt"]
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(Utc::now);
    let duration_sec = item["contentDetails"]["duration"]
        .as_str()
        .map(parse_iso8601_duration)
        .unwrap_or(0);
    let views = stats["viewCount"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let likes = stats["likeCount"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok());
    let comments = stats["commentCount"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok());
    let thumbnail_url = snippet["thumbnails"]["medium"]["url"]
        .as_str()
        .or_else(|| snippet["thumbnails"]["high"]["url"].as_str())
        .or_else(|| snippet["thumbnails"]["default"]["url"].as_str())
        .unwrap_or("")
        .to_string();
    let tags = snippet["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_string))
        .collect();
    let url = build_watch_url(&video_id, None)
        .unwrap_or_else(|_| format!("https://www.youtube.com/watch?v={video_id}"));

    Some(Video {
        video_id,
        channel_id: channel_id.to_string(),
        channel_title: channel_title.to_string(),
        title,
        published_at,
        duration_sec,
        is_short: duration_sec > 0 && duration_sec <= 60,
        views,
        likes,
        comments,
        outlier_score: 0.0,
        vph: 0.0,
        engagement_rate: None,
        age_adjusted_flag: false,
        thumbnail_url,
        url,
        tags,
        language,
    })
}

/// Parse an ISO-8601 YouTube duration string (e.g. `PT1H12M30S`) into seconds.
pub fn parse_iso8601_duration(input: &str) -> u32 {
    let mut total = 0u32;
    let mut num = 0u32;
    let trimmed = input.trim().trim_start_matches("PT").trim_start_matches('P');
    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            num = num
                .saturating_mul(10)
                .saturating_add(ch.to_digit(10).unwrap_or(0));
        } else {
            match ch {
                'H' => total = total.saturating_add(num.saturating_mul(3600)),
                'M' => total = total.saturating_add(num.saturating_mul(60)),
                'S' => total = total.saturating_add(num),
                _ => {}
            }
            num = 0;
        }
    }
    total
}

// ---------------------------------------------------------------------------
// 2. Lightweight RSS Fallback (zero API quota)
// ---------------------------------------------------------------------------

pub struct RssFeedSource {
    client: Client,
}

impl RssFeedSource {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("OuTube/0.1")
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { client }
    }
}

impl Default for RssFeedSource {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl YouTubeSource for RssFeedSource {
    async fn fetch_channel_videos(
        &self,
        channel: &Channel,
        max_results: usize,
    ) -> Result<ChannelFetchResult, YouTubeError> {
        let url = format!(
            "https://www.youtube.com/feeds/videos.xml?channel_id={}",
            channel.channel_id.trim()
        );
        let xml = self.client.get(&url).send().await?.text().await?;
        let doc = roxmltree::Document::parse(&xml)?;

        let channel_title = doc
            .descendants()
            .find(|n| n.has_tag_name("title"))
            .and_then(|n| n.text())
            .unwrap_or(&channel.title)
            .to_string();

        let mut videos = Vec::new();
        for entry in doc
            .descendants()
            .filter(|n| n.has_tag_name("entry"))
            .take(max_results)
        {
            let video_id = entry
                .descendants()
                .find(|n| n.has_tag_name("videoId"))
                .and_then(|n| n.text())
                .unwrap_or_default()
                .to_string();
            if video_id.is_empty() {
                continue;
            }
            let title = entry
                .descendants()
                .find(|n| n.has_tag_name("title"))
                .and_then(|n| n.text())
                .unwrap_or("Untitled")
                .to_string();
            let published_at = entry
                .descendants()
                .find(|n| n.has_tag_name("published"))
                .and_then(|n| n.text())
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(Utc::now);
            let views = entry
                .descendants()
                .find(|n| n.has_tag_name("statistics"))
                .and_then(|n| n.attribute("views"))
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let watch_url = build_watch_url(&video_id, None)
                .unwrap_or_else(|_| format!("https://www.youtube.com/watch?v={video_id}"));

            videos.push(Video {
                video_id: video_id.clone(),
                channel_id: channel.channel_id.clone(),
                channel_title: channel_title.clone(),
                title,
                published_at,
                duration_sec: 0,
                is_short: false,
                views,
                likes: None,
                comments: None,
                outlier_score: 0.0,
                vph: 0.0,
                engagement_rate: None,
                age_adjusted_flag: false,
                thumbnail_url: format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"),
                url: watch_url,
                tags: Vec::new(),
                language: "en".to_string(),
            });
        }

        Ok(ChannelFetchResult {
            channel_title,
            channel_handle: channel.handle.clone(),
            subscriber_count: channel.subscriber_count,
            videos,
            etag: None,
            not_modified: false,
            quota_units_used: 0,
        })
    }

    async fn fetch_top_comments(
        &self,
        _video_id: &str,
        _max_results: usize,
    ) -> Result<Vec<String>, YouTubeError> {
        Ok(Vec::new())
    }
}


/// Locate an executable by name on `PATH`.
pub fn find_in_path(binary: &str) -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            let with_exe = dir.join(format!("{binary}.exe"));
            if with_exe.is_file() {
                return Some(with_exe);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso8601_duration_should_parse_hours_minutes_seconds() {
        assert_eq!(parse_iso8601_duration("PT1H2M3S"), 3723);
        assert_eq!(parse_iso8601_duration("PT55S"), 55);
        assert_eq!(parse_iso8601_duration("PT12M"), 720);
    }

    #[test]
    fn uploads_playlist_conversion_should_replace_uc_prefix_only() {
        assert_eq!(
            channel_id_to_uploads_playlist("UCX6OQ3DkcsbYNE6H8uQQuVA"),
            Some("UUX6OQ3DkcsbYNE6H8uQQuVA".to_string())
        );
        assert_eq!(channel_id_to_uploads_playlist("  UCabc123  "), Some("UUabc123".to_string()));
        assert_eq!(channel_id_to_uploads_playlist("PL123456"), None);
        assert_eq!(channel_id_to_uploads_playlist(""), None);
    }

    #[test]
    fn outlier_categories_should_exclude_music_and_news() {
        assert!(!OUTLIER_CATEGORIES.contains(&"10")); // Music
        assert!(!OUTLIER_CATEGORIES.contains(&"25")); // News & Politics
        assert!(OUTLIER_CATEGORIES.contains(&"28")); // Science & Tech
        assert!(OUTLIER_CATEGORIES.contains(&"27")); // Education
    }

    #[test]
    fn discovery_cursors_should_wrap_cleanly() {
        let cat_start = OUTLIER_CATEGORIES.len() - 1;
        assert_eq!((cat_start + 1) % OUTLIER_CATEGORIES.len(), 0);

        let topic_start = DISCOVERY_SEEDS.len() - 1;
        assert_eq!((topic_start + 1) % DISCOVERY_SEEDS.len(), 0);
        assert!(DISCOVERY_SEEDS.len() >= 45);
    }
}
