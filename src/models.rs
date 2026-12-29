use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Primary navigation sections in the left sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavSection {
    #[default]
    Home,
    OutliersFeed,
    Saved,
    Favorites,
    ThumbnailGame,
    OutlierGame,
    TrendingFormats,
    WordAnalyzer,
    Changes,
    MyChannel,
    Trends,
    ExportImport,
    Cleanup,
    Settings,
}

impl NavSection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::OutliersFeed => "All Outliers",
            Self::Saved => "Bookmarks",
            Self::Favorites => "Favorites",
            Self::ThumbnailGame => "Thumbnail Game",
            Self::OutlierGame => "Outlier Game",
            Self::TrendingFormats => "Trending Formats",
            Self::WordAnalyzer => "Word Analyzer",
            Self::Changes => "Thumbnail Winners",
            Self::MyChannel => "My Channel",
            Self::Trends => "Early Breakouts",
            Self::ExportImport => "Export & AI Import",
            Self::Cleanup => "Cleanup & Channels",
            Self::Settings => "Settings",
        }
    }
}

/// Top-level category tabs inside the Settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Api,
    Ai,
    Database,
}

impl SettingsTab {
    pub const ALL: [Self; 4] = [Self::General, Self::Api, Self::Ai, Self::Database];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Api => "API",
            Self::Ai => "AI",
            Self::Database => "Database",
        }
    }
}

/// Content format filter separating Long-form from Shorts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FormatFilter {
    #[default]
    All,
    LongForm,
    Shorts,
}

impl FormatFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::LongForm => "Long-form",
            Self::Shorts => "Shorts",
        }
    }
}

/// Upload age filter window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgeFilter {
    #[default]
    Any,
    LastWeek,
    LastMonth,
    Last3Months,
    Last6Months,
    LastYear,
    Last2Years,
}

impl AgeFilter {
    pub const ALL: [Self; 7] = [
        Self::Any,
        Self::LastWeek,
        Self::LastMonth,
        Self::Last3Months,
        Self::Last6Months,
        Self::LastYear,
        Self::Last2Years,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "All time",
            Self::LastWeek => "Last week",
            Self::LastMonth => "Last month",
            Self::Last3Months => "Last 3 months",
            Self::Last6Months => "Last 6 months",
            Self::LastYear => "Last year",
            Self::Last2Years => "Last 2 years",
        }
    }

    pub fn max_hours(self) -> Option<f64> {
        match self {
            Self::Any => None,
            Self::LastWeek => Some(24.0 * 7.0),
            Self::LastMonth => Some(24.0 * 30.0),
            Self::Last3Months => Some(24.0 * 90.0),
            Self::Last6Months => Some(24.0 * 180.0),
            Self::LastYear => Some(24.0 * 365.0),
            Self::Last2Years => Some(24.0 * 730.0),
        }
    }
}

/// Duration filter buckets matching the Filters & Views reference panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DurationFilter {
    #[default]
    Any,
    Under1m,
    From1To10m,
    From10To30m,
    Over30m,
}

impl DurationFilter {
    pub const ALL: [Self; 5] = [
        Self::Any,
        Self::Under1m,
        Self::From1To10m,
        Self::From10To30m,
        Self::Over30m,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any",
            Self::Under1m => "< 1m",
            Self::From1To10m => "1–10m",
            Self::From10To30m => "10–30m",
            Self::Over30m => "30m+",
        }
    }

    pub fn matches(self, duration_sec: u32) -> bool {
        match self {
            Self::Any => true,
            Self::Under1m => duration_sec > 0 && duration_sec < 60,
            Self::From1To10m => (60..600).contains(&duration_sec),
            Self::From10To30m => (600..1800).contains(&duration_sec),
            Self::Over30m => duration_sec >= 1800,
        }
    }
}

/// Common YouTube search languages selectable by the user.
pub const AVAILABLE_LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("hi", "Hindi"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("ja", "Japanese"),
    ("pt", "Portuguese"),
    ("ar", "Arabic"),
    ("ko", "Korean"),
    ("ru", "Russian"),
];

pub fn default_selected_languages() -> Vec<String> {
    vec!["en".to_string(), "hi".to_string()]
}

pub fn default_video_language() -> String {
    "en".to_string()
}

/// Sort column for the Outliers Feed table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortField {
    #[default]
    OutlierScore,
    Vph,
    Views,
    PublishedAt,
    Channel,
    Language,
}

impl SortField {
    pub const ALL: [Self; 6] = [
        Self::OutlierScore,
        Self::Vph,
        Self::Views,
        Self::PublishedAt,
        Self::Channel,
        Self::Language,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::OutlierScore => "Outlier Score",
            Self::Vph => "VPH",
            Self::Views => "Views",
            Self::PublishedAt => "Published",
            Self::Channel => "Channel",
            Self::Language => "Language",
        }
    }
}

/// Maximum range constants for 2-way Filters & Views sliders.
pub const FILTER_MAX_OUTLIER: f64 = 500.0;
pub const FILTER_MAX_VIEWS: u64 = 1_000_000_000;
pub const FILTER_MAX_SUBS: u64 = 250_000_000;
pub const FILTER_MAX_DURATION_SEC: u32 = 7 * 3600; // 07:00:00

/// Active filters applied to the feed table.
#[derive(Debug, Clone)]
pub struct FeedFilter {
    pub query: String,
    pub min_outlier_score: f64,
    pub max_outlier_score: f64,
    pub min_views: u64,
    pub max_views: u64,
    pub min_subs: u64,
    pub max_subs: u64,
    pub min_duration_sec: u32,
    pub max_duration_sec: u32,
    pub duration: DurationFilter,
    pub format: FormatFilter,
    pub age: AgeFilter,
    pub sort: SortField,
    pub sort_asc: bool,
    pub thumbnails_only: bool,
    pub column_override: Option<usize>,
}

impl Default for FeedFilter {
    fn default() -> Self {
        Self {
            query: String::new(),
            min_outlier_score: 0.0,
            max_outlier_score: FILTER_MAX_OUTLIER,
            min_views: 0,
            max_views: FILTER_MAX_VIEWS,
            min_subs: 0,
            max_subs: FILTER_MAX_SUBS,
            min_duration_sec: 0,
            max_duration_sec: FILTER_MAX_DURATION_SEC,
            duration: DurationFilter::Any,
            format: FormatFilter::All,
            age: AgeFilter::Any,
            sort: SortField::OutlierScore,
            sort_asc: false,
            thumbnails_only: false,
            column_override: None,
        }
    }
}

/// Recorded title change event for A/B winner tracking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TitleChangeRecord {
    pub id: i64,
    pub video_id: String,
    pub channel_title: String,
    pub old_title: String,
    pub new_title: String,
    pub views_at_change: u64,
    pub changed_at: DateTime<Utc>,
}

/// A tracked YouTube channel with separate baselines for Long-form and Shorts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub channel_id: String,
    pub title: String,
    pub handle: String,
    pub median_long_views: f64,
    pub median_short_views: f64,
    pub early_vph_median: f64,
    pub last_synced_at: Option<DateTime<Utc>>,
    pub etag: Option<String>,
    pub notes: String,
    #[serde(default)]
    pub subscriber_count: Option<u64>,
}

/// A YouTube video with precomputed analytics fields.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Video {
    pub video_id: String,
    pub channel_id: String,
    pub channel_title: String,
    pub title: String,
    pub published_at: DateTime<Utc>,
    pub duration_sec: u32,
    pub is_short: bool,
    pub views: u64,
    pub likes: Option<u64>,
    pub comments: Option<u64>,
    pub outlier_score: f64,
    pub vph: f64,
    pub engagement_rate: Option<f64>,
    pub age_adjusted_flag: bool,
    pub thumbnail_url: String,
    pub url: String,
    pub tags: Vec<String>,
    #[serde(default = "default_video_language")]
    pub language: String,
}

/// A point-in-time snapshot of a video's metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSnapshot {
    pub id: i64,
    pub video_id: String,
    pub captured_at: DateTime<Utc>,
    pub views: u64,
    pub likes: Option<u64>,
    pub comments: Option<u64>,
}

/// Built-in one-click AI analysis modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnalysisType {
    OutlierBreakdown,
    DerivativeIdeas,
    CommentSentiment,
}

impl AnalysisType {
    pub const ALL: [Self; 3] = [
        Self::OutlierBreakdown,
        Self::DerivativeIdeas,
        Self::CommentSentiment,
    ];

    pub fn as_db_key(self) -> &'static str {
        match self {
            Self::OutlierBreakdown => "outlier_breakdown",
            Self::DerivativeIdeas => "derivative_ideas",
            Self::CommentSentiment => "comment_sentiment",
        }
    }

    pub fn from_db_key(value: &str) -> Option<Self> {
        match value {
            "outlier_breakdown" => Some(Self::OutlierBreakdown),
            "derivative_ideas" => Some(Self::DerivativeIdeas),
            "comment_sentiment" => Some(Self::CommentSentiment),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OutlierBreakdown => "Outlier Breakdown",
            Self::DerivativeIdeas => "Derivative Ideas",
            Self::CommentSentiment => "Comment Sentiment",
        }
    }
}

/// Cached AI response keyed by (video_id, analysis_type, prompt_version, model).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiAnalysis {
    pub id: i64,
    pub video_id: String,
    pub video_title: String,
    pub analysis_type: AnalysisType,
    pub model: String,
    pub prompt_version: String,
    pub output_md: String,
    pub created_at: DateTime<Utc>,
}

/// Named group of tracked channels.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Watchlist {
    pub id: i64,
    pub name: String,
    pub channel_ids: Vec<String>,
}

fn default_scrape_quota_percent() -> u8 {
    25
}

/// Structured trending format discovered automatically by AI from real DB videos.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiDiscoveredFormat {
    pub pattern: String,
    #[serde(default)]
    pub why_it_works: String,
    #[serde(default)]
    pub video_ids: Vec<String>,
}

/// User-configurable application settings stored in the `settings` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub youtube_api_key: String,
    pub ai_base_url: String,
    pub ai_model: String,
    pub ai_api_key: String,
    pub ai_temperature: f32,
    pub target_niche: String,
    pub baseline_window_n: usize,
    pub short_duration_threshold_sec: u32,
    pub snapshot_retention_days: u32,
    pub api_quota_used_today: u32,
    /// Pacific-time (`YYYY-MM-DD`) date when `api_quota_used_today` was last recorded.
    /// YouTube Data API v3 resets daily quota at midnight Pacific Time.
    #[serde(default)]
    pub api_quota_date: String,
    #[serde(default = "default_scrape_quota_percent")]
    pub scrape_quota_percent: u8,
    #[serde(default = "default_selected_languages")]
    pub selected_languages: Vec<String>,
    #[serde(default)]
    pub favorite_channel_ids: Vec<String>,
    #[serde(default)]
    pub saved_video_ids: Vec<String>,
    #[serde(default)]
    pub my_channel_id: String,
    #[serde(default = "default_local_ai_base_url")]
    pub local_ai_base_url: String,
    #[serde(default = "default_local_ai_model")]
    pub local_ai_model: String,
    /// Latest automatically generated AI Trend & Channel Radar report (zero user input).
    #[serde(default)]
    pub auto_trend_report: String,
    /// Structured AI-discovered trending formats mapped to real DB `video_id`s.
    #[serde(default)]
    pub auto_trend_formats: Vec<AiDiscoveredFormat>,
    #[serde(default)]
    pub auto_trend_updated_at: String,
    /// When enabled (default ON), Windows Task Scheduler runs `OuTube.exe --auto-scrape-reset`
    /// 30 minutes before the daily YouTube API quota reset so unused quota is never wasted.
    #[serde(default = "default_true")]
    pub auto_scrape_before_reset: bool,
    /// Master switch to enable or completely disable all AI features (default ON).
    #[serde(default = "default_true")]
    pub ai_enabled: bool,
    /// Persistent rotation cursor for sub-niche & format search seeds.
    #[serde(default)]
    pub scrape_topic_cursor: usize,
    /// Persistent rotation cursor for `chart=mostPopular` outlier categories.
    #[serde(default)]
    pub scrape_category_cursor: usize,
    /// Auto-rotation interval for the Home randomized outliers feed (3, 6, 12, or 24 hours).
    #[serde(default = "default_home_rotation_hours")]
    pub home_rotation_hours: u32,
    /// User-triggered shuffle seed for the Home randomized outliers feed.
    #[serde(default)]
    pub home_shuffle_seed: u64,
}

fn default_home_rotation_hours() -> u32 {
    6
}

/// Which mini-game is being configured, played, or viewed in history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameKind {
    Thumbnail,
    Outlier,
}

impl GameKind {
    pub fn as_db_key(self) -> &'static str {
        match self {
            Self::Thumbnail => "thumbnail",
            Self::Outlier => "outlier",
        }
    }

    pub fn from_db_key(raw: &str) -> Option<Self> {
        match raw {
            "thumbnail" => Some(Self::Thumbnail),
            "outlier" => Some(Self::Outlier),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Thumbnail => "Thumbnail Game",
            Self::Outlier => "Outlier Game",
        }
    }
}

/// Preset or custom difficulty mode for Thumbnail & Outlier games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GameMode {
    #[default]
    Practice,
    Difficult,
    Custom,
}

impl GameMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Practice => "Practice",
            Self::Difficult => "Difficult",
            Self::Custom => "Custom",
        }
    }
}

/// Rule configuration for a single game session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameConfig {
    pub mode: GameMode,
    /// Seconds per round (`None` = no time limit).
    pub time_limit_sec: Option<u32>,
    /// Total rounds (`None` = unlimited).
    pub round_limit: Option<usize>,
    /// Starting lives (`None` = no lives limit).
    pub lives: Option<u32>,
}

impl GameConfig {
    pub fn practice() -> Self {
        Self {
            mode: GameMode::Practice,
            time_limit_sec: None,
            round_limit: None,
            lives: None,
        }
    }

    pub fn difficult() -> Self {
        Self {
            mode: GameMode::Difficult,
            time_limit_sec: Some(30),
            round_limit: None,
            lives: Some(3),
        }
    }
}

impl Default for GameConfig {
    fn default() -> Self {
        Self::practice()
    }
}

/// Saved snapshot of one played round for history inspection and replay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameRoundRecord {
    pub round_index: usize,
    pub video_ids: Vec<String>,
    pub correct_index: usize,
    pub chosen_index: Option<usize>,
    pub timed_out: bool,
    pub channel_title: String,
}

/// Persisted game session record (up to 50 kept per `GameKind`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameHistoryEntry {
    pub id: i64,
    pub kind: GameKind,
    pub config: GameConfig,
    pub score: usize,
    pub correct_count: usize,
    pub total_rounds: usize,
    pub best_streak: usize,
    pub played_at: DateTime<Utc>,
    pub replay_of_id: Option<i64>,
    pub previous_score: Option<usize>,
    pub rounds: Vec<GameRoundRecord>,
}

/// In-memory state of an active game session.
#[derive(Debug, Clone)]
pub struct ActiveGameState {
    pub kind: GameKind,
    pub config: GameConfig,
    pub current_video_ids: Vec<String>,
    pub current_correct_index: usize,
    pub current_chosen_index: Option<usize>,
    pub current_timed_out: bool,
    pub current_channel_title: String,
    pub seconds_left: Option<u32>,
    pub score: usize,
    pub correct_count: usize,
    pub current_streak: usize,
    pub best_streak: usize,
    pub lives_left: Option<u32>,
    pub rounds_played: Vec<GameRoundRecord>,
    pub finished: bool,
    /// If replaying a saved history entry, holds the exact queued rounds.
    pub replay_queue: Option<Vec<Vec<String>>>,
    pub replay_of_id: Option<i64>,
    pub previous_score: Option<usize>,
    pub seen_pairs: Vec<String>,
    /// Incremented on every new round/end so stale timer tasks exit immediately.
    pub timer_seq: u64,
}

fn default_true() -> bool {
    true
}

fn default_local_ai_base_url() -> String {
    "http://localhost:11434/v1".to_string()
}

fn default_local_ai_model() -> String {
    "llama3.2".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            youtube_api_key: String::new(),
            ai_base_url: "http://localhost:20128/v1".to_string(),
            ai_model: String::new(),
            ai_api_key: String::new(),
            ai_temperature: 0.4,
            target_niche: String::new(),
            baseline_window_n: 20,
            short_duration_threshold_sec: 60,
            snapshot_retention_days: 90,
            api_quota_used_today: 0,
            api_quota_date: current_quota_pt_date(Utc::now()),
            scrape_quota_percent: default_scrape_quota_percent(),
            selected_languages: default_selected_languages(),
            favorite_channel_ids: Vec::new(),
            saved_video_ids: Vec::new(),
            my_channel_id: String::new(),
            local_ai_base_url: default_local_ai_base_url(),
            local_ai_model: default_local_ai_model(),
            auto_trend_report: String::new(),
            auto_trend_formats: Vec::new(),
            auto_trend_updated_at: String::new(),
            auto_scrape_before_reset: true,
            ai_enabled: true,
            scrape_topic_cursor: 0,
            scrape_category_cursor: 0,
            home_rotation_hours: default_home_rotation_hours(),
            home_shuffle_seed: 0,
        }
    }
}

/// Check whether `haystack` contains `phrase` as a whole word/phrase
/// (case-insensitive, bounded by non-alphanumeric characters or string edges).
pub fn contains_whole_phrase(haystack: &str, phrase: &str) -> bool {
    let p = phrase.trim().to_lowercase();
    if p.is_empty() {
        return true;
    }
    let h = haystack.to_lowercase();
    for (start, matched) in h.match_indices(&p) {
        let end = start + matched.len();
        let before_ok = h[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after_ok = h[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

/// Exact whole-word/phrase search matcher (never uses fuzzy search).
/// Supports `-exclude`, `term1 OR term2`, and optional `"quotes"` — every term
/// is always matched strictly on word boundaries (case-insensitive).
pub fn matches_exact_search_query(title: &str, channel: &str, query: &str) -> bool {
    matches_search_query_impl(title, channel, query, true)
}

/// Advanced local search matcher supporting:
/// - `"exact word or phrase"` -> strict whole-word/phrase match (no fuzzy fallback)
/// - `-term` or `-"phrase"`  -> exclude matching videos
/// - `term1 OR term2`         -> match either side
/// - space-separated terms    -> all positive terms must match (unquoted uses fuzzy match)
pub fn matches_search_query(title: &str, channel: &str, query: &str) -> bool {
    matches_search_query_impl(title, channel, query, false)
}

fn matches_search_query_impl(
    title: &str,
    channel: &str,
    query: &str,
    force_exact: bool,
) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }

    // Parse OR-separated groups (only uppercase `OR` surrounded by spaces acts as operator).
    let or_groups: Vec<&str> = q.split(" OR ").map(str::trim).filter(|g| !g.is_empty()).collect();
    if or_groups.is_empty() {
        return true;
    }

    or_groups.iter().any(|group| {
        let mut chars = group.chars().peekable();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() {
                chars.next();
                continue;
            }
            let negated = if c == '-' {
                chars.next();
                true
            } else {
                false
            };
            let is_quoted = matches!(chars.peek(), Some('"'));
            let term: String = if is_quoted {
                chars.next(); // consume opening "
                let mut buf = String::new();
                while let Some(ch) = chars.next() {
                    if ch == '"' {
                        break;
                    }
                    buf.push(ch);
                }
                buf
            } else {
                let mut buf = String::new();
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() {
                        break;
                    }
                    buf.push(ch);
                    chars.next();
                }
                buf
            };
            let term = term.trim();
            if term.is_empty() {
                continue;
            }
            let matched = if force_exact || is_quoted {
                contains_whole_phrase(title, term) || contains_whole_phrase(channel, term)
            } else {
                fuzzy_matches(title, term) || fuzzy_matches(channel, term)
            };
            if negated && matched {
                return false;
            }
            if !negated && !matched {
                return false;
            }
        }
        true
    })
}

/// Lightweight fuzzy matcher so local feed filtering tolerates typos and
/// partial word queries (e.g. `"mr best"` matches `"MrBeast"`).
pub fn fuzzy_matches(haystack: &str, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    let h = haystack.to_ascii_lowercase();
    if h.contains(&q) {
        return true;
    }
    // Check collapsed whitespace match (e.g. "mr beast" -> "mrbeast")
    let h_compact: String = h.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let q_compact: String = q.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if !q_compact.is_empty() && h_compact.contains(&q_compact) {
        return true;
    }
    // Every query token must closely match at least one word in haystack (edit distance <= 1..2).
    let words: Vec<&str> = h
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    q.split_whitespace().all(|token| {
        let max_dist = if token.len() <= 4 { 1 } else { 2 };
        words.iter().any(|word| {
            word.contains(token) || edit_distance_bounded(word, token, max_dist) <= max_dist
        })
    })
}

fn edit_distance_bounded(a: &str, b: &str, max_dist: usize) -> usize {
    if a.len().abs_diff(b.len()) > max_dist {
        return max_dist + 1;
    }
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    let mut prev: Vec<usize> = (0..=b_bytes.len()).collect();
    let mut curr = vec![0usize; b_bytes.len() + 1];

    for (i, &ac) in a_bytes.iter().enumerate() {
        curr[0] = i + 1;
        let mut row_min = curr[0];
        for (j, &bc) in b_bytes.iter().enumerate() {
            let cost = usize::from(ac != bc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
            row_min = row_min.min(curr[j + 1]);
        }
        if row_min > max_dist {
            return max_dist + 1;
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_bytes.len()]
}

/// Format large view counts cleanly for tabular monospace display.
pub fn format_compact_count(count: u64) -> String {
    if count >= 1_000_000 {
        format!("{:.1}M", count as f64 / 1_000_000.0)
    } else if count >= 1_000 {
        format!("{:.1}K", count as f64 / 1_000.0)
    } else {
        count.to_string()
    }
}

/// Format velocity (views per hour) compactly.
pub fn format_vph(vph: f64) -> String {
    if vph >= 100_000.0 {
        format!("{:.0}K/h", vph / 1_000.0)
    } else if vph >= 1_000.0 {
        format!("{:.1}K/h", vph / 1_000.0)
    } else {
        format!("{:.0}/h", vph.max(0.0))
    }
}

/// Format duration in seconds as `MM:SS` or `H:MM:SS`.
pub fn format_duration(seconds: u32) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    let s = seconds % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Format relative upload age concisely (e.g. `14h`, `3d`, `2w`, `4mo`).
pub fn format_age(published_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let hours = (now - published_at).num_hours().max(0);
    if hours < 1 {
        let mins = (now - published_at).num_minutes().max(1);
        format!("{mins}m")
    } else if hours < 48 {
        format!("{hours}h")
    } else if hours < 24 * 14 {
        format!("{}d", hours / 24)
    } else if hours < 24 * 60 {
        format!("{}w", hours / (24 * 7))
    } else {
        format!("{}mo", hours / (24 * 30))
    }
}

/// Format a byte count cleanly in KB, MB, or GB for database size displays.
pub fn format_db_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{} KB", (bytes / 1024).max(if bytes > 0 { 1 } else { 0 }))
    }
}

/// Compute `23:30` Pacific Time (30 min before the YouTube Data API daily quota
/// reset at midnight PT) converted into `target_offset` as `"HH:MM"`.
pub fn pre_reset_hh_mm_in_offset(now_utc: DateTime<Utc>, target_offset: chrono::FixedOffset) -> String {
    use chrono::{Datelike, FixedOffset, NaiveTime, TimeZone};
    let month = now_utc.month();
    let pt_offset_hours = if (4..=10).contains(&month) { -7 } else { -8 };
    let pt = FixedOffset::east_opt(pt_offset_hours * 3600).expect("valid PT offset");
    let pt_date = now_utc.with_timezone(&pt).date_naive();
    let t = NaiveTime::from_hms_opt(23, 30, 0).expect("valid 23:30");
    let utc_dt = pt
        .from_local_datetime(&pt_date.and_time(t))
        .earliest()
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or(now_utc);
    utc_dt.with_timezone(&target_offset).format("%H:%M").to_string()
}

/// Returns the current YouTube API quota day in Pacific Time (`YYYY-MM-DD`).
///
/// YouTube Data API v3 resets daily quota at midnight Pacific Time. We use
/// UTC-8 (PST) as a conservative offset during winter months and UTC-7 (PDT)
/// from April through October so the reset always clears cleanly on the new PT day.
pub fn current_quota_pt_date(now: DateTime<Utc>) -> String {
    use chrono::{Datelike, FixedOffset};
    let month = now.month();
    let offset_hours = if (4..=10).contains(&month) { -7 } else { -8 };
    let pt = FixedOffset::east_opt(offset_hours * 3600).expect("valid PT offset");
    now.with_timezone(&pt).format("%Y-%m-%d").to_string()
}

/// Returns a compact human-readable countdown until YouTube Data API v3 daily
/// quota resets at the next midnight Pacific Time (e.g. `"Resets in 5h 23m"`).
pub fn quota_reset_countdown(now: DateTime<Utc>) -> String {
    use chrono::{Datelike, FixedOffset, NaiveTime, TimeZone};
    let month = now.month();
    let offset_hours = if (4..=10).contains(&month) { -7 } else { -8 };
    let pt = FixedOffset::east_opt(offset_hours * 3600).expect("valid PT offset");
    let now_pt = now.with_timezone(&pt);
    let Some(next_date) = now_pt.date_naive().succ_opt() else {
        return "Resets at midnight PT".to_string();
    };
    let midnight = NaiveTime::from_hms_opt(0, 0, 0).expect("valid midnight");
    let next_reset = pt
        .from_local_datetime(&next_date.and_time(midnight))
        .earliest()
        .map(|dt| dt.with_timezone(&Utc));
    let Some(next_reset) = next_reset else {
        return "Resets at midnight PT".to_string();
    };
    let secs = (next_reset - now).num_seconds().max(0);
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    if hours > 0 {
        format!("Resets in {hours}h {mins:02}m")
    } else if mins > 0 {
        format!("Resets in {mins}m")
    } else {
        "Resets in <1m".to_string()
    }
}

impl AppSettings {
    /// Reset `api_quota_used_today` to `0` if the Pacific Time quota date has rolled over.
    /// Returns `true` if settings were mutated and should be persisted to SQLite.
    pub fn ensure_quota_fresh(&mut self, now: DateTime<Utc>) -> bool {
        let today_pt = current_quota_pt_date(now);
        if self.api_quota_date != today_pt {
            let had_old_date = !self.api_quota_date.is_empty();
            let had_consumed = self.api_quota_used_today > 0;
            self.api_quota_date = today_pt;
            // If upgrading from a version without `api_quota_date` or rolling over to a new day,
            // clear the stale quota so yesterday's exhausted quota never blocks today!
            if had_old_date || had_consumed {
                self.api_quota_used_today = 0;
            }
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn quota_should_reset_on_new_pacific_time_day() {
        let yesterday = Utc.with_ymd_and_hms(2026, 12, 25, 18, 0, 0).unwrap();
        let today = Utc.with_ymd_and_hms(2026, 12, 26, 10, 0, 0).unwrap();

        let mut settings = AppSettings {
            api_quota_used_today: 10_000,
            api_quota_date: current_quota_pt_date(yesterday),
            ..AppSettings::default()
        };

        assert!(settings.ensure_quota_fresh(today));
        assert_eq!(settings.api_quota_used_today, 0);
        assert_eq!(settings.api_quota_date, current_quota_pt_date(today));

        // Same day should NOT reset again
        settings.api_quota_used_today = 420;
        assert!(!settings.ensure_quota_fresh(today));
        assert_eq!(settings.api_quota_used_today, 420);
    }

    #[test]
    fn quota_reset_countdown_should_format_remaining_time_until_midnight_pt() {
        // 2026-12-27 02:30 UTC is 2026-12-26 18:30 PST (UTC-8) -> 5h 30m until midnight PT.
        let sample = Utc.with_ymd_and_hms(2026, 12, 27, 2, 30, 0).unwrap();
        assert_eq!(quota_reset_countdown(sample), "Resets in 5h 30m");

        // 2026-12-27 07:18 UTC is 2026-12-26 23:18 PST -> 42m until midnight PT.
        let soon = Utc.with_ymd_and_hms(2026, 12, 27, 7, 18, 0).unwrap();
        assert_eq!(quota_reset_countdown(soon), "Resets in 42m");
    }

    #[test]
    fn format_db_size_should_render_kb_mb_and_gb() {
        assert_eq!(format_db_size(420 * 1024), "420 KB");
        assert_eq!(format_db_size(18 * 1024 * 1024 + 400 * 1024), "18.4 MB");
        assert_eq!(format_db_size(2 * 1024 * 1024 * 1024), "2.00 GB");
    }

    #[test]
    fn pre_reset_hh_mm_should_convert_2330_pt_to_target_timezone() {
        let ist = chrono::FixedOffset::east_opt(5 * 3600 + 30 * 60).unwrap();
        // Winter (PST = UTC-8): 23:30 PST = 07:30 UTC = 13:00 IST (NOT 23:30 IST!)
        let winter = Utc.with_ymd_and_hms(2026, 12, 27, 12, 0, 0).unwrap();
        assert_eq!(pre_reset_hh_mm_in_offset(winter, ist), "13:00");

        // Summer (PDT = UTC-7): 23:30 PDT = 06:30 UTC = 12:00 IST
        let summer = Utc.with_ymd_and_hms(2026, 7, 15, 12, 0, 0).unwrap();
        assert_eq!(pre_reset_hh_mm_in_offset(summer, ist), "12:00");
    }

    #[test]
    fn matches_search_query_should_support_quotes_exclusion_and_or() {
        // Exact quoted word requires whole-word match (no fuzzy fallback, no substring match)
        assert!(matches_search_query("I built a Rust compiler", "Dev", "\"rust\""));
        assert!(!matches_search_query("Trust the process", "Dev", "\"rust\""));
        assert!(!matches_search_query("Best cooking video", "Chef", "\"python\""));

        // Exact quoted phrase
        assert!(matches_search_query("Survive 100 Days Trapped", "MrBeast", "\"100 days\""));
        assert!(!matches_search_query("Survive 1000 Days Trapped", "MrBeast", "\"100 days\""));

        // Exclusion operator
        assert!(matches_search_query("Rust async guide", "Dev", "rust -beginner"));
        assert!(!matches_search_query("Rust beginner guide", "Dev", "rust -beginner"));

        // OR operator
        assert!(matches_search_query("Python AI agents", "Dev", "\"rust\" OR \"python\""));
        assert!(!matches_search_query("Cooking pasta", "Chef", "\"rust\" OR \"python\""));

        // Exact-only mode (used by Word Analyzer) never falls back to fuzzy/substring match
        assert!(matches_exact_search_query("I built a Rust compiler", "Dev", "rust"));
        assert!(!matches_exact_search_query("Trust the process", "Dev", "rust"));
        // Multiple unquoted words match individually anywhere in the title, all required
        assert!(matches_exact_search_query(
            "I survived 100 crazy days",
            "",
            "100 days"
        ));
        assert!(!matches_exact_search_query(
            "I survived 1000 days",
            "",
            "100 days"
        ));
        assert!(!matches_exact_search_query(
            "100 holidays to remember",
            "",
            "100 days"
        ));
        assert!(matches_exact_search_query(
            "The most difficult thing is a challenge",
            "",
            "difficult challenge"
        ));
        assert!(!matches_exact_search_query(
            "The most difficult thing ever",
            "",
            "difficult challenge"
        ));
        // Unicode word boundary safety
        assert!(matches_exact_search_query("Café review", "", "café"));
        assert!(!matches_exact_search_query("Cafés review", "", "café"));
    }
}
