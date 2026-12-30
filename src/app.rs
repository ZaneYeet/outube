use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use gpui_kit::{
    AppContext as _, ClipboardItem, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
    component::{
        Sizable as _, VirtualListScrollHandle, WindowExt as _,
        button::ButtonVariants as _,
        input::{InputEvent, InputState},
        notification::Notification,
    },
};
use tokio::runtime::Runtime;

use crate::ai::{AnalysisRequest, OpenAiCompatProvider, PROMPT_VERSION};
use crate::analytics::recompute_channel_metrics;
use crate::db::{DEFAULT_DB_FILENAME, Database};
use crate::models::{
    ActiveGameState, AiAnalysis, AnalysisType, AppSettings, Channel, FeedFilter, FormatFilter,
    GameConfig, GameHistoryEntry, GameKind, GameMode, GameRoundRecord, NavSection, SettingsTab,
    SortField, TitleChangeRecord, Video, VideoSnapshot, matches_search_query,
};
use crate::security::{open_official_youtube_url, validate_official_youtube_url};
use crate::theme::palette;
use crate::ui::{
    feed::{render_feed_view, render_filters_dialog},
    games::render_game_view,
    home::render_home_view,
    onboarding::render_onboarding_screen,
    sidebar::render_sidebar,
    views::{
        render_changes_view, render_cleanup_view, render_export_import_view,
        render_favorites_view, render_my_channel_view, render_saved_view, render_settings_view,
        render_trending_formats_view, render_trends_view,
    },
    word_analyzer::render_word_analyzer_view,
};
use crate::youtube::{RssFeedSource, YouTubeDataApiSource, YouTubeSource};

/// Snapshot of every input that affects the filtered & sorted feed ordering.
#[derive(Clone, PartialEq)]
struct FilterCacheKey {
    query: String,
    min_outlier_bits: u64,
    max_outlier_bits: u64,
    min_views: u64,
    max_views: u64,
    min_duration_sec: u32,
    max_duration_sec: u32,
    duration: crate::models::DurationFilter,
    format: FormatFilter,
    age: crate::models::AgeFilter,
    sort: SortField,
    sort_asc: bool,
    favorites_only: bool,
    active_channel_id: Option<String>,
    active_language: Option<String>,
    /// Invalidated every 60 seconds when an age filter is active.
    age_bucket_minute: i64,
}

/// Cached local format clusters and `video_id -> index` map for the Trending
/// Formats page. Rebuilt only when `videos_version` changes so hovering cards,
/// scrolling, and animating the sidebar do zero tokenization or sorting.
#[derive(Default)]
pub struct FormatClusterCache {
    pub videos_version: u64,
    pub video_index: HashMap<String, usize>,
    /// `(label, sorted_video_indices, avg_outlier_score, total_views)`
    pub local_clusters: Vec<(&'static str, Vec<usize>, f64, u64)>,
}

/// Root GPUI Kit view for YT Outlier Radar.
pub struct OutlierRadarApp {
    pub db: Database,
    pub db_size_bytes: u64,
    pub settings: AppSettings,
    pub runtime: Arc<Runtime>,

    pub active_section: NavSection,
    pub active_settings_tab: SettingsTab,
    pub collapsed_sidebar_groups: Vec<String>,
    pub filter: FeedFilter,
    pub favorites_only: bool,
    pub active_channel_filter: Option<(String, String)>,
    pub active_language_filter: Option<String>,
    pub visible_card_count: usize,
    pub show_scrape_dialog: bool,
    pub show_filters_panel: bool,
    pub lang_dropdown_open: bool,
    pub open_menu_video_id: Option<String>,
    pub menu_hover_seq: u64,
    pub hovered_format_title_key: Option<String>,
    pub format_title_hover_seq: u64,
    pub editing_video: bool,
    pub show_onboarding: bool,
    pub onboarding_step: usize,

    pub channels: Vec<Channel>,
    pub videos: Vec<Video>,
    pub channel_index: HashMap<String, usize>,
    pub saved_video_set: HashSet<String>,
    pub favorite_channel_set: HashSet<String>,
    pub cached_filtered_indices: Vec<usize>,
    pub cached_high_signal_count: usize,
    videos_version: u64,
    cached_videos_version: u64,
    cached_filter_key: Option<FilterCacheKey>,
    pub format_cache: FormatClusterCache,
    pub home_format_filter: FormatFilter,
    pub cached_home_indices: Vec<usize>,
    home_cache_version: u64,
    home_cache_bucket: i64,
    home_cache_seed: u64,
    home_cache_format: FormatFilter,
    pub home_scroll_handle: VirtualListScrollHandle,
    pub home_scrolled_down: bool,
    pub thumbnail_game_config: GameConfig,
    pub outlier_game_config: GameConfig,
    pub thumbnail_game_history: Vec<GameHistoryEntry>,
    pub outlier_game_history: Vec<GameHistoryEntry>,
    pub active_game: Option<ActiveGameState>,
    pub inspecting_game_history_id: Option<i64>,
    pub title_changes: Vec<TitleChangeRecord>,
    pub all_analyses: Vec<AiAnalysis>,
    pub thumb_paths: HashMap<String, PathBuf>,
    pub avatar_paths: HashMap<String, PathBuf>,
    /// Thumbnail `video_id`s currently being downloaded so visible-first
    /// prefetch never spawns duplicate requests for the same image.
    pub in_flight_thumbs: HashSet<String>,
    /// Thumbnail `video_id`s that failed all fallback URLs in this session so
    /// virtual scrolling never enters an infinite download-retry storm.
    pub failed_thumbs: HashSet<String>,

    pub selected_video_id: Option<String>,
    pub selected_snapshots: Vec<VideoSnapshot>,
    pub selected_analyses: Vec<AiAnalysis>,
    pub selected_analysis_type: AnalysisType,

    pub is_syncing: bool,
    pub is_fetching_more: bool,
    pub sync_progress: f32,
    pub sync_eta_secs: Option<u64>,
    pub sync_loaded_count: usize,
    pub sync_updated_count: usize,
    pub sync_started_at: Option<std::time::Instant>,
    pub scrape_phase: String,
    pub scrape_error: Option<String>,
    pub cancel_scrape: bool,
    pub scrape_cancel_token: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub is_analyzing: bool,
    pub is_running_auto_radar: bool,
    pub auto_radar_attempt: u8,
    pub auto_radar_error: Option<String>,
    pub is_validating_yt_key: bool,
    pub yt_key_status: Option<Result<String, String>>,
    pub is_checking_quota: bool,
    pub is_validating_ai_key: bool,
    pub ai_key_status: Option<Result<String, String>>,
    pub available_ai_models: Vec<String>,
    pub ai_model_dropdown_open: bool,
    pub sidebar_expanded: bool,
    pub sidebar_hover_seq: u64,
    pub feed_scroll_handle: VirtualListScrollHandle,
    pub feed_scrolled_down: bool,

    pub search_input: Entity<InputState>,
    pub add_channel_input: Entity<InputState>,
    pub yt_api_key_input: Entity<InputState>,
    pub my_channel_input: Entity<InputState>,
    pub ai_base_url_input: Entity<InputState>,
    pub ai_model_input: Entity<InputState>,
    pub ai_api_key_input: Entity<InputState>,
    pub local_ai_base_url_input: Entity<InputState>,
    pub local_ai_model_input: Entity<InputState>,
    pub import_formats_input: Entity<InputState>,
    pub edit_video_title_input: Entity<InputState>,
    pub edit_video_lang_input: Entity<InputState>,
    pub video_notes: HashMap<String, String>,
    pub editing_note_video_id: Option<String>,
    pub note_input: Entity<InputState>,
    pub word_analyzer_input: Entity<InputState>,
    pub word_analyzer_query: String,
    pub word_analyzer_report: crate::analytics::WordAnalysisReport,
    pub word_comparisons: Vec<crate::analytics::WordAnalysisReport>,

    _subscriptions: Vec<Subscription>,
}

impl OutlierRadarApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .enable_all()
                .build()
                .expect("failed to initialize tokio runtime"),
        );

        let db_path = Database::resolved_path();
        crate::logger::info(format!("Opening DB: {}", db_path.display()));
        let mut db = Database::open(db_path).expect("failed to open SQLite DB");
        let _ = db.seed_demo_data_if_empty();
        let mut settings = db.load_settings().unwrap_or_default();
        if settings.ensure_quota_fresh(Utc::now()) {
            let _ = db.save_settings(&settings);
        }
        let channels = db.list_channels().unwrap_or_default();
        let total_db_videos = db.count_videos().unwrap_or(0);
        // Load only the first 120 top videos synchronously so opening the window is instant
        // even with 10K-100K+ videos in SQLite; remaining pages stream in lazily off the UI thread.
        let videos = db.list_videos_page(120, 0).unwrap_or_default();
        crate::logger::info(format!(
            "Loaded DB fast-start: {} channels, {}/{} videos loaded, {} KB",
            channels.len(),
            videos.len(),
            total_db_videos,
            db.file_size_bytes() / 1024
        ));
        let title_changes = db.list_title_changes().unwrap_or_default();
        let all_analyses = db.list_analyses(None).unwrap_or_default();
        let thumbnail_game_history = db.list_game_history(GameKind::Thumbnail).unwrap_or_default();
        let outlier_game_history = db.list_game_history(GameKind::Outlier).unwrap_or_default();
        let db_size_bytes = db.file_size_bytes();

        let initial_selected = videos.first().map(|v| v.video_id.clone());
        let selected_snapshots = initial_selected
            .as_deref()
            .and_then(|id| db.list_snapshots(id).ok())
            .unwrap_or_default();
        let selected_analyses = initial_selected
            .as_deref()
            .and_then(|id| db.list_analyses(Some(id)).ok())
            .unwrap_or_default();

        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search any topic, niche, or channel…"));
        let add_channel_input = cx.new(|cx| InputState::new(window, cx).placeholder("Channel name (e.g. MrBeast) or UC…"));
        let yt_api_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("AIza…")
                .default_value(settings.youtube_api_key.clone())
        });
        let ai_base_url_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("http://localhost:11434/v1")
                .default_value(settings.ai_base_url.clone())
        });
        let ai_model_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Select a model after validating API key")
                .default_value(settings.ai_model.clone())
        });
        let ai_api_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Optional for local Ollama")
                .default_value(settings.ai_api_key.clone())
        });
        let my_channel_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Your channel name, @handle, or UC… ID")
                .default_value(settings.my_channel_id.clone())
        });
        let local_ai_base_url_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("http://localhost:11434/v1")
                .default_value(settings.local_ai_base_url.clone())
        });
        let local_ai_model_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("llama3.2")
                .default_value(settings.local_ai_model.clone())
        });
        let import_formats_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Paste the JSON returned by Gemini / Claude / ChatGPT here…")
        });
        let edit_video_title_input = cx.new(|cx| InputState::new(window, cx).placeholder("Video title"));
        let edit_video_lang_input = cx.new(|cx| InputState::new(window, cx).placeholder("en / hi / es…"));
        let note_input = cx.new(|cx| InputState::new(window, cx).placeholder("Write your insights, hook ideas, or takeaways for this video…"));
        let word_analyzer_input = cx.new(|cx| InputState::new(window, cx).placeholder("Enter a word or simple title phrase (e.g. \"100 days\", secret, challenge)…"));
        let video_notes = db.load_all_video_notes().unwrap_or_default();

        let search_sub = cx.subscribe_in(&search_input, window, |this, state, event, window, cx| {
            match event {
                InputEvent::Change => {
                    this.filter.query = state.read(cx).value().to_string();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let q = state.read(cx).value().trim().to_string();
                    this.filter.query = q.clone();
                    if crate::security::extract_youtube_video_id(&q).is_some() {
                        this.add_video_by_url(&q, window, cx);
                    } else if crate::security::extract_youtube_channel_query(&q).is_some() {
                        this.add_channel_by_url(&q, window, cx);
                    } else if !q.is_empty() {
                        this.trigger_quota_scrape(window, cx);
                    }
                }
                _ => {}
            }
        });

        let word_sub = cx.subscribe_in(&word_analyzer_input, window, |this, _, event, _, cx| {
            // Only analyze when the user explicitly presses Enter (never on every keystroke).
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.run_word_analysis(cx);
            }
        });

        let add_channel_sub =
            cx.subscribe_in(&add_channel_input, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_channel_from_input(window, cx);
                }
            });

        let api_key_sub =
            cx.subscribe_in(&yt_api_key_input, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) && this.show_onboarding {
                    this.save_api_key_and_launch(window, cx);
                }
            });

        let show_onboarding = settings.youtube_api_key.trim().is_empty();

        let mut app = Self {
            db,
            db_size_bytes,
            settings,
            runtime,
            active_section: NavSection::OutliersFeed,
            active_settings_tab: SettingsTab::General,
            collapsed_sidebar_groups: Vec::new(),
            filter: FeedFilter::default(),
            favorites_only: false,
            active_channel_filter: None,
            active_language_filter: None,
            visible_card_count: 24,
            show_scrape_dialog: false,
            show_filters_panel: false,
            lang_dropdown_open: false,
            open_menu_video_id: None,
            menu_hover_seq: 0,
            hovered_format_title_key: None,
            format_title_hover_seq: 0,
            editing_video: false,
            show_onboarding,
            onboarding_step: 0,
            channels,
            videos,
            channel_index: HashMap::new(),
            saved_video_set: HashSet::new(),
            favorite_channel_set: HashSet::new(),
            cached_filtered_indices: Vec::new(),
            cached_high_signal_count: 0,
            videos_version: 1,
            cached_videos_version: 0,
            cached_filter_key: None,
            format_cache: FormatClusterCache::default(),
            home_format_filter: FormatFilter::All,
            cached_home_indices: Vec::new(),
            home_cache_version: 0,
            home_cache_bucket: -1,
            home_cache_seed: 0,
            home_cache_format: FormatFilter::All,
            home_scroll_handle: VirtualListScrollHandle::new(),
            home_scrolled_down: false,
            thumbnail_game_config: GameConfig::practice(),
            outlier_game_config: GameConfig::practice(),
            thumbnail_game_history,
            outlier_game_history,
            active_game: None,
            inspecting_game_history_id: None,
            title_changes,
            all_analyses,
            thumb_paths: HashMap::new(),
            avatar_paths: HashMap::new(),
            in_flight_thumbs: HashSet::new(),
            failed_thumbs: HashSet::new(),
            selected_video_id: initial_selected,
            selected_snapshots,
            selected_analyses,
            selected_analysis_type: AnalysisType::OutlierBreakdown,
            is_syncing: false,
            is_fetching_more: false,
            sync_progress: 0.0,
            sync_eta_secs: None,
            sync_loaded_count: 0,
            sync_updated_count: 0,
            sync_started_at: None,
            scrape_phase: String::new(),
            scrape_error: None,
            cancel_scrape: false,
            scrape_cancel_token: None,
            is_analyzing: false,
            is_running_auto_radar: false,
            auto_radar_attempt: 0,
            auto_radar_error: None,
            is_validating_yt_key: false,
            yt_key_status: None,
            is_checking_quota: false,
            is_validating_ai_key: false,
            ai_key_status: None,
            available_ai_models: Vec::new(),
            ai_model_dropdown_open: false,
            sidebar_expanded: false,
            sidebar_hover_seq: 0,
            feed_scroll_handle: VirtualListScrollHandle::new(),
            feed_scrolled_down: false,
            search_input,
            add_channel_input,
            yt_api_key_input,
            ai_base_url_input,
            my_channel_input,
            ai_model_input,
            ai_api_key_input,
            local_ai_base_url_input,
            local_ai_model_input,
            import_formats_input,
            edit_video_title_input,
            edit_video_lang_input,
            video_notes,
            editing_note_video_id: None,
            note_input,
            word_analyzer_input,
            word_analyzer_query: String::new(),
            word_analyzer_report: crate::analytics::WordAnalysisReport::default(),
            word_comparisons: Vec::new(),
            _subscriptions: vec![search_sub, word_sub, add_channel_sub, api_key_sub],
        };
        // Build O(1) lookup caches and initial filtered index cache before first render.
        app.rebuild_lookup_caches();
        app.ensure_home_cache();
        app.ensure_filtered_cache();
        // Load cached thumbnail/avatar paths asynchronously (fast read_dir, zero UI-thread stall),
        // then load remaining video pages, probe live quota (1 unit), and reclassify old DB Shorts.
        app.scan_local_image_cache_async(cx);
        app.load_remaining_video_pages_async(total_db_videos, cx);
        app.probe_live_quota_async(cx);
        app.start_quota_countdown_ticker(cx);
        app.reclassify_old_db_shorts_in_background(cx);
        app.verify_ambiguous_shorts_in_background(cx);
        app.run_auto_trend_radar_if_ready(cx);
        crate::logger::info("OuTube window initialized");
        app
    }

    /// Persist settings off the GPUI UI thread (and off Tokio async workers) so slow disk
    /// fsyncs or background SQLite writes can never freeze the window or starve HTTP tasks.
    fn save_settings_async(&self) {
        let mut db = self.db.clone();
        let settings = self.settings.clone();
        self.runtime.spawn_blocking(move || {
            let _ = db.save_settings(&settings);
        });
    }

    /// Incrementally stream remaining video pages from SQLite off the UI thread so startup
    /// stays instantaneous while the feed feels seamlessly infinite.
    fn load_remaining_video_pages_async(&self, total_expected: usize, cx: &mut Context<Self>) {
        if self.videos.len() >= total_expected {
            return;
        }
        let db = self.db.clone();
        let runtime = self.runtime.clone();
        let start_offset = self.videos.len();
        let mut seen_ids: HashSet<String> = self.videos.iter().map(|v| v.video_id.clone()).collect();
        cx.spawn(async move |this, cx| {
            let page_size = 500usize;
            let mut offset = start_offset;
            while offset < total_expected {
                let db_page = db.clone();
                let res = runtime
                    .spawn_blocking(move || db_page.list_videos_page(page_size, offset))
                    .await;
                let Ok(Ok(batch)) = res else {
                    break;
                };
                if batch.is_empty() {
                    break;
                }
                let batch_len = batch.len();
                offset += batch_len;
                let unique_batch: Vec<Video> = batch
                    .into_iter()
                    .filter(|v| seen_ids.insert(v.video_id.clone()))
                    .collect();
                let updated = this.update(cx, |app, cx| {
                    if !unique_batch.is_empty() {
                        app.videos.extend(unique_batch);
                        app.videos_version = app.videos_version.wrapping_add(1);
                    }
                    // Only repaint every few pages or when done so UI stays butter-smooth.
                    if offset >= total_expected || offset % 2000 == 0 {
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
                // Yield briefly on the Tokio runtime (NOT GPUI's executor!) so UI events & scrolling stay responsive.
                let _ = runtime
                    .spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                    })
                    .await;
                if batch_len < page_size {
                    break;
                }
            }
            // Once all remaining pages are loaded into memory, kick off thumbnail
            // downloads so videos beyond the first 120 appear on Home & All Outliers.
            let _ = this.update(cx, |app, cx| {
                app.prefetch_thumbnails(cx);
                app.ensure_home_cache();
                cx.notify();
            });
        })
        .detach();
    }

    /// Run a 1-unit live YouTube API quota probe off the UI thread to prevent false
    /// "10,000 quota used" lockouts after Pacific Time resets or miscounted scrapes.
    pub fn probe_live_quota_async(&self, cx: &mut Context<Self>) {
        let key = self.settings.youtube_api_key.trim().to_string();
        if key.is_empty() {
            return;
        }
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let probe = runtime
                .spawn(async move { crate::youtube::probe_youtube_quota(&key).await })
                .await;
            let Ok(result) = probe else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                match result {
                    crate::youtube::QuotaProbeResult::Available => {
                        if app.settings.api_quota_used_today >= 9_990 {
                            crate::logger::info(
                                "Live quota probe reports AVAILABLE — clearing stale 10,000 used count",
                            );
                            app.settings.api_quota_used_today = 1;
                            app.settings.api_quota_date =
                                crate::models::current_quota_pt_date(Utc::now());
                            app.save_settings_async();
                        } else {
                            app.settings.api_quota_used_today = app
                                .settings
                                .api_quota_used_today
                                .saturating_add(1)
                                .min(9_999);
                        }
                    }
                    crate::youtube::QuotaProbeResult::Exhausted => {
                        crate::logger::warn("Live quota probe confirmed EXHAUSTED (403 quotaExceeded)");
                        app.settings.api_quota_used_today = 10_000;
                        app.save_settings_async();
                    }
                    crate::youtube::QuotaProbeResult::Error(msg) => {
                        crate::logger::warn(format!("Live quota probe inconclusive: {msg}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// User-triggered 1-unit live quota check from the sidebar reload button.
    /// Shows a circular spinner inside the button while checking and updates
    /// the local quota display once YouTube responds.
    pub fn check_api_quota_live(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_checking_quota {
            return;
        }
        let key = self.settings.youtube_api_key.trim().to_string();
        if key.is_empty() {
            window.push_notification(
                Notification::new()
                    .title("Missing API key")
                    .message("Add a YouTube Data API v3 key in Settings → YouTube first."),
                cx,
            );
            return;
        }
        self.is_checking_quota = true;
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let probe = runtime
                .spawn(async move { crate::youtube::probe_youtube_quota(&key).await })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.is_checking_quota = false;
                match probe {
                    Ok(crate::youtube::QuotaProbeResult::Available) => {
                        app.settings.ensure_quota_fresh(Utc::now());
                        if app.settings.api_quota_used_today >= 9_990 {
                            app.settings.api_quota_used_today = 1;
                            app.settings.api_quota_date =
                                crate::models::current_quota_pt_date(Utc::now());
                        } else {
                            app.settings.api_quota_used_today = app
                                .settings
                                .api_quota_used_today
                                .saturating_add(1)
                                .min(9_999);
                        }
                        let _ = app.db.save_settings(&app.settings);
                        let used = app.settings.api_quota_used_today;
                        let remaining = 10_000u32.saturating_sub(used);
                        crate::logger::info(format!(
                            "Quota reload check: AVAILABLE ({used}/10000 used, {remaining} est. remaining)"
                        ));
                        cx.refresh_windows();
                    }
                    Ok(crate::youtube::QuotaProbeResult::Exhausted) => {
                        app.settings.api_quota_used_today = 10_000;
                        app.settings.api_quota_date =
                            crate::models::current_quota_pt_date(Utc::now());
                        let _ = app.db.save_settings(&app.settings);
                        crate::logger::warn("Quota reload check: EXHAUSTED (403 quotaExceeded)");
                        cx.refresh_windows();
                    }
                    Ok(crate::youtube::QuotaProbeResult::Error(msg)) => {
                        crate::logger::warn(format!("Quota reload check failed: {msg}"));
                    }
                    Err(err) => {
                        crate::logger::warn(format!("Quota reload task failed: {err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Refresh the sidebar quota reset countdown once per minute while expanded.
    fn start_quota_countdown_ticker(&self, cx: &mut Context<Self>) {
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let _ = runtime
                    .spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                    })
                    .await;
                let ok = this.update(cx, |app, cx| {
                    if app.sidebar_expanded {
                        cx.notify();
                    }
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Toggle a video's `is_short` classification manually from the 3-dot card menu
    /// and persist it in SQLite (upgrades URL to `/shorts/{id}` when marked as Short).
    pub fn toggle_video_is_short(
        &mut self,
        video_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pos) = self.videos.iter().position(|v| v.video_id == video_id) else {
            return;
        };
        let new_is_short = !self.videos[pos].is_short;
        match self.db.mark_video_is_short(&video_id, new_is_short) {
            Ok(()) => {
                if let Some(v) = self.videos.get_mut(pos) {
                    v.is_short = new_is_short;
                    if new_is_short {
                        v.url = format!("https://www.youtube.com/shorts/{}", v.video_id);
                    }
                }
                self.videos_version = self.videos_version.wrapping_add(1);
                self.cached_filter_key = None;
                let msg = if new_is_short {
                    "Marked as Short — excluded from Long-form & Games"
                } else {
                    "Unmarked Short — moved back to Long-form"
                };
                window.push_notification(msg, cx);
            }
            Err(err) => {
                window.push_notification(
                    Notification::new()
                        .title("Failed to update video type")
                        .message(err.to_string()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    /// Verify ALL ambiguous videos (`0 < duration_sec <= 180` currently marked Long-form)
    /// against YouTube's zero-quota `HEAD /shorts/{id}` redirect check in gentle batches,
    /// with the channel's zero-quota `UUSH...` Shorts RSS feed as a final resort.
    fn verify_ambiguous_shorts_in_background(&self, cx: &mut Context<Self>) {
        let candidates: Vec<(String, String)> = self
            .videos
            .iter()
            .filter(|v| {
                !v.is_short
                    && v.duration_sec > 0
                    && v.duration_sec <= 180
                    && !v.video_id.starts_with("demo_")
                    && !v.url.to_ascii_lowercase().contains("/shorts/")
            })
            .map(|v| (v.video_id.clone(), v.channel_id.clone()))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let runtime = self.runtime.clone();
        let mut db = self.db.clone();
        let window_n = self.settings.baseline_window_n;
        let threshold = self.settings.short_duration_threshold_sec;
        cx.spawn(async move |this, cx| {
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .user_agent("OuTube/0.1")
                .build()
                .ok();
            let Some(client) = client else {
                return;
            };
            let mut total_found = 0usize;
            let mut inconclusive_by_channel: HashMap<String, Vec<String>> = HashMap::new();
            for chunk in candidates.chunks(25) {
                let batch = chunk.to_vec();
                let client_batch = client.clone();
                let (found_batch, inconclusive) = runtime
                    .spawn(async move {
                        let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
                        let mut handles = Vec::with_capacity(batch.len());
                        for (id, ch_id) in batch {
                            let client = client_batch.clone();
                            let sem = sem.clone();
                            handles.push(tokio::spawn(async move {
                                let _permit = sem.acquire_owned().await.ok()?;
                                let res = crate::youtube::probe_is_youtube_short(&client, &id).await;
                                Some((id, ch_id, res))
                            }));
                        }
                        let mut found = Vec::new();
                        let mut unknown = Vec::new();
                        for h in handles {
                            if let Ok(Some((id, ch_id, res))) = h.await {
                                match res {
                                    Some(true) => found.push(id),
                                    None => unknown.push((id, ch_id)),
                                    Some(false) => {}
                                }
                            }
                        }
                        (found, unknown)
                    })
                    .await
                    .unwrap_or_default();

                for (id, ch_id) in inconclusive {
                    inconclusive_by_channel.entry(ch_id).or_default().push(id);
                }

                if !found_batch.is_empty() {
                    let mut db_batch = db.clone();
                    let found_for_db = found_batch.clone();
                    let _ = runtime
                        .spawn_blocking(move || {
                            let _ = db_batch.mark_videos_is_short_batch(&found_for_db);
                        })
                        .await;
                    total_found += found_batch.len();
                    let found_set: HashSet<String> = found_batch.into_iter().collect();
                    let updated = this.update(cx, |app, cx| {
                        for v in &mut app.videos {
                            if found_set.contains(&v.video_id) {
                                v.is_short = true;
                                v.url = format!("https://www.youtube.com/shorts/{}", v.video_id);
                            }
                        }
                        app.videos_version = app.videos_version.wrapping_add(1);
                        app.cached_filter_key = None;
                        cx.notify();
                    });
                    if updated.is_err() {
                        return;
                    }
                }
                let _ = runtime
                    .spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    })
                    .await;
            }

            // Final resort (zero API quota): check channel Shorts RSS feed (`UC...` -> `UUSH...`)
            // for any video whose `HEAD /shorts/{id}` probe was inconclusive.
            if !inconclusive_by_channel.is_empty() {
                let rss_found = runtime
                    .spawn(async move {
                        let mut matched = Vec::new();
                        for (ch_id, vids) in inconclusive_by_channel {
                            if !ch_id.starts_with("UC") {
                                continue;
                            }
                            let short_ids =
                                crate::youtube::fetch_channel_shorts_rss_ids(&client, &ch_id).await;
                            for vid in vids {
                                if short_ids.contains(&vid) {
                                    matched.push(vid);
                                }
                            }
                        }
                        matched
                    })
                    .await
                    .unwrap_or_default();

                if !rss_found.is_empty() {
                    let mut db_batch = db.clone();
                    let found_for_db = rss_found.clone();
                    let _ = runtime
                        .spawn_blocking(move || {
                            let _ = db_batch.mark_videos_is_short_batch(&found_for_db);
                        })
                        .await;
                    total_found += rss_found.len();
                    let found_set: HashSet<String> = rss_found.into_iter().collect();
                    let _ = this.update(cx, |app, cx| {
                        for v in &mut app.videos {
                            if found_set.contains(&v.video_id) {
                                v.is_short = true;
                                v.url = format!("https://www.youtube.com/shorts/{}", v.video_id);
                            }
                        }
                        app.videos_version = app.videos_version.wrapping_add(1);
                        app.cached_filter_key = None;
                        cx.notify();
                    });
                }
            }

            if total_found > 0 {
                let _ = runtime
                    .spawn(async move {
                        let _ = db.reclassify_all_videos_shorts(window_n, threshold);
                    })
                    .await;
                let _ = this.update(cx, |app, cx| {
                    app.reload_from_db();
                    crate::logger::info(format!(
                        "Verified and reclassified {total_found} Short(s) across the database"
                    ));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn scan_local_image_cache_async(&self, cx: &mut Context<Self>) {
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let res = runtime
                .spawn(async move { crate::cache::list_cached_images() })
                .await;
            if let Ok((thumbs, avatars)) = res {
                let _ = this.update(cx, |app, cx| {
                    app.thumb_paths = thumbs;
                    app.avatar_paths = avatars;
                    app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn reclassify_old_db_shorts_in_background(&self, cx: &mut Context<Self>) {
        let mut db = self.db.clone();
        let window_n = self.settings.baseline_window_n;
        let short_thresh = self.settings.short_duration_threshold_sec;
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let res = runtime
                .spawn_blocking(move || {
                    let outcome = db.reclassify_all_videos_shorts(window_n, short_thresh)?;
                    let reloaded = if outcome.0 > 0 {
                        Some((
                            db.list_videos().unwrap_or_default(),
                            db.list_channels().unwrap_or_default(),
                        ))
                    } else {
                        None
                    };
                    Ok::<_, crate::db::DbError>((outcome, reloaded))
                })
                .await;
            match res {
                Ok(Ok(((changed, total), reloaded))) => {
                    crate::logger::info(format!(
                        "Shorts reclassification complete: {changed} changed out of {total} videos"
                    ));
                    if let Some((vids, chs)) = reloaded {
                        let _ = this.update(cx, |app, cx| {
                            app.videos = vids;
                            app.channels = chs;
                            app.videos_version = app.videos_version.wrapping_add(1);
                            app.rebuild_lookup_caches();
                            cx.notify();
                        });
                    }
                }
                Ok(Err(err)) => {
                    crate::logger::warn(format!("Shorts reclassification failed: {err}"));
                }
                Err(err) => {
                    crate::logger::warn(format!("Shorts reclassification task panicked: {err}"));
                }
            }
        })
        .detach();
    }

    /// Download missing channel avatar icons via YouTube Data API v3 (`1` unit per batch of 50).
    pub fn prefetch_channel_avatars(&self, cx: &mut Context<Self>) {
        let api_key = self.settings.youtube_api_key.trim().to_string();
        if api_key.is_empty() {
            return;
        }
        let missing_ids: Vec<String> = self
            .channels
            .iter()
            .filter(|ch| ch.channel_id.starts_with("UC"))
            .filter(|ch| !self.avatar_paths.contains_key(&ch.channel_id))
            .take(50)
            .map(|ch| ch.channel_id.clone())
            .collect();

        if missing_ids.is_empty() {
            return;
        }

        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let fetched = runtime
                .spawn(async move {
                    let client = reqwest::Client::builder()
                        .user_agent("OuTube/0.1")
                        .build()
                        .unwrap_or_else(|_| reqwest::Client::new());
                    let ids_param = url::form_urlencoded::byte_serialize(missing_ids.join(",").as_bytes())
                        .collect::<String>();
                    let key_param = url::form_urlencoded::byte_serialize(api_key.as_bytes())
                        .collect::<String>();
                    let url = format!(
                        "https://www.googleapis.com/youtube/v3/channels?part=snippet&id={ids_param}&key={key_param}"
                    );
                    let resp = client.get(&url).send().await.ok()?;
                    let json: serde_json::Value = resp.json().await.ok()?;
                    let mut saved = Vec::new();
                    for item in json["items"].as_array().into_iter().flatten() {
                        let Some(ch_id) = item["id"].as_str() else {
                            continue;
                        };
                        let thumb_url = item["snippet"]["thumbnails"]["default"]["url"]
                            .as_str()
                            .or_else(|| item["snippet"]["thumbnails"]["medium"]["url"].as_str())
                            .unwrap_or("");
                        if thumb_url.is_empty() {
                            continue;
                        }
                        let dest = crate::cache::avatar_cache_path(ch_id);
                        if let Some(path) =
                            crate::cache::download_image_if_missing(&client, thumb_url, &dest).await
                        {
                            saved.push((ch_id.to_string(), path));
                        }
                    }
                    Some(saved)
                })
                .await;

            if let Ok(Some(saved)) = fetched
                && !saved.is_empty()
            {
                let _ = this.update(cx, |app, cx| {
                    for (ch_id, path) in saved {
                        app.avatar_paths.insert(ch_id, path);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Load already-cached thumbnail and channel icon paths from local disk.
    fn scan_local_image_cache(&mut self) {
        let (thumbs, avatars) = crate::cache::list_cached_images();
        self.thumb_paths = thumbs;
        self.avatar_paths = avatars;
    }

    /// Download missing video thumbnails concurrently in the background for ALL
    /// non-demo videos, updating the UI as each batch completes so thumbnails
    /// never stay blank or stuck behind a 60-item cap.
    pub fn prefetch_thumbnails(&mut self, cx: &mut Context<Self>) {
        let missing: Vec<(String, String)> = self
            .videos
            .iter()
            .filter(|v| {
                !self.thumb_paths.contains_key(&v.video_id)
                    && !self.in_flight_thumbs.contains(&v.video_id)
                    && !self.failed_thumbs.contains(&v.video_id)
            })
            .filter(|v| !v.video_id.starts_with("demo_"))
            .map(|v| {
                let url = if v.thumbnail_url.trim().is_empty() {
                    crate::cache::default_video_thumbnail_url(&v.video_id)
                } else {
                    v.thumbnail_url.clone()
                };
                (v.video_id.clone(), url)
            })
            .collect();

        if missing.is_empty() {
            return;
        }
        self.spawn_thumbnail_downloads(missing, 12, cx);
    }

    /// Immediately download thumbnails for the specified `video_ids` at high priority
    /// (used by visible feed rows, Home, and Thumbnail/Outlier games so non-outlier
    /// thumbnails jump straight to the front of the queue).
    pub fn prefetch_thumbnails_priority(&mut self, video_ids: &[String], cx: &mut Context<Self>) {
        let missing: Vec<(String, String)> = video_ids
            .iter()
            .filter(|id| {
                !self.thumb_paths.contains_key(*id)
                    && !self.in_flight_thumbs.contains(*id)
                    && !self.failed_thumbs.contains(*id)
                    && !id.starts_with("demo_")
            })
            .map(|id| {
                let url = self
                    .videos
                    .iter()
                    .find(|v| &v.video_id == id)
                    .map(|v| v.thumbnail_url.trim().to_string())
                    .filter(|u| !u.is_empty())
                    .unwrap_or_else(|| crate::cache::default_video_thumbnail_url(id));
                (id.clone(), url)
            })
            .collect();

        if missing.is_empty() {
            return;
        }
        self.spawn_thumbnail_downloads(missing, 6, cx);
    }

    fn spawn_thumbnail_downloads(
        &mut self,
        missing: Vec<(String, String)>,
        concurrency: usize,
        cx: &mut Context<Self>,
    ) {
        for (vid, _) in &missing {
            self.in_flight_thumbs.insert(vid.clone());
        }
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let chunk_size = concurrency.max(1) * 2;
            for chunk in missing.chunks(chunk_size) {
                let batch = chunk.to_vec();
                let batch_ids: Vec<String> = batch.iter().map(|(id, _)| id.clone()).collect();
                let fetched = runtime
                    .spawn(async move {
                        let client = reqwest::Client::builder()
                            .user_agent("OuTube/0.1")
                            .build()
                            .unwrap_or_else(|_| reqwest::Client::new());
                        let mut handles = Vec::with_capacity(batch.len());
                        let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(concurrency.max(1)));
                        for (video_id, primary_url) in batch {
                            let client = client.clone();
                            let sem = sem.clone();
                            handles.push(tokio::spawn(async move {
                                let _permit = sem.acquire_owned().await.ok()?;
                                let dest = crate::cache::thumb_cache_path(&video_id);
                                if let Some(path) =
                                    crate::cache::download_image_if_missing(&client, &primary_url, &dest).await
                                {
                                    return Some((video_id, path));
                                }
                                for fallback in crate::cache::video_thumbnail_fallback_urls(&video_id) {
                                    if fallback == primary_url {
                                        continue;
                                    }
                                    if let Some(path) =
                                        crate::cache::download_image_if_missing(&client, &fallback, &dest).await
                                    {
                                        return Some((video_id, path));
                                    }
                                }
                                None
                            }));
                        }
                        let mut saved = Vec::new();
                        for h in handles {
                            if let Ok(Some(item)) = h.await {
                                saved.push(item);
                            }
                        }
                        saved
                    })
                    .await;

                let saved = fetched.unwrap_or_default();
                let updated = this.update(cx, |app, cx| {
                    for id in &batch_ids {
                        app.in_flight_thumbs.remove(id);
                    }
                    let got_any = !saved.is_empty();
                    let succeeded: HashSet<String> = saved.iter().map(|(v, _)| v.clone()).collect();
                    for id in &batch_ids {
                        if !succeeded.contains(id) {
                            app.failed_thumbs.insert(id.clone());
                        }
                    }
                    for (vid, path) in saved {
                        app.thumb_paths.insert(vid, path);
                    }
                    if got_any {
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn reload_from_db(&mut self) {
        self.db.refresh_mtime();
        if let Ok(snap) = self
            .db
            .load_reload_snapshot(self.selected_video_id.as_deref())
        {
            self.channels = snap.channels;
            self.videos = snap.videos;
            self.title_changes = snap.title_changes;
            self.all_analyses = snap.all_analyses;
            self.selected_video_id = snap.selected_video_id;
            self.selected_snapshots = snap.selected_snapshots;
            self.selected_analyses = snap.selected_analyses;
            self.videos_version = self.videos_version.wrapping_add(1);
            self.thumbnail_game_history = self
                .db
                .list_game_history(GameKind::Thumbnail)
                .unwrap_or_default();
            self.outlier_game_history = self
                .db
                .list_game_history(GameKind::Outlier)
                .unwrap_or_default();
            self.rebuild_lookup_caches();
        }
        self.db_size_bytes = self.db.file_size_bytes();
        self.video_notes = self.db.load_all_video_notes().unwrap_or_default();
        self.scan_local_image_cache();
    }

    /// Rebuild O(1) HashMap/HashSet lookup caches after `channels` or `settings` change.
    pub fn rebuild_lookup_caches(&mut self) {
        self.channel_index.clear();
        self.channel_index.reserve(self.channels.len());
        for (idx, ch) in self.channels.iter().enumerate() {
            self.channel_index.insert(ch.channel_id.clone(), idx);
        }
        self.saved_video_set = self.settings.saved_video_ids.iter().cloned().collect();
        self.favorite_channel_set = self.settings.favorite_channel_ids.iter().cloned().collect();
    }

    /// Ensure `cached_filtered_indices` and `cached_high_signal_count` match the
    /// current `videos` slice and filter criteria without cloning or sorting on idle frames.
    pub fn ensure_filtered_cache(&mut self) {
        let now = Utc::now();
        let max_hours = self.filter.age.max_hours();
        let age_bucket_minute = if max_hours.is_some() {
            now.timestamp() / 60
        } else {
            0
        };
        let key = FilterCacheKey {
            query: self.filter.query.trim().to_string(),
            min_outlier_bits: self.filter.min_outlier_score.to_bits(),
            max_outlier_bits: self.filter.max_outlier_score.to_bits(),
            min_views: self.filter.min_views,
            max_views: self.filter.max_views,
            min_duration_sec: self.filter.min_duration_sec,
            max_duration_sec: self.filter.max_duration_sec,
            duration: self.filter.duration,
            format: self.filter.format,
            age: self.filter.age,
            sort: self.filter.sort,
            sort_asc: self.filter.sort_asc,
            favorites_only: self.favorites_only,
            active_channel_id: self
                .active_channel_filter
                .as_ref()
                .map(|(id, _)| id.clone()),
            active_language: self.active_language_filter.clone(),
            age_bucket_minute,
        };
        if self.cached_videos_version == self.videos_version
            && self.cached_filter_key.as_ref() == Some(&key)
        {
            return;
        }

        let q = key.query.as_str();
        let mut indices: Vec<usize> = self
            .videos
            .iter()
            .enumerate()
            .filter(|(_, v)| {
                if self.favorites_only && !self.favorite_channel_set.contains(&v.channel_id) {
                    return false;
                }
                if let Some((ch_id, _)) = &self.active_channel_filter
                    && v.channel_id != *ch_id
                {
                    return false;
                }
                if let Some(lang) = &self.active_language_filter
                    && !v.language.eq_ignore_ascii_case(lang)
                {
                    return false;
                }
                if v.outlier_score < self.filter.min_outlier_score
                    || (self.filter.max_outlier_score < crate::models::FILTER_MAX_OUTLIER
                        && v.outlier_score > self.filter.max_outlier_score)
                {
                    return false;
                }
                if v.views < self.filter.min_views
                    || (self.filter.max_views < crate::models::FILTER_MAX_VIEWS
                        && v.views > self.filter.max_views)
                {
                    return false;
                }
                if (self.filter.min_duration_sec != 0 && v.duration_sec < self.filter.min_duration_sec)
                    || (self.filter.max_duration_sec < crate::models::FILTER_MAX_DURATION_SEC
                        && v.duration_sec > self.filter.max_duration_sec)
                {
                    return false;
                }
                if !self.filter.duration.matches(v.duration_sec) {
                    return false;
                }
                match self.filter.format {
                    FormatFilter::All => {}
                    FormatFilter::LongForm if v.is_short => return false,
                    FormatFilter::Shorts if !v.is_short => return false,
                    _ => {}
                }
                if let Some(limit) = max_hours
                    && (now - v.published_at).num_seconds() as f64 / 3600.0 > limit
                {
                    return false;
                }
                q.is_empty() || matches_search_query(&v.title, &v.channel_title, q)
            })
            .map(|(i, _)| i)
            .collect();

        let videos = &self.videos;
        match self.filter.sort {
            SortField::OutlierScore => {
                indices.sort_unstable_by(|&a, &b| {
                    videos[b]
                        .outlier_score
                        .partial_cmp(&videos[a].outlier_score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            SortField::Vph => {
                indices.sort_unstable_by(|&a, &b| {
                    videos[b]
                        .vph
                        .partial_cmp(&videos[a].vph)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            SortField::Views => indices.sort_unstable_by(|&a, &b| videos[b].views.cmp(&videos[a].views)),
            SortField::PublishedAt => {
                indices.sort_unstable_by(|&a, &b| videos[b].published_at.cmp(&videos[a].published_at))
            }
            SortField::Channel => {
                indices.sort_unstable_by(|&a, &b| {
                    cmp_ascii_case_insensitive(&videos[a].channel_title, &videos[b].channel_title)
                });
            }
            SortField::Language => {
                indices.sort_unstable_by(|&a, &b| videos[a].language.cmp(&videos[b].language))
            }
        }
        if self.filter.sort_asc {
            indices.reverse();
        }

        self.cached_high_signal_count = indices
            .iter()
            .filter(|&&i| videos[i].outlier_score >= 3.0)
            .count();
        self.cached_filtered_indices = indices;
        self.cached_videos_version = self.videos_version;
        self.cached_filter_key = Some(key);
    }

    /// Build `format_cache` in a single pass over `self.videos` (1 tokenization
    /// per video instead of 8x per video per frame) and cache O(1) `video_id`
    /// lookups for AI-discovered format cards.
    pub fn ensure_trending_formats_cache(&mut self) {
        if self.format_cache.videos_version == self.videos_version {
            return;
        }
        const FORMAT_LABELS: &[&str] = &[
            "How I [Verb / Result]",
            "Why [Topic / Belief] Fails",
            "Every [Topic] Explained",
            "I Tried [Challenge]",
            "I Ranked Every [Item]",
            "What If [Scenario]?",
            "[A] vs [B]",
            "[Number] Things / Secrets",
        ];

        let mut video_index = HashMap::with_capacity(self.videos.len());
        let mut buckets: HashMap<&'static str, Vec<usize>> = HashMap::with_capacity(FORMAT_LABELS.len());
        for (idx, v) in self.videos.iter().enumerate() {
            video_index.insert(v.video_id.clone(), idx);
            for label in crate::analytics::detect_title_formats(&v.title) {
                buckets.entry(label).or_default().push(idx);
            }
        }

        let mut local_clusters = Vec::with_capacity(FORMAT_LABELS.len());
        let videos = &self.videos;
        for &label in FORMAT_LABELS {
            if let Some(mut matched) = buckets.remove(label)
                && !matched.is_empty()
            {
                matched.sort_unstable_by(|&a, &b| {
                    videos[b]
                        .outlier_score
                        .partial_cmp(&videos[a].outlier_score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let total_views: u64 = matched.iter().map(|&i| videos[i].views).sum();
                let avg_score: f64 =
                    matched.iter().map(|&i| videos[i].outlier_score).sum::<f64>()
                        / matched.len() as f64;
                local_clusters.push((label, matched, avg_score, total_views));
            }
        }

        self.format_cache = FormatClusterCache {
            videos_version: self.videos_version,
            video_index,
            local_clusters,
        };
    }

    pub fn selected_video(&self) -> Option<&Video> {
        let id = self.selected_video_id.as_deref()?;
        self.videos.iter().find(|v| v.video_id == id)
    }

    pub fn channel_subscriber_count(&self, channel_id: &str) -> Option<u64> {
        let &idx = self.channel_index.get(channel_id)?;
        self.channels.get(idx)?.subscriber_count
    }

    pub fn channel_avg_views(&self, channel_id: &str, is_short: bool) -> Option<u64> {
        let &idx = self.channel_index.get(channel_id)?;
        let ch = self.channels.get(idx)?;
        let baseline = if is_short {
            ch.median_short_views
        } else {
            ch.median_long_views
        };
        if baseline > 0.0 && baseline.is_finite() {
            Some(baseline.round() as u64)
        } else {
            None
        }
    }

    pub fn select_video(&mut self, video_id: String, cx: &mut Context<Self>) {
        self.selected_snapshots = self.db.list_snapshots(&video_id).unwrap_or_default();
        self.selected_analyses = self.db.list_analyses(Some(&video_id)).unwrap_or_default();
        self.selected_video_id = Some(video_id);
        cx.notify();
    }

    pub fn is_saved_video(&self, video_id: &str) -> bool {
        self.saved_video_set.contains(video_id)
    }

    pub fn toggle_saved_video(
        &mut self,
        video_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(pos) = self
            .settings
            .saved_video_ids
            .iter()
            .position(|id| id == &video_id)
        {
            self.settings.saved_video_ids.remove(pos);
            self.saved_video_set.remove(&video_id);
            window.push_notification("Removed from Saved videos", cx);
        } else {
            self.saved_video_set.insert(video_id.clone());
            self.settings.saved_video_ids.push(video_id);
            window.push_notification("Saved for inspiration — view in Saved tab", cx);
        }
        let _ = self.db.save_settings(&self.settings);
        cx.notify();
    }

    pub fn prune_old_snapshots(
        &mut self,
        days: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.db.prune_snapshots(days) {
            Ok(deleted) => {
                self.reload_from_db();
                window.push_notification(
                    format!("Pruned {deleted} snapshot(s) older than {days} days"),
                    cx,
                );
            }
            Err(err) => {
                window.push_notification(
                    Notification::new().title("Prune failed").message(err.to_string()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn is_favorite_channel(&self, channel_id: &str) -> bool {
        self.favorite_channel_set.contains(channel_id)
    }

    pub fn toggle_favorite_channel(
        &mut self,
        channel_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(pos) = self
            .settings
            .favorite_channel_ids
            .iter()
            .position(|id| id == &channel_id)
        {
            self.settings.favorite_channel_ids.remove(pos);
            self.favorite_channel_set.remove(&channel_id);
            self.cached_filter_key = None;
            window.push_notification("Removed from Favorites", cx);
        } else {
            self.favorite_channel_set.insert(channel_id.clone());
            self.settings.favorite_channel_ids.push(channel_id);
            self.cached_filter_key = None;
            window.push_notification("Added to Favorites", cx);
        }
        let _ = self.db.save_settings(&self.settings);
        cx.notify();
    }

    pub fn search_channel_from_homepage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().trim().to_string();
        if query.is_empty() {
            window.push_notification("Type a channel name (e.g. MrBeast) in the search box first", cx);
            return;
        }
        self.add_channel_input
            .update(cx, |input, cx| input.set_value(query, window, cx));
        self.add_channel_from_input(window, cx);
    }

    pub fn track_channel_quick(
        &mut self,
        channel_id: String,
        channel_title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_channel_input
            .update(cx, |input, cx| input.set_value(channel_id.clone(), window, cx));
        window.push_notification(format!("Tracking \"{channel_title}\"…"), cx);
        self.add_channel_from_input(window, cx);
    }

    pub fn is_channel_tracked(&self, channel_id: &str) -> bool {
        self.channel_index.contains_key(channel_id)
    }

    pub fn toggle_language(&mut self, code: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self
            .settings
            .selected_languages
            .iter()
            .position(|l| l == code)
        {
            if self.settings.selected_languages.len() > 1 {
                self.settings.selected_languages.remove(pos);
            }
        } else {
            self.settings.selected_languages.push(code.to_string());
        }
        let _ = self.db.save_settings(&self.settings);
        cx.notify();
    }

    pub fn begin_edit_video(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(v) = self.selected_video().cloned() {
            self.edit_video_title_input
                .update(cx, |input, cx| input.set_value(v.title, window, cx));
            self.edit_video_lang_input
                .update(cx, |input, cx| input.set_value(v.language, window, cx));
            self.editing_video = true;
            cx.notify();
        }
    }

    pub fn save_video_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(video_id) = self.selected_video_id.clone() else {
            return;
        };
        let title = self.edit_video_title_input.read(cx).value().trim().to_string();
        let lang = self
            .edit_video_lang_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        if title.is_empty() {
            window.push_notification("Video title cannot be empty", cx);
            return;
        }
        let lang = if lang.is_empty() { "en".to_string() } else { lang };
        match self.db.update_video_entry(&video_id, &title, &lang) {
            Ok(()) => {
                self.editing_video = false;
                self.reload_from_db();
                window.push_notification("Entry updated", cx);
            }
            Err(err) => {
                window.push_notification(
                    Notification::new().title("Update failed").message(err.to_string()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn delete_selected_video(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(video_id) = self.selected_video_id.clone() else {
            return;
        };
        match self.db.delete_video(&video_id) {
            Ok(()) => {
                self.editing_video = false;
                self.selected_video_id = None;
                self.reload_from_db();
                window.push_notification("Video entry deleted", cx);
            }
            Err(err) => {
                window.push_notification(
                    Notification::new().title("Delete failed").message(err.to_string()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn remove_videos_by_channel(
        &mut self,
        channel_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.db.delete_videos_by_channel(channel_id) {
            Ok(n) => {
                self.reload_from_db();
                window.push_notification(format!("Removed {n} video(s) for channel"), cx);
            }
            Err(err) => {
                window.push_notification(
                    Notification::new().title("Remove failed").message(err.to_string()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn remove_videos_by_language(
        &mut self,
        language: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.db.delete_videos_by_language(language) {
            Ok(n) => {
                self.active_language_filter = None;
                self.reload_from_db();
                window.push_notification(format!("Removed {n} \"{language}\" video(s)"), cx);
            }
            Err(err) => {
                window.push_notification(
                    Notification::new().title("Remove failed").message(err.to_string()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn set_scrape_percent(&mut self, pct: u8, cx: &mut Context<Self>) {
        self.settings.scrape_quota_percent = pct.clamp(5, 100);
        // Never block the GPUI UI thread on SQLite write lock / disk fsync.
        self.save_settings_async();
        cx.notify();
    }

    /// Open the 3-dot card menu after 300ms hover and close it after 300ms leave.
    pub fn on_card_menu_hover(&mut self, video_id: String, hovered: bool, cx: &mut Context<Self>) {
        self.menu_hover_seq = self.menu_hover_seq.wrapping_add(1);
        let seq = self.menu_hover_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.menu_hover_seq != seq {
                    return;
                }
                if hovered {
                    app.open_menu_video_id = Some(video_id);
                } else if app.open_menu_video_id.as_deref() == Some(video_id.as_str()) {
                    app.open_menu_video_id = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_my_channel_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.my_channel_input.read(cx).value().trim().to_string();
        if query.is_empty() {
            window.push_notification("Enter your channel name, @handle, or UC… ID", cx);
            return;
        }
        if self.settings.youtube_api_key.trim().is_empty() {
            self.settings.my_channel_id = query;
            let _ = self.db.save_settings(&self.settings);
            window.push_notification("Saved your channel ID (add an API key to sync full metrics)", cx);
            cx.notify();
            return;
        }
        self.is_syncing = true;
        self.sync_progress = 0.25;
        cx.notify();

        let runtime = self.runtime.clone();
        let api_key = self.settings.youtube_api_key.clone();
        let mut db_bg = self.db.clone();
        let window_n = self.settings.baseline_window_n;
        let short_thresh = self.settings.short_duration_threshold_sec;

        cx.spawn(async move |this, cx| {
            let res = runtime
                .spawn(async move {
                    let api = YouTubeDataApiSource::new(api_key);
                    let mut ch = api.resolve_channel_by_query(&query).await?;
                    let fetched = api.fetch_channel_videos(&ch, window_n).await?;
                    let now = Utc::now();
                    ch.title = fetched.channel_title;
                    ch.handle = fetched.channel_handle;
                    ch.etag = fetched.etag;
                    let mut videos = fetched.videos;
                    let (long_med, short_med, early_vph) =
                        recompute_channel_metrics(&mut videos, window_n, short_thresh, now);
                    ch.median_long_views = long_med;
                    ch.median_short_views = short_med;
                    ch.early_vph_median = early_vph;
                    ch.last_synced_at = Some(now);
                    let _ = db_bg.upsert_channel_batch(Some(&ch), &videos, now);
                    Ok::<(Database, String, u32), crate::youtube::YouTubeError>((
                        db_bg,
                        ch.channel_id,
                        api.quota_used(),
                    ))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.is_syncing = false;
                app.sync_progress = 0.0;
                if let Ok(Ok((updated_db, ch_id, spent))) = res {
                    app.db = updated_db;
                    app.settings.my_channel_id = ch_id;
                    app.settings.api_quota_used_today =
                        app.settings.api_quota_used_today.saturating_add(spent).min(10_000);
                    let _ = app.db.save_settings(&app.settings);
                    app.reload_from_db();
                    app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_youtube_studio(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = open::that("https://studio.youtube.com/") {
            window.push_notification(
                Notification::new().title("Browser error").message(err.to_string()),
                cx,
            );
        }
    }

    pub fn filtered_videos(&self) -> Vec<Video> {
        let q = self.filter.query.trim().to_string();
        let max_hours = self.filter.age.max_hours();
        let now = Utc::now();

        let mut list: Vec<Video> = self
            .videos
            .iter()
            .filter(|v| {
                if self.favorites_only {
                    self.is_favorite_channel(&v.channel_id)
                } else {
                    true
                }
            })
            .filter(|v| match &self.active_channel_filter {
                Some((ch_id, _)) => v.channel_id == *ch_id,
                None => true,
            })
            .filter(|v| match &self.active_language_filter {
                Some(lang) => v.language.eq_ignore_ascii_case(lang),
                None => true,
            })
            .filter(|v| {
                v.outlier_score >= self.filter.min_outlier_score
                    && (self.filter.max_outlier_score >= crate::models::FILTER_MAX_OUTLIER
                        || v.outlier_score <= self.filter.max_outlier_score)
            })
            .filter(|v| {
                v.views >= self.filter.min_views
                    && (self.filter.max_views >= crate::models::FILTER_MAX_VIEWS
                        || v.views <= self.filter.max_views)
            })
            .filter(|v| {
                (self.filter.min_duration_sec == 0
                    || v.duration_sec >= self.filter.min_duration_sec)
                    && (self.filter.max_duration_sec >= crate::models::FILTER_MAX_DURATION_SEC
                        || v.duration_sec <= self.filter.max_duration_sec)
            })
            .filter(|v| self.filter.duration.matches(v.duration_sec))
            .filter(|v| match self.filter.format {
                FormatFilter::All => true,
                FormatFilter::LongForm => !v.is_short,
                FormatFilter::Shorts => v.is_short,
            })
            .filter(|v| match max_hours {
                Some(limit) => (now - v.published_at).num_seconds() as f64 / 3600.0 <= limit,
                None => true,
            })
            .filter(|v| {
                q.is_empty() || matches_search_query(&v.title, &v.channel_title, &q)
            })
            .cloned()
            .collect();

        match self.filter.sort {
            SortField::OutlierScore => {
                list.sort_by(|a, b| {
                    b.outlier_score
                        .partial_cmp(&a.outlier_score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            SortField::Vph => {
                list.sort_by(|a, b| {
                    b.vph
                        .partial_cmp(&a.vph)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            SortField::Views => list.sort_by(|a, b| b.views.cmp(&a.views)),
            SortField::PublishedAt => list.sort_by(|a, b| b.published_at.cmp(&a.published_at)),
            SortField::Channel => {
                list.sort_by(|a, b| a.channel_title.to_ascii_lowercase().cmp(&b.channel_title.to_ascii_lowercase()))
            }
            SortField::Language => {
                list.sort_by(|a, b| a.language.cmp(&b.language))
            }
        }

        if self.filter.sort_asc {
            list.reverse();
        }

        list
    }

    pub fn open_url_safely(&self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = open_official_youtube_url(raw_url) {
            window.push_notification(
                Notification::new().title("Blocked URL").message(err.to_string()),
                cx,
            );
        }
    }

    /// Launch the ephemeral in-app WebView2 YouTube player (Beta) for a video URL.
    /// Zero idle cost: runs in a child process and closes automatically on end or Esc/close.
    pub fn play_video_in_app(&self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = crate::security::validate_official_youtube_url(raw_url) {
            window.push_notification(
                Notification::new().title("Blocked URL").message(err.to_string()),
                cx,
            );
            return;
        }
        let Some(video_id) = crate::security::extract_youtube_video_id(raw_url) else {
            window.push_notification(
                Notification::warning("This link is not a valid YouTube video URL."),
                cx,
            );
            return;
        };
        if let Err(err) = crate::player::spawn_video_player(&video_id) {
            crate::logger::warn(format!(
                "Failed to spawn WebView2 player ({err}); falling back to browser"
            ));
            self.open_url_safely(raw_url, window, cx);
        }
    }

    /// Expand the sidebar after a 300ms sustained hover; collapse immediately on leave.
    pub fn on_sidebar_hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.sidebar_hover_seq = self.sidebar_hover_seq.wrapping_add(1);
        let seq = self.sidebar_hover_seq;

        if !hovered {
            if self.sidebar_expanded {
                self.sidebar_expanded = false;
                cx.notify();
            }
            return;
        }

        if self.sidebar_expanded {
            return;
        }

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.sidebar_hover_seq == seq {
                    app.sidebar_expanded = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Automatically fetch ~100 more videos when the user scrolls within
    /// 50 videos of the bottom of the feed.
    pub fn maybe_fetch_more_on_scroll(&mut self, remaining_videos: usize, cx: &mut Context<Self>) {
        if remaining_videos > 50 || self.is_syncing || self.is_fetching_more {
            return;
        }
        if self.settings.youtube_api_key.trim().is_empty() {
            return;
        }
        let remaining_quota = 10_000u32.saturating_sub(self.settings.api_quota_used_today);
        if remaining_quota < 110 {
            return;
        }

        self.is_fetching_more = true;
        let runtime = self.runtime.clone();
        let api_key = self.settings.youtube_api_key.clone();
        let query = self.filter.query.trim().to_string();
        let languages = self.settings.selected_languages.clone();
        let window_n = self.settings.baseline_window_n;
        let short_thresh = self.settings.short_duration_threshold_sec;
        let mut db = self.db.clone();
        let already_used = self.settings.api_quota_used_today;
        let batch_budget = remaining_quota.min(350);
        let skip_ids = self.db.recently_synced_channel_ids(Utc::now(), 24, 168);
        let topic_cursor = self.settings.scrape_topic_cursor;
        let cat_cursor = self.settings.scrape_category_cursor;

        cx.spawn(async move |this, cx| {
            let result = runtime
                .spawn(async move {
                    let api = YouTubeDataApiSource::new(api_key);
                    let (channels, videos, spent, next_topic, next_cat) = if !query.is_empty() {
                        let (c, v, s) = api
                            .search_topic_fast(&query, batch_budget, window_n, &languages)
                            .await?;
                        (c, v, s, topic_cursor, cat_cursor)
                    } else {
                        let (c, v, out) = api
                            .discover_outliers_with_quota(
                                "",
                                batch_budget,
                                window_n,
                                &languages,
                                &skip_ids,
                                topic_cursor,
                                cat_cursor,
                            )
                            .await?;
                        (
                            c,
                            v,
                            out.quota_used,
                            out.next_topic_cursor,
                            out.next_category_cursor,
                        )
                    };

                    let now = Utc::now();
                    let mut by_channel: std::collections::HashMap<String, Vec<Video>> =
                        std::collections::HashMap::new();
                    for v in videos {
                        if crate::youtube::is_allowed_language(&v.language, &languages) {
                            by_channel.entry(v.channel_id.clone()).or_default().push(v);
                        }
                    }
                    for mut ch in channels {
                        if let Some(mut ch_videos) = by_channel.remove(&ch.channel_id) {
                            let (long_med, short_med, early_vph) = recompute_channel_metrics(
                                &mut ch_videos,
                                window_n,
                                short_thresh,
                                now,
                            );
                            ch.median_long_views = long_med;
                            ch.median_short_views = short_med;
                            ch.early_vph_median = early_vph;
                            ch.last_synced_at = Some(now);
                            let _ = db.upsert_channel(&ch);
                            for v in &ch_videos {
                                let _ = db.upsert_video(v);
                                let _ = db.insert_snapshot(
                                    &v.video_id,
                                    now,
                                    v.views,
                                    v.likes,
                                    v.comments,
                                );
                            }
                        }
                    }
                    Ok::<(Database, u32, usize, usize), crate::youtube::YouTubeError>((
                        db,
                        already_used.saturating_add(spent),
                        next_topic,
                        next_cat,
                    ))
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.is_fetching_more = false;
                if let Ok(Ok((updated_db, new_quota, next_topic, next_cat))) = result {
                    app.db = updated_db;
                    app.settings.api_quota_used_today = new_quota.min(10_000);
                    app.settings.scrape_topic_cursor = next_topic;
                    app.settings.scrape_category_cursor = next_cat;
                    let _ = app.db.save_settings(&app.settings);
                    app.reload_from_db();
                    app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load_more_cards(&mut self, cx: &mut Context<Self>) {
        self.visible_card_count = self.visible_card_count.saturating_add(24);
        self.prefetch_thumbnails(cx);
        cx.notify();
    }

    pub fn load_all_cards(&mut self, total: usize, cx: &mut Context<Self>) {
        self.visible_card_count = total.max(24);
        self.prefetch_thumbnails(cx);
        cx.notify();
    }

    /// Resolve VLC executable from PATH or standard Windows install directories.
    fn resolve_vlc_path() -> Option<PathBuf> {
        if let Some(p) = crate::youtube::find_in_path("vlc") {
            return Some(p);
        }
        #[cfg(windows)]
        {
            for candidate in [
                r"C:\Program Files\VideoLAN\VLC\vlc.exe",
                r"C:\Program Files (x86)\VideoLAN\VLC\vlc.exe",
            ] {
                let p = PathBuf::from(candidate);
                if p.is_file() {
                    return Some(p);
                }
            }
            if let Some(local) = dirs::data_local_dir() {
                let p = local.join("Programs").join("VideoLAN").join("VLC").join("vlc.exe");
                if p.is_file() {
                    return Some(p);
                }
            }
            if let Some(home) = dirs::home_dir() {
                let scoop = home.join("scoop").join("apps").join("vlc").join("current").join("vlc.exe");
                if scoop.is_file() {
                    return Some(scoop);
                }
            }
        }
        None
    }

    /// Resolve mpv executable from PATH or common Windows install directories.
    fn resolve_mpv_path() -> Option<PathBuf> {
        if let Some(p) = crate::youtube::find_in_path("mpv") {
            return Some(p);
        }
        #[cfg(windows)]
        {
            if let Some(home) = dirs::home_dir() {
                for p in [
                    home.join("scoop").join("shims").join("mpv.exe"),
                    home.join("scoop").join("apps").join("mpv").join("current").join("mpv.exe"),
                ] {
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            let p = PathBuf::from(r"C:\Program Files\mpv\mpv.exe");
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }

    /// Open an official YouTube video URL safely in the default browser (or mpv if installed).
    pub fn stream_video_safely(&self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let valid = match validate_official_youtube_url(raw_url) {
            Ok(url) => url,
            Err(err) => {
                window.push_notification(
                    Notification::new().title("Blocked URL").message(err.to_string()),
                    cx,
                );
                return;
            }
        };

        let url_str = valid.to_string();

        // Optional mpv playback if present on the machine.
        if let Some(mpv) = Self::resolve_mpv_path() {
            let mut cmd = std::process::Command::new(mpv);
            cmd.arg("--force-window=immediate")
                .arg("--title=OuTube Player")
                .arg(&url_str)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt as _;
                cmd.creation_flags(0x08000000);
            }
            if cmd.spawn().is_ok() {
                window.push_notification("Opening in mpv…", cx);
                return;
            }
        }

        // Open official YouTube URL in the default browser.
        self.open_url_safely(&url_str, window, cx);
    }

    pub fn copy_url_with_feedback(&self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        match validate_official_youtube_url(raw_url) {
            Ok(valid) => {
                cx.write_to_clipboard(ClipboardItem::new_string(valid.to_string()));
                window.push_notification("Copied official YouTube URL", cx);
            }
            Err(err) => {
                window.push_notification(
                    Notification::new().title("Invalid URL").message(err.to_string()),
                    cx,
                );
            }
        }
    }

    /// Filter the feed to show all tracked videos & outliers for a specific channel.
    /// If we only have a couple videos cached for that channel and an API key is set,
    /// fetch its recent uploads automatically so you see its other videos too.
    pub fn view_channel_videos(
        &mut self,
        channel_id: String,
        channel_title: String,
        cx: &mut Context<Self>,
    ) {
        self.active_section = NavSection::OutliersFeed;
        self.active_channel_filter = Some((channel_id.clone(), channel_title.clone()));
        self.filter.min_outlier_score = 0.0;
        let cached_count = self
            .videos
            .iter()
            .filter(|v| v.channel_id == channel_id)
            .count();
        cx.notify();

        if cached_count <= 2 && !self.is_syncing && !self.settings.youtube_api_key.trim().is_empty() {
            self.fetch_single_channel_now(channel_id, channel_title, cx);
        }
    }

    pub fn clear_channel_filter(&mut self, cx: &mut Context<Self>) {
        self.active_channel_filter = None;
        cx.notify();
    }

    fn fetch_single_channel_now(
        &mut self,
        channel_id: String,
        channel_title: String,
        cx: &mut Context<Self>,
    ) {
        self.is_syncing = true;
        self.sync_progress = 0.25;
        cx.notify();

        let runtime = self.runtime.clone();
        let settings_snapshot = self.settings.clone();
        let mut db = self.db.clone();
        let window_n = self.settings.baseline_window_n;
        let short_thresh = self.settings.short_duration_threshold_sec;

        cx.spawn(async move |this, cx| {
            let result = runtime
                .spawn(async move {
                    let api = YouTubeDataApiSource::new(settings_snapshot.youtube_api_key);
                    let now = Utc::now();
                    let mut ch = Channel {
                        channel_id,
                        title: channel_title,
                        handle: String::new(),
                        median_long_views: 0.0,
                        median_short_views: 0.0,
                        early_vph_median: 0.0,
                        last_synced_at: Some(now),
                        etag: None,
                        notes: String::new(),
                        subscriber_count: None,
                    };
                    let fetched = api.fetch_channel_videos(&ch, window_n).await?;
                    ch.title = fetched.channel_title;
                    ch.handle = fetched.channel_handle;
                    ch.subscriber_count = fetched.subscriber_count;
                    ch.etag = fetched.etag;

                    let mut videos = fetched.videos;
                    let (long_med, short_med, early_vph) =
                        recompute_channel_metrics(&mut videos, window_n, short_thresh, now);
                    ch.median_long_views = long_med;
                    ch.median_short_views = short_med;
                    ch.early_vph_median = early_vph;

                    let _ = db.upsert_channel(&ch);
                    for v in &videos {
                        let _ = db.upsert_video(v);
                        let _ = db.insert_snapshot(&v.video_id, now, v.views, v.likes, v.comments);
                    }
                    Ok::<(Database, u32), crate::youtube::YouTubeError>((db, fetched.quota_units_used))
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.is_syncing = false;
                app.sync_progress = 0.0;
                if let Ok(Ok((updated_db, spent))) = result {
                    app.db = updated_db;
                    app.settings.api_quota_used_today =
                        app.settings.api_quota_used_today.saturating_add(spent).min(10_000);
                    let _ = app.db.save_settings(&app.settings);
                    app.reload_from_db();
                    app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                    if let Some(first) = app.filtered_videos().first() {
                        app.select_video(first.video_id.clone(), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn add_channel_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.add_channel_input.read(cx).value().trim().to_string();
        if query.is_empty() {
            window.push_notification("Type a channel name (e.g. MrBeast) or channel ID", cx);
            return;
        }
        self.add_channel_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        // If the user has an API key, resolve by name/handle and fetch real outliers immediately.
        if !self.settings.youtube_api_key.trim().is_empty() {
            self.is_syncing = true;
            self.sync_progress = 0.15;
            window.push_notification(
                Notification::info(format!(
                    "Searching channel \"{query}\" — it will be automatically tracked in Channels."
                )),
                cx,
            );
            cx.notify();

            let runtime = self.runtime.clone();
            let api_key = self.settings.youtube_api_key.clone();
            let mut db = self.db.clone();
            let window_n = self.settings.baseline_window_n;
            let short_thresh = self.settings.short_duration_threshold_sec;

            cx.spawn(async move |this, cx| {
                let result = runtime
                    .spawn(async move {
                        let api = YouTubeDataApiSource::new(api_key);
                        let mut ch = api.resolve_channel_by_query(&query).await?;
                        let fetched = api.fetch_channel_videos(&ch, window_n).await?;
                        let now = Utc::now();
                        ch.title = fetched.channel_title;
                        ch.handle = fetched.channel_handle;
                        ch.etag = fetched.etag;
                        ch.last_synced_at = Some(now);

                        let mut videos = fetched.videos;
                        let (long_med, short_med, early_vph) =
                            recompute_channel_metrics(&mut videos, window_n, short_thresh, now);
                        ch.median_long_views = long_med;
                        ch.median_short_views = short_med;
                        ch.early_vph_median = early_vph;

                        let _ = db.upsert_channel(&ch);
                        for v in &videos {
                            let _ = db.upsert_video(v);
                            let _ = db.insert_snapshot(
                                &v.video_id,
                                now,
                                v.views,
                                v.likes,
                                v.comments,
                            );
                        }
                        Ok::<(Database, Channel, u32), crate::youtube::YouTubeError>((
                            db,
                            ch,
                            api.quota_used(),
                        ))
                    })
                    .await;

                let _ = this.update(cx, |app, cx| {
                    app.is_syncing = false;
                    app.sync_progress = 0.0;
                    if let Ok(Ok((updated_db, ch, spent))) = result {
                        app.db = updated_db;
                        app.settings.api_quota_used_today =
                            app.settings.api_quota_used_today.saturating_add(spent).min(10_000);
                        let _ = app.db.save_settings(&app.settings);
                        app.active_channel_filter = Some((ch.channel_id, ch.title));
                        app.active_section = NavSection::OutliersFeed;
                        app.filter.min_outlier_score = 0.0;
                        app.reload_from_db();
                        app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                        if let Some(first) = app.filtered_videos().first() {
                            app.select_video(first.video_id.clone(), cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }

        // Without an API key, store direct UC... IDs for RSS syncing.
        let ch = Channel {
            channel_id: query.clone(),
            title: query,
            handle: String::new(),
            median_long_views: 0.0,
            median_short_views: 0.0,
            early_vph_median: 0.0,
            last_synced_at: None,
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        };
        if let Err(err) = self.db.upsert_channel(&ch) {
            window.push_notification(Notification::new().title("DB Error").message(err.to_string()), cx);
            return;
        }
        self.reload_from_db();
        window.push_notification("Channel added (add an API key to search by name)", cx);
        cx.notify();
    }

    pub fn remove_channel(&mut self, channel_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = self.db.delete_channel(channel_id) {
            window.push_notification(Notification::new().title("DB Error").message(err.to_string()), cx);
            return;
        }
        self.reload_from_db();
        window.push_notification("Channel removed", cx);
        cx.notify();
    }

    pub fn open_external_setup_url(&self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        const ALLOWED_SETUP_HOSTS: &[&str] = &["console.cloud.google.com"];
        let Ok(parsed) = url::Url::parse(raw_url) else {
            return;
        };
        let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        if parsed.scheme() != "https" || !ALLOWED_SETUP_HOSTS.contains(&host.as_str()) {
            window.push_notification(
                Notification::new().title("Blocked URL").message("Only official Google Cloud Console URLs are allowed."),
                cx,
            );
            return;
        }
        if let Err(err) = open::that(parsed.as_str()) {
            window.push_notification(
                Notification::new().title("Browser error").message(err.to_string()),
                cx,
            );
        }
    }

    pub fn save_api_key_and_launch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.yt_api_key_input.read(cx).value().trim().to_string();
        if key.is_empty() {
            window.push_notification(
                Notification::warning("Paste your YouTube Data API v3 key, or click Skip for now."),
                cx,
            );
            return;
        }
        self.settings.youtube_api_key = key;
        match self.db.save_settings(&self.settings) {
            Ok(()) => {
                self.show_onboarding = false;
                window.push_notification("API key saved — validating…", cx);
                self.validate_youtube_key(cx);
            }
            Err(err) => {
                window.push_notification(
                    Notification::new().title("Save failed").message(err.to_string()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn save_settings_from_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.youtube_api_key = self.yt_api_key_input.read(cx).value().trim().to_string();
        self.settings.ai_base_url = self.ai_base_url_input.read(cx).value().trim().to_string();
        self.settings.ai_model = self.ai_model_input.read(cx).value().trim().to_string();
        self.settings.ai_api_key = self.ai_api_key_input.read(cx).value().trim().to_string();
        self.settings.local_ai_base_url = self.local_ai_base_url_input.read(cx).value().trim().to_string();
        self.settings.local_ai_model = self.local_ai_model_input.read(cx).value().trim().to_string();

        match self.db.save_settings(&self.settings) {
            Ok(()) => {
                window.push_notification("Settings saved — validating keys…", cx);
                if !self.settings.youtube_api_key.trim().is_empty() {
                    self.validate_youtube_key(cx);
                }
                if !self.settings.ai_base_url.trim().is_empty()
                    && (!self.settings.ai_api_key.trim().is_empty()
                        || self.settings.ai_base_url.contains("localhost")
                        || self.settings.ai_base_url.contains("127.0.0.1"))
                {
                    self.validate_ai_key_and_load_models(cx);
                }
            }
            Err(err) => {
                window.push_notification(Notification::new().title("Save failed").message(err.to_string()), cx)
            }
        }
        cx.notify();
    }

    /// Validate the YouTube Data API v3 key asynchronously via `i18nLanguages` (1 quota unit).
    pub fn validate_youtube_key(&mut self, cx: &mut Context<Self>) {
        let key = self.yt_api_key_input.read(cx).value().trim().to_string();
        if key.is_empty() {
            self.yt_key_status = Some(Err("Enter a YouTube Data API v3 key first.".to_string()));
            cx.notify();
            return;
        }
        self.is_validating_yt_key = true;
        self.yt_key_status = None;
        let runtime = self.runtime.clone();
        let key_for_save = key.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = runtime
                .spawn(async move { crate::youtube::validate_youtube_api_key(&key).await })
                .await
                .unwrap_or_else(|e| Err(format!("Task failed: {e}")));
            let _ = this.update(cx, |app, cx| {
                app.is_validating_yt_key = false;
                if res.is_ok() {
                    app.settings.youtube_api_key = key_for_save;
                    let _ = app.db.save_settings(&app.settings);
                }
                app.yt_key_status = Some(res.map(|()| "Valid YouTube Data API v3 key (saved)".to_string()));
                cx.notify();
            });
        })
        .detach();
    }

    /// Validate the primary AI endpoint + API key via `GET /models` and populate
    /// the model dropdown without auto-forcing any hardcoded model.
    pub fn validate_ai_key_and_load_models(&mut self, cx: &mut Context<Self>) {
        let base_url = self.ai_base_url_input.read(cx).value().trim().to_string();
        let api_key = self.ai_api_key_input.read(cx).value().trim().to_string();
        if base_url.is_empty() {
            self.ai_key_status = Some(Err("Enter a Base URL first.".to_string()));
            cx.notify();
            return;
        }
        self.is_validating_ai_key = true;
        self.ai_key_status = None;
        let runtime = self.runtime.clone();
        let base_for_save = base_url.clone();
        let key_for_save = api_key.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = runtime
                .spawn(async move { crate::ai::validate_and_list_models(&base_url, &api_key).await })
                .await
                .map_err(|e| format!("Task failed: {e}"))
                .and_then(|inner| inner.map_err(|e| e.to_string()));
            let _ = this.update(cx, |app, cx| {
                app.is_validating_ai_key = false;
                match res {
                    Ok(models) => {
                        app.settings.ai_base_url = base_for_save;
                        app.settings.ai_api_key = key_for_save;
                        let _ = app.db.save_settings(&app.settings);
                        let count = models.len();
                        app.available_ai_models = models;
                        app.ai_key_status = Some(Ok(format!(
                            "Valid & saved — {count} model{} available. Select one below.",
                            if count == 1 { "" } else { "s" }
                        )));
                    }
                    Err(err) => {
                        app.available_ai_models.clear();
                        app.ai_key_status = Some(Err(err));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn choose_sync_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Run rfd::FileDialog off the GPUI main thread to avoid nested Win32 message-loop
        // RefCell double-borrow panics inside Window::draw / async_context.
        let runtime = self.runtime.clone();
        let current_db = self.db.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = runtime
                .spawn(async move {
                    tokio::task::spawn_blocking(move || {
                        let folder = rfd::FileDialog::new().pick_folder()?;
                        let db_path = folder.join(DEFAULT_DB_FILENAME);
                        let switched_existing = db_path.exists();
                        let result = if switched_existing {
                            match Database::open(db_path.clone()) {
                                Ok(opened) => {
                                    Database::remember_path(&db_path);
                                    Ok(opened)
                                }
                                Err(err) => Err(err),
                            }
                        } else {
                            let mut db = current_db;
                            db.move_to_path(&db_path)
                        };
                        Some((db_path, switched_existing, result))
                    })
                    .await
                })
                .await;

            let Ok(Ok(Some((db_path, switched_existing, result)))) = outcome else {
                return;
            };

            let _ = this.update_in(cx, |app, window, cx| match result {
                Ok(target_db) => {
                    app.db = target_db;
                    app.reload_from_db();
                    app.settings = app
                        .db
                        .load_settings()
                        .unwrap_or_else(|_| app.settings.clone());
                    app.scan_local_image_cache();
                    app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                    let msg = if switched_existing {
                        format!("Switched to existing database at {}", db_path.display())
                    } else {
                        format!("Database moved to {}", db_path.display())
                    };
                    crate::logger::info(&msg);
                    window.push_notification(msg, cx);
                    cx.notify();
                }
                Err(err) => {
                    crate::logger::error(format!("Move/switch folder error: {err}"));
                    window.push_notification(
                        Notification::new()
                            .title("Move folder error")
                            .message(err.to_string()),
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    pub fn link_old_database(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Run rfd::FileDialog off the GPUI main thread to avoid nested Win32 message-loop
        // RefCell double-borrow panics inside Window::draw / async_context.
        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = runtime
                .spawn(async move {
                    tokio::task::spawn_blocking(move || {
                        let path = rfd::FileDialog::new()
                            .set_title("Link Old Database / Backup")
                            .add_filter("SQLite database / backup", &["db", "sqlite", "sqlite3", "bak"])
                            .add_filter("All files", &["*"])
                            .pick_file()?;

                        // Validate SQLite 3 magic header before opening so we never clobber or
                        // initialize a non-database file.
                        let is_sqlite = std::fs::File::open(&path)
                            .and_then(|mut f| {
                                use std::io::Read as _;
                                let mut header = [0u8; 16];
                                f.read_exact(&mut header)?;
                                Ok(header == *b"SQLite format 3\0")
                            })
                            .unwrap_or(false);
                        if !is_sqlite {
                            return Some((
                                path,
                                Err(crate::db::DbError::Io(std::io::Error::new(
                                    std::io::ErrorKind::InvalidData,
                                    "Selected file is not a valid SQLite 3 database (.db).",
                                ))),
                            ));
                        }

                        let res = Database::open(path.clone()).map(|db| {
                            Database::remember_path(&path);
                            db
                        });
                        Some((path, res))
                    })
                    .await
                })
                .await;

            let Ok(Ok(Some((path, result)))) = outcome else {
                return;
            };

            let _ = this.update_in(cx, |app, window, cx| match result {
                Ok(opened_db) => {
                    app.db = opened_db;
                    app.reload_from_db();
                    app.settings = app
                        .db
                        .load_settings()
                        .unwrap_or_else(|_| app.settings.clone());
                    app.scan_local_image_cache();
                    app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                    let msg = format!(
                        "Linked database {} ({} channels, {} videos)",
                        path.display(),
                        app.channels.len(),
                        app.videos.len()
                    );
                    crate::logger::info(&msg);
                    window.push_notification(msg, cx);
                    cx.notify();
                }
                Err(err) => {
                    crate::logger::error(format!("Link old database error: {err}"));
                    window.push_notification(
                        Notification::new()
                            .title("Failed to link database")
                            .message(err.to_string()),
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    pub fn backup_db_snapshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let runtime = self.runtime.clone();
        let current_db = self.db.clone();
        cx.spawn_in(window, async move |_this, cx| {
            let outcome = runtime
                .spawn(async move {
                    tokio::task::spawn_blocking(move || {
                        let dest = rfd::FileDialog::new()
                            .set_file_name("yt_outlier_radar_backup.db")
                            .save_file()?;
                        Some(current_db.backup_snapshot(&dest))
                    })
                    .await
                })
                .await;
            let Ok(Ok(Some(result))) = outcome else {
                return;
            };
            let _ = cx.update(|window, cx| match result {
                Ok(()) => window.push_notification("Backup snapshot exported", cx),
                Err(err) => {
                    window.push_notification(
                        Notification::new()
                            .title("Backup failed")
                            .message(err.to_string()),
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    pub fn vacuum_db(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.db.vacuum() {
            Ok(bytes) => {
                self.db_size_bytes = bytes;
                window.push_notification(format!("Vacuum complete ({} KB)", bytes / 1024), cx);
            }
            Err(err) => {
                window.push_notification(Notification::new().title("Vacuum failed").message(err.to_string()), cx)
            }
        }
        cx.notify();
    }

    /// Calculate the exact API quota units allowed for the next scrape
    /// based on `scrape_quota_percent` (default: 25% of remaining quota).
    pub fn scrape_budget_units(&self) -> u32 {
        let remaining = 10_000u32.saturating_sub(self.settings.api_quota_used_today);
        let pct = self.settings.scrape_quota_percent.clamp(5, 100) as f64 / 100.0;
        ((remaining as f64 * pct).round() as u32).min(remaining)
    }

    pub fn cancel_active_scrape(&mut self, cx: &mut Context<Self>) {
        self.cancel_scrape = true;
        if let Some(ref token) = self.scrape_cancel_token {
            token.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.scrape_cancel_token = None;
        self.is_syncing = false;
        self.sync_progress = 0.0;
        self.sync_eta_secs = None;
        self.scrape_phase.clear();
        cx.notify();
    }

    pub fn dismiss_scrape_error(&mut self, cx: &mut Context<Self>) {
        self.scrape_error = None;
        cx.notify();
    }

    pub fn copy_scrape_error(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(err) = self.scrape_error.clone() {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(err));
            window.push_notification(
                Notification::success("Scrape error details copied to clipboard."),
                cx,
            );
        }
    }

    pub fn ensure_daily_quota_fresh(&mut self) {
        if self.settings.ensure_quota_fresh(Utc::now()) {
            self.save_settings_async();
        }
    }

    pub fn trigger_quota_scrape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_daily_quota_fresh();
        if self.is_syncing {
            return;
        }
        let remaining = 10_000u32.saturating_sub(self.settings.api_quota_used_today);
        let search_query = self.search_input.read(cx).value().trim().to_string();
        let is_topic_search = !search_query.is_empty();

        if is_topic_search && (remaining < 101 || self.settings.youtube_api_key.trim().is_empty()) {
            let msg = if self.settings.youtube_api_key.trim().is_empty() {
                "Add a YouTube Data API v3 key in Settings → API to search."
            } else {
                "Daily YouTube API quota exhausted. Wait for the midnight PT reset to search again."
            };
            window.push_notification(Notification::warning(msg), cx);
            return;
        }

        if self.settings.youtube_api_key.trim().is_empty() {
            window.push_notification(
                Notification::warning("Add a YouTube Data API v3 key in Settings before scraping."),
                cx,
            );
            return;
        }
        if remaining < 10 {
            self.probe_live_quota_async(cx);
            window.push_notification(
                Notification::warning("Local quota shows exhausted — running a 1-unit live check with YouTube now."),
                cx,
            );
            return;
        }
        let budget = self.scrape_budget_units().max(10.min(remaining));

        if let Some(ref prev_token) = self.scrape_cancel_token {
            prev_token.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let cancel_token = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_token_bg = cancel_token.clone();

        self.is_syncing = true;
        self.cancel_scrape = false;
        self.scrape_cancel_token = Some(cancel_token);
        self.sync_progress = 0.05;
        self.sync_eta_secs = None;
        self.sync_loaded_count = 0;
        self.sync_updated_count = 0;
        self.sync_started_at = Some(std::time::Instant::now());
        self.scrape_phase = "Loading recently synced channels…".to_string();
        self.scrape_error = None;
        crate::logger::notify_os(
            "OuTube Scraping Started",
            format!("Scraping in the background (budget: {budget} quota units)."),
        );
        cx.notify();

        let runtime = self.runtime.clone();
        let api_key = self.settings.youtube_api_key.clone();
        let search_query = self.search_input.read(cx).value().trim().to_string();
        let is_topic_search = !search_query.is_empty();
        let niche = if is_topic_search {
            search_query
        } else {
            self.settings.target_niche.clone()
        };
        let window_n = self.settings.baseline_window_n;
        let short_thresh = self.settings.short_duration_threshold_sec;
        let languages = self.settings.selected_languages.clone();
        let already_used = self.settings.api_quota_used_today;
        let tracked_channels: Vec<Channel> = self
            .channels
            .iter()
            .filter(|ch| !ch.channel_id.ends_with("_demo"))
            .cloned()
            .collect();
        let favorite_ids = self.settings.favorite_channel_ids.clone();
        let db_for_skip = self.db.clone();
        let start_topic_cursor = self.settings.scrape_topic_cursor;
        let start_cat_cursor = self.settings.scrape_category_cursor;
        self.show_scrape_dialog = false;

        // Unified live streaming channel: (optional channel, videos, spent_quota, done_steps, total_steps)
        let (tx, mut rx) =
            tokio::sync::mpsc::unbounded_channel::<(Option<Channel>, Vec<Video>, u32, usize, usize)>();
        let tx_bg = tx.clone();
        let (cursor_tx, mut cursor_rx) = tokio::sync::mpsc::unbounded_channel::<(usize, usize)>();

        let languages_bg = languages.clone();
        let api_key_bg = api_key.clone();
        let (quota_hit_tx, mut quota_hit_rx) = tokio::sync::mpsc::unbounded_channel::<bool>();
        let (err_tx, mut err_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let (phase_tx, mut phase_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let err_tx_db = err_tx.clone();
        runtime.spawn(async move {
            crate::logger::info(format!(
                "Scrape started: budget={budget} units, topic_search={is_topic_search}, niche='{niche}', tracked_channels={}",
                tracked_channels.len()
            ));
            let _ = phase_tx.send("Loading recently synced channels…".to_string());
            // Query recently synced channels on Tokio's blocking pool so neither the UI thread
            // nor async HTTP worker threads are ever stalled by SQLite locks.
            let mut skip_ids_bg = tokio::task::spawn_blocking(move || {
                db_for_skip.recently_synced_channel_ids(Utc::now(), 24, 168)
            })
            .await
            .unwrap_or_default();
            crate::logger::info(format!(
                "Scrape skip list loaded: {} recently synced channels",
                skip_ids_bg.len()
            ));
            let api = YouTubeDataApiSource::new(api_key);
            // Scale timeout generously with selected quota budget (up to 20 min for a full 10K scrape)
            let timeout_secs = (180u64 + (budget as u64 / 10)).clamp(180, 1200);
            let cancel_for_timeout = cancel_token_bg.clone();
            let err_tx_inner = err_tx.clone();
            let phase_tx_inner = phase_tx.clone();
            let run_result = tokio::time::timeout(std::time::Duration::from_secs(timeout_secs), async move {
                // Cap priority-channel refresh to <= 30% of budget so large tracked lists never starve new discovery
                let priority_budget = ((budget as f32) * 0.30).round() as u32;
                let mut priority_channels = tracked_channels;
                priority_channels.sort_by_key(|ch| {
                    if favorite_ids.iter().any(|id| id == &ch.channel_id) {
                        0u8
                    } else {
                        1u8
                    }
                });
                let total_priority = priority_channels.len();
                let est_priority_channels = ((priority_budget / 3).max(1) as usize).min(total_priority.max(1));
                let mut extra_spent = 0u32;
                let mut done_priority = 0usize;
                let mut priority_failures = 0usize;

                // Concurrent waves of 8 instead of sequential loop
                for chunk in priority_channels.chunks(8) {
                    if cancel_for_timeout.load(std::sync::atomic::Ordering::Relaxed) {
                        crate::logger::info("Scrape cancelled during priority phase");
                        return;
                    }
                    if extra_spent >= priority_budget {
                        break;
                    }
                    let _ = phase_tx_inner.send(format!(
                        "Refreshing tracked channels ({}/{est_priority_channels})…",
                        done_priority.min(est_priority_channels)
                    ));
                    let mut join_set = tokio::task::JoinSet::new();
                    for ch in chunk {
                        if extra_spent >= priority_budget {
                            break;
                        }
                        let is_fav = favorite_ids.iter().any(|id| id == &ch.channel_id);
                        let fetch_count = if is_fav {
                            window_n.saturating_add(50)
                        } else {
                            window_n.saturating_add(10)
                        };
                        let ch_clone = ch.clone();
                        let k = api_key_bg.clone();
                        join_set.spawn(async move {
                            let client = YouTubeDataApiSource::new(k);
                            let res = client.fetch_channel_videos(&ch_clone, fetch_count).await;
                            (ch_clone, res)
                        });
                    }
                    while let Some(joined) = join_set.join_next().await {
                        if cancel_for_timeout.load(std::sync::atomic::Ordering::Relaxed) {
                            return;
                        }
                        let Ok((ch, res)) = joined else {
                            priority_failures += 1;
                            continue;
                        };
                        done_priority += 1;
                        let total_steps = budget.max(1) as usize;
                        match res {
                            Ok(fetched) => {
                                extra_spent = extra_spent.saturating_add(fetched.quota_units_used);
                                let step = extra_spent.min(budget.max(1)) as usize;
                                if !fetched.not_modified && !fetched.videos.is_empty() {
                                    let mut updated = ch;
                                    updated.title = fetched.channel_title;
                                    updated.handle = fetched.channel_handle;
                                    updated.subscriber_count = fetched.subscriber_count.or(updated.subscriber_count);
                                    updated.etag = fetched.etag;
                                    let _ = tx_bg.send((
                                        Some(updated),
                                        fetched.videos,
                                        extra_spent,
                                        step,
                                        total_steps,
                                    ));
                                } else {
                                    let _ = tx_bg.send((None, Vec::new(), extra_spent, step, total_steps));
                                }
                            }
                            Err(crate::youtube::YouTubeError::QuotaExceeded) => {
                                crate::logger::warn("Scrape stopped in priority phase: YouTube daily quota exceeded");
                                let _ = err_tx_inner.send(
                                    "YouTube daily API quota exceeded (10,000 units used). Wait until midnight Pacific Time to scrape again.".to_string(),
                                );
                                let _ = quota_hit_tx.send(true);
                                return;
                            }
                            Err(err) => {
                                priority_failures += 1;
                                let msg = format!("Channel refresh failed ({}): {err}", ch.title);
                                crate::logger::warn(&msg);
                                if priority_failures <= 5 {
                                    let _ = err_tx_inner.send(msg);
                                }
                                let step = extra_spent.min(budget.max(1)) as usize;
                                let _ = tx_bg.send((None, Vec::new(), extra_spent, step, total_steps));
                            }
                        }
                    }
                }
                if priority_failures > 5 {
                    let _ = err_tx_inner.send(format!(
                        "…and {} more channel refresh errors during priority phase.",
                        priority_failures - 5
                    ));
                }
                crate::logger::info(format!(
                    "Scrape priority phase done: checked={done_priority}/{total_priority}, failed={priority_failures}, spent={extra_spent}/{budget}"
                ));

                if cancel_for_timeout.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }

                let remaining_budget = budget.saturating_sub(extra_spent);
                if remaining_budget < 10 {
                    return;
                }

                if is_topic_search {
                    let _ = phase_tx_inner.send(format!("Searching topic \"{niche}\"…"));
                    let (inner_tx, mut inner_rx) =
                        tokio::sync::mpsc::unbounded_channel::<(Channel, Vec<Video>, u32)>();
                    let forward_tx = tx_bg.clone();
                    let total_budget = budget.max(1) as usize;
                    let forwarder = tokio::spawn(async move {
                        while let Some((ch, vids, spent)) = inner_rx.recv().await {
                            let cumulative = extra_spent.saturating_add(spent);
                            let _ = forward_tx.send((
                                Some(ch),
                                vids,
                                cumulative,
                                cumulative.min(budget.max(1)) as usize,
                                total_budget,
                            ));
                        }
                    });
                    match api
                        .search_topic_fast_streaming(&niche, remaining_budget, window_n, &languages_bg, inner_tx)
                        .await
                    {
                        Ok(_) => {}
                        Err(crate::youtube::YouTubeError::QuotaExceeded) => {
                            crate::logger::warn("Topic search stopped: YouTube daily quota exceeded");
                            let _ = err_tx_inner.send(
                                "YouTube daily API quota exceeded during topic search. Wait until midnight Pacific Time.".to_string(),
                            );
                            let _ = quota_hit_tx.send(true);
                        }
                        Err(err) => {
                            let msg = format!("Topic search failed for \"{niche}\": {err}");
                            crate::logger::error(&msg);
                            let _ = err_tx_inner.send(msg);
                        }
                    }
                    let _ = forwarder.await;
                } else {
                    // Auto-continue discovery rounds until target `budget` is actually consumed,
                    // YouTube reports real `QuotaExceeded`, or 3 consecutive rounds yield 0 progress.
                    let mut cur_topic = start_topic_cursor;
                    let mut cur_cat = start_cat_cursor;
                    let mut discovery_spent = 0u32;
                    let mut empty_rounds = 0u8;
                    let mut round_idx = 0usize;

                    while discovery_spent + 10 <= remaining_budget && empty_rounds < 3 {
                        if cancel_for_timeout.load(std::sync::atomic::Ordering::Relaxed) {
                            crate::logger::info("Scrape cancelled before discovery round");
                            break;
                        }
                        round_idx += 1;
                        let _ = phase_tx_inner.send(format!("Discovering outliers (round {round_idx})…"));
                        let round_budget = remaining_budget.saturating_sub(discovery_spent);
                        let (inner_tx, mut inner_rx) = tokio::sync::mpsc::unbounded_channel::<(
                            Option<Channel>,
                            Vec<Video>,
                            u32,
                            usize,
                            usize,
                        )>();
                        let forward_tx = tx_bg.clone();
                        let base_spent = extra_spent.saturating_add(discovery_spent);
                        let total_budget = budget.max(1);
                        let seen_round_channels = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
                        let seen_for_fwd = seen_round_channels.clone();
                        let forwarder = tokio::spawn(async move {
                            while let Some((opt_ch, vids, r_spent, _, _)) = inner_rx.recv().await {
                                if let Some(ref ch) = opt_ch
                                    && let Ok(mut guard) = seen_for_fwd.lock()
                                {
                                    guard.push(ch.channel_id.clone());
                                }
                                let cumulative = base_spent.saturating_add(r_spent);
                                if forward_tx
                                    .send((
                                        opt_ch,
                                        vids,
                                        cumulative,
                                        cumulative.min(total_budget) as usize,
                                        total_budget as usize,
                                    ))
                                    .is_err()
                                {
                                    break;
                                }
                            }
                        });

                        let round_res = api
                            .discover_outliers_streaming(
                                &niche,
                                round_budget,
                                window_n,
                                &languages_bg,
                                &skip_ids_bg,
                                cur_topic,
                                cur_cat,
                                inner_tx,
                            )
                            .await;
                        let _ = forwarder.await;

                        if let Ok(new_ids) = seen_round_channels.lock() {
                            for id in new_ids.iter() {
                                skip_ids_bg.insert(id.clone());
                            }
                        }

                        match round_res {
                            Ok(outcome) => {
                                crate::logger::info(format!(
                                    "Scrape discovery round {round_idx} ok: quota_used={}, next_topic={}, next_cat={}",
                                    outcome.quota_used, outcome.next_topic_cursor, outcome.next_category_cursor
                                ));
                                cur_topic = outcome.next_topic_cursor;
                                cur_cat = outcome.next_category_cursor;
                                let _ = cursor_tx.send((cur_topic, cur_cat));
                                if outcome.quota_used == 0 {
                                    empty_rounds += 1;
                                } else {
                                    empty_rounds = 0;
                                    discovery_spent = discovery_spent.saturating_add(outcome.quota_used);
                                }
                            }
                            Err(crate::youtube::YouTubeError::QuotaExceeded) => {
                                crate::logger::warn("Scrape stopped: YouTube daily quota exceeded");
                                let _ = err_tx_inner.send(
                                    "YouTube daily API quota exceeded (10,000 units used). Wait until midnight Pacific Time to scrape again.".to_string(),
                                );
                                let _ = quota_hit_tx.send(true);
                                break;
                            }
                            Err(err) => {
                                let msg = format!("Discovery round {round_idx} failed: {err}");
                                crate::logger::warn(&msg);
                                let _ = err_tx_inner.send(msg);
                                tracing::warn!(round = round_idx, %err, "discovery round ended early; retrying next round");
                                empty_rounds += 1;
                                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                            }
                        }
                    }
                }
            })
            .await;

            if run_result.is_err() {
                let msg = format!(
                    "Scrape timed out after {timeout_secs}s (budget: {budget} quota units). Check your internet connection or Google Drive DB sync speed, then retry with a smaller quota budget."
                );
                crate::logger::error(&msg);
                let _ = err_tx.send(msg);
            }
        });
        drop(tx);

        let mut db_writer = self.db.clone();
        cx.spawn(async move |this, cx| {
            let mut batch_count = 0usize;
            let mut last_ui_notify = std::time::Instant::now()
                .checked_sub(std::time::Duration::from_secs(1))
                .unwrap_or_else(std::time::Instant::now);
            let mut last_db_reload = std::time::Instant::now()
                .checked_sub(std::time::Duration::from_secs(10))
                .unwrap_or_else(std::time::Instant::now);
            while let Some((opt_ch, mut ch_videos, spent, done, total)) = rx.recv().await {
                batch_count += 1;
                let now = Utc::now();
                let langs_filter = languages.clone();

                // Heavy work (language filtering, outlier math, SQLite batch fsync, AND reload)
                // runs on Tokio's blocking pool so neither the UI thread nor async HTTP workers stall.
                let need_reload = batch_count == 1
                    || last_db_reload.elapsed() >= std::time::Duration::from_secs(10);
                let err_tx_batch = err_tx_db.clone();
                let persisted = runtime
                    .spawn_blocking(move || {
                        ch_videos.retain(|v| {
                            crate::youtube::is_allowed_language(&v.language, &langs_filter)
                        });
                        if ch_videos.is_empty() {
                            return (db_writer, 0usize, 0usize, None);
                        }
                        let ch_out = opt_ch.map(|mut ch| {
                            let (long_med, short_med, early_vph) =
                                recompute_channel_metrics(&mut ch_videos, window_n, short_thresh, now);
                            ch.median_long_views = long_med;
                            ch.median_short_views = short_med;
                            ch.early_vph_median = early_vph;
                            ch.last_synced_at = Some(now);
                            ch
                        });
                        let (inserted_new, updated_existing) =
                            match db_writer.upsert_channel_batch(ch_out.as_ref(), &ch_videos, now) {
                                Ok(counts) => counts,
                                Err(err) => {
                                    let msg = format!("Database write failed: {err}");
                                    crate::logger::error(&msg);
                                    let _ = err_tx_batch.send(msg);
                                    tracing::warn!(%err, "failed to persist scraped channel batch");
                                    (0, 0)
                                }
                            };
                        let reload = if need_reload && (inserted_new + updated_existing > 0) {
                            let vids = db_writer.list_videos().unwrap_or_default();
                            let chs = db_writer.list_channels().unwrap_or_default();
                            Some((vids, chs))
                        } else {
                            None
                        };
                        (db_writer, inserted_new, updated_existing, reload)
                    })
                    .await;

                let (updated_db, inserted_count, updated_count, reload_opt) = match persisted {
                    Ok(quad) => quad,
                    Err(join_err) => {
                        let msg = format!("Database worker task crashed: {join_err}");
                        crate::logger::error(&msg);
                        let _ = err_tx_db.send(msg);
                        break;
                    }
                };
                db_writer = updated_db;

                let mut should_stop = false;
                let db_for_ui = db_writer.clone();
                let _ = this.update(cx, |app, cx| {
                    if app.cancel_scrape {
                        should_stop = true;
                        return;
                    }
                    while let Ok(p) = phase_rx.try_recv() {
                        app.scrape_phase = p;
                    }
                    app.db = db_for_ui;
                    app.sync_loaded_count += inserted_count;
                    app.sync_updated_count += updated_count;
                    app.settings.api_quota_used_today =
                        already_used.saturating_add(spent).min(10_000);

                    let frac = (done as f32 / total.max(1) as f32).clamp(0.06, 0.98);
                    app.sync_progress = frac;
                    if let Some(started) = app.sync_started_at {
                        let elapsed = started.elapsed().as_secs_f32();
                        if frac > 0.05 && elapsed > 0.5 {
                            let est_total = elapsed / frac;
                            let eta = (est_total - elapsed).max(1.0).round() as u64;
                            app.sync_eta_secs = Some(eta);
                        }
                    }

                    if let Some((vids, chs)) = reload_opt {
                        last_db_reload = std::time::Instant::now();
                        app.active_channel_filter = None;
                        app.videos = vids;
                        app.channels = chs;
                        app.videos_version = app.videos_version.wrapping_add(1);
                        app.rebuild_lookup_caches();
                        if batch_count == 1
                            && let Some(first_id) = app.videos.first().map(|v| v.video_id.clone())
                        {
                            app.selected_video_id = Some(first_id);
                        }
                        last_ui_notify = std::time::Instant::now();
                        cx.notify();
                    } else if last_ui_notify.elapsed() >= std::time::Duration::from_millis(150) {
                        last_ui_notify = std::time::Instant::now();
                        cx.notify();
                    }
                });

                if should_stop {
                    break;
                }
            }

            let _ = this.update(cx, |app, cx| {
                let elapsed_secs = app
                    .sync_started_at
                    .map(|s| s.elapsed().as_secs())
                    .unwrap_or(0);
                let was_cancelled = app.cancel_scrape;
                app.is_syncing = false;
                app.sync_progress = 0.0;
                app.sync_eta_secs = None;
                app.sync_started_at = None;
                app.scrape_phase.clear();
                app.scrape_cancel_token = None;
                while let Ok((next_topic, next_cat)) = cursor_rx.try_recv() {
                    app.settings.scrape_topic_cursor = next_topic;
                    app.settings.scrape_category_cursor = next_cat;
                }
                let hit_quota = quota_hit_rx.try_recv().unwrap_or(false);
                if hit_quota {
                    app.settings.api_quota_used_today = 10_000;
                }

                let mut errors = Vec::new();
                while let Ok(err) = err_rx.try_recv() {
                    errors.push(err);
                }

                if !was_cancelled && !errors.is_empty() {
                    let log_path = crate::logger::log_path();
                    let summary = if hit_quota {
                        "Scrape stopped: YouTube daily API quota exhausted."
                    } else if app.sync_loaded_count == 0 && app.sync_updated_count == 0 {
                        "Scrape failed with no videos saved."
                    } else {
                        "Scrape finished with errors."
                    };
                    let mut report = format!(
                        "{summary}\nBudget: {budget} units | Elapsed: {elapsed_secs}s | New: {} | Updated: {} | Quota today: {}/10,000\nLog: {}\n\nErrors ({}):",
                        app.sync_loaded_count,
                        app.sync_updated_count,
                        app.settings.api_quota_used_today,
                        log_path.display(),
                        errors.len()
                    );
                    for (idx, e) in errors.iter().take(10).enumerate() {
                        report.push_str(&format!("\n{}. {e}", idx + 1));
                    }
                    if errors.len() > 10 {
                        report.push_str(&format!("\n…and {} more error(s) in the log file.", errors.len() - 10));
                    }
                    app.scrape_error = Some(report);
                    crate::logger::error(format!(
                        "Scrape ended with {} error(s): new={}, updated={}, quota_used={}",
                        errors.len(),
                        app.sync_loaded_count,
                        app.sync_updated_count,
                        app.settings.api_quota_used_today
                    ));
                    crate::logger::notify_os(
                        "OuTube Scrape Error",
                        format!("{summary} Open OuTube to view & copy error details."),
                    );
                } else if was_cancelled {
                    crate::logger::info(format!(
                        "Scrape cancelled by user: new={}, updated={}, quota_used={}",
                        app.sync_loaded_count,
                        app.sync_updated_count,
                        app.settings.api_quota_used_today
                    ));
                } else {
                    crate::logger::info(format!(
                        "Scrape finished: new={}, updated={}, quota_used={}",
                        app.sync_loaded_count,
                        app.sync_updated_count,
                        app.settings.api_quota_used_today
                    ));
                    crate::logger::notify_os(
                        "OuTube Scrape Complete",
                        format!(
                            "Added {} new and updated {} videos ({}/10,000 quota used).",
                            app.sync_loaded_count,
                            app.sync_updated_count,
                            app.settings.api_quota_used_today
                        ),
                    );
                }
                app.save_settings_async();
                app.reload_from_db();
                app.prefetch_thumbnails(cx);
                app.prefetch_channel_avatars(cx);
                app.run_auto_trend_radar_if_ready(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Fetch a pasted YouTube link with ALL metadata (stats, duration, language,
    /// thumbnail, channel, tags) and save it directly into SQLite.
    /// Track a channel pasted as an official YouTube channel URL
    /// (`/channel/UC...`, `/@handle`, `/c/name`, `/user/name`) along with its recent videos.
    pub fn add_channel_by_url(&mut self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(query) = crate::security::extract_youtube_channel_query(raw_url) else {
            window.push_notification(
                Notification::warning(
                    "Paste a valid official YouTube channel link (/channel/UC..., /@handle, /c/..., or /user/...).",
                ),
                cx,
            );
            return;
        };
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.filter.query.clear();
        self.add_channel_input
            .update(cx, |input, cx| input.set_value(query.clone(), window, cx));
        window.push_notification(format!("Tracking channel \"{query}\" and fetching videos…"), cx);
        self.add_channel_from_input(window, cx);
    }

    pub fn add_video_by_url(&mut self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(video_id) = crate::security::extract_youtube_video_id(raw_url) else {
            window.push_notification(
                Notification::warning("Paste a valid official YouTube video link (watch, youtu.be, or shorts)."),
                cx,
            );
            return;
        };
        if self.settings.youtube_api_key.trim().is_empty() {
            window.push_notification(
                Notification::warning("Add a YouTube Data API v3 key in Settings to fetch full video metadata."),
                cx,
            );
            return;
        }

        self.is_syncing = true;
        self.sync_progress = 0.25;
        self.search_input.update(cx, |input, cx| input.set_value("", window, cx));
        self.filter.query.clear();
        window.push_notification("Fetching full video metadata…", cx);
        cx.notify();

        let runtime = self.runtime.clone();
        let api_key = self.settings.youtube_api_key.clone();
        let mut db_bg = self.db.clone();
        let window_n = self.settings.baseline_window_n;
        let short_thresh = self.settings.short_duration_threshold_sec;

        cx.spawn(async move |this, cx| {
            let result = runtime
                .spawn(async move {
                    let api = YouTubeDataApiSource::new(api_key);
                    let (mut ch, video) = api.fetch_video_by_id(&video_id).await?;
                    let now = Utc::now();

                    // Also fetch the channel's recent uploads so the video gets a real outlier score!
                    let mut ch_videos = match api.fetch_channel_videos(&ch, window_n).await {
                        Ok(fetched) => {
                            ch.title = fetched.channel_title;
                            ch.handle = fetched.channel_handle;
                            ch.etag = fetched.etag;
                            let mut vids = fetched.videos;
                            if !vids.iter().any(|v| v.video_id == video.video_id) {
                                vids.push(video.clone());
                            }
                            vids
                        }
                        Err(_) => vec![video.clone()],
                    };

                    let (long_med, short_med, early_vph) =
                        recompute_channel_metrics(&mut ch_videos, window_n, short_thresh, now);
                    ch.median_long_views = long_med;
                    ch.median_short_views = short_med;
                    ch.early_vph_median = early_vph;
                    ch.last_synced_at = Some(now);

                    let _ = db_bg.upsert_channel_batch(Some(&ch), &ch_videos, now);
                    Ok::<(Database, String, u32), crate::youtube::YouTubeError>((
                        db_bg,
                        video.video_id,
                        api.quota_used(),
                    ))
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.is_syncing = false;
                app.sync_progress = 0.0;
                if let Ok(Ok((updated_db, vid_id, spent))) = result {
                    app.db = updated_db;
                    app.settings.api_quota_used_today =
                        app.settings.api_quota_used_today.saturating_add(spent).min(10_000);
                    let _ = app.db.save_settings(&app.settings);
                    app.reload_from_db();
                    app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                    app.select_video(vid_id, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Automatically run the AI Trend & Channel Radar in the background with ZERO user input.
    /// Triggers on startup (if no recent report) and after sync/scrape completes.
    pub fn run_auto_trend_radar_if_ready(&mut self, cx: &mut Context<Self>) {
        if !self.settings.ai_enabled || self.is_running_auto_radar || self.videos.is_empty() {
            return;
        }
        let has_primary = !self.settings.ai_base_url.trim().is_empty()
            && !self.settings.ai_model.trim().is_empty();
        let has_local = !self.settings.local_ai_base_url.trim().is_empty()
            && !self.settings.local_ai_model.trim().is_empty();
        if !has_primary && !has_local {
            return;
        }

        // Build compact high-signal digest of top outliers, title changes, and formats
        let mut top = self.videos.clone();
        top.sort_by(|a, b| {
            b.outlier_score
                .partial_cmp(&a.outlier_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let top_lines: Vec<String> = top
            .iter()
            .take(28)
            .map(|v| {
                format!(
                    "- id={} | {:.1}x | {} | {} | {}",
                    v.video_id,
                    v.outlier_score,
                    v.channel_title,
                    v.language,
                    v.title
                )
            })
            .collect();

        let prompt = format!(
            "Cluster these YouTube outlier videos into 4 to 10 NEW recurring title/packaging formats (avoid repeating basic ones unless strongly clustered). For each format, list ONLY exact video IDs from the list below.\n\nVideos:\n{}\n\nRespond with ONLY valid JSON:\n{{\"formats\":[{{\"pattern\":\"Short Template [Slot]\",\"why_it_works\":\"one concise sentence\",\"video_ids\":[\"exact_id_1\",\"exact_id_2\"]}}]}}",
            top_lines.join("\n"),
        );

        let settings = self.settings.clone();
        let runtime = self.runtime.clone();
        self.is_running_auto_radar = true;
        self.auto_radar_attempt = 1;
        self.auto_radar_error = None;
        cx.notify();

        const MAX_RETRIES: u8 = 20;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Result<(String, String), (u8, String)>>();
        runtime.spawn(async move {
            for attempt in 1..=MAX_RETRIES {
                let res = crate::ai::generate_auto_trend_report(&settings, &prompt).await;
                match res {
                    Ok(pair) => {
                        let _ = tx.send(Ok(pair));
                        return;
                    }
                    Err(err) => {
                        let last_err = err.to_string();
                        if attempt < MAX_RETRIES {
                            let _ = tx.send(Err((attempt + 1, last_err.clone())));
                            let wait_secs = match attempt {
                                1 => 5,
                                2 => 8,
                                3 => 12,
                                4 => 15,
                                5 => 20,
                                _ => 30,
                            };
                            tokio::time::sleep(std::time::Duration::from_secs(wait_secs)).await;
                        } else {
                            let _ = tx.send(Err((MAX_RETRIES + 1, last_err.clone())));
                        }
                    }
                }
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some(msg) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    match msg {
                        Ok((report, model)) => {
                            let stamp = format!("{} · model: {model}", Utc::now().format("%Y-%m-%d %H:%M UTC"));
                            let mut parsed_formats = crate::ai::parse_ai_formats_json(&report);
                            // Keep only real video IDs present in the user's database
                            let valid_ids: std::collections::HashSet<&str> =
                                app.videos.iter().map(|v| v.video_id.as_str()).collect();
                            for fmt in &mut parsed_formats {
                                fmt.video_ids.retain(|id| valid_ids.contains(id.as_str()));
                            }
                            parsed_formats.retain(|f| !f.video_ids.is_empty());
                            app.settings.auto_trend_formats = crate::ai::merge_discovered_formats(
                                &app.settings.auto_trend_formats,
                                &parsed_formats,
                            );
                            app.settings.auto_trend_report = report;
                            app.settings.auto_trend_updated_at = stamp;
                            app.is_running_auto_radar = false;
                            app.auto_radar_attempt = 0;
                            app.auto_radar_error = None;
                            let _ = app.db.save_settings(&app.settings);
                        }
                        Err((next_attempt, err_msg)) => {
                            if next_attempt > MAX_RETRIES {
                                app.is_running_auto_radar = false;
                                app.auto_radar_attempt = MAX_RETRIES;
                                app.auto_radar_error = Some(err_msg);
                            } else {
                                app.auto_radar_attempt = next_attempt;
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn copy_auto_radar_error(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(err) = &self.auto_radar_error {
            cx.write_to_clipboard(ClipboardItem::new_string(err.clone()));
            window.push_notification("AI error copied to clipboard", cx);
        }
    }

    /// Install or remove the zero-RAM Windows Scheduled Task that launches
    /// `OuTube.exe --auto-scrape-reset` daily 30 minutes before midnight Pacific Time.
    pub fn sync_windows_reset_task(&mut self, enable: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.auto_scrape_before_reset = enable;
        let _ = self.db.save_settings(&self.settings);

        #[cfg(windows)]
        {
            use chrono::Local;
            let task_name = "OuTube_PreReset_Scrape";
            if !enable {
                let _ = std::process::Command::new("schtasks")
                    .args(["/Delete", "/TN", task_name, "/F"])
                    .output();
                window.push_notification("Pre-reset background task removed", cx);
                cx.notify();
                return;
            }
            let Ok(exe) = std::env::current_exe() else {
                window.push_notification("Could not resolve OuTube executable path", cx);
                cx.notify();
                return;
            };
            // Compute 23:30 Pacific Time converted cleanly into the user's local timezone (HH:MM).
            // Never falls back to 23:30 local time.
            let local_offset = *Local::now().offset();
            let hh_mm = crate::models::pre_reset_hh_mm_in_offset(Utc::now(), local_offset);

            let tr = format!("\"{}\" --auto-scrape-reset", exe.display());
            let status = std::process::Command::new("schtasks")
                .args(["/Create", "/TN", task_name, "/SC", "DAILY", "/ST", &hh_mm, "/TR", &tr, "/F"])
                .output();
            match status {
                Ok(out) if out.status.success() => {
                    window.push_notification(
                        format!("Windows task scheduled daily at {hh_mm} local (23:30 PT)"),
                        cx,
                    );
                }
                Ok(out) => {
                    let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    window.push_notification(
                        Notification::new().title("Task scheduler error").message(msg),
                        cx,
                    );
                }
                Err(err) => {
                    window.push_notification(
                        Notification::new().title("Task scheduler error").message(err.to_string()),
                        cx,
                    );
                }
            }
        }
        #[cfg(not(windows))]
        {
            window.push_notification("Automatic task scheduling is currently Windows-only.", cx);
        }
        cx.notify();
    }

    pub fn trigger_sync(&mut self, cx: &mut Context<Self>) {
        if self.is_syncing {
            return;
        }
        self.is_syncing = true;
        self.sync_progress = 0.15;
        cx.notify();

        let runtime = self.runtime.clone();
        let channels = self.channels.clone();
        let settings_snapshot = self.settings.clone();
        let window_n = self.settings.baseline_window_n;
        let short_thresh = self.settings.short_duration_threshold_sec;
        let mut db = self.db.clone();
        let mut quota_used = self.settings.api_quota_used_today;

        cx.spawn(async move |this, cx| {
            let result = runtime
                .spawn(async move {
                    let use_api = !settings_snapshot.youtube_api_key.trim().is_empty();
                    let api_source = YouTubeDataApiSource::new(settings_snapshot.youtube_api_key.clone());
                    let rss_source = RssFeedSource::new();
                    let now = Utc::now();

                    // 2-tier acquisition chain:
                    //   1. YouTube Data API v3 (primary, ETag cached)
                    //   2. Lightweight public RSS Atom feed (zero quota)
                    for mut ch in channels {
                        if ch.channel_id.ends_with("_demo") {
                            continue;
                        }
                        let is_fav = settings_snapshot
                            .favorite_channel_ids
                            .iter()
                            .any(|id| id == &ch.channel_id);
                        let target_count = if is_fav {
                            window_n.saturating_add(50)
                        } else {
                            window_n.saturating_add(10)
                        };
                        let fetched = if use_api {
                            match api_source.fetch_channel_videos(&ch, target_count).await {
                                Ok(r) => Some(r),
                                Err(_) => rss_source.fetch_channel_videos(&ch, target_count).await.ok(),
                            }
                        } else {
                            rss_source.fetch_channel_videos(&ch, target_count).await.ok()
                        };

                        let Some(fetched) = fetched else {
                            continue;
                        };

                        quota_used = quota_used.saturating_add(fetched.quota_units_used);
                        if fetched.not_modified {
                            continue;
                        }

                        ch.title = fetched.channel_title;
                        ch.handle = fetched.channel_handle;
                        ch.etag = fetched.etag;
                        ch.last_synced_at = Some(now);

                        let mut videos = fetched.videos;
                        let (long_med, short_med, early_vph) =
                            recompute_channel_metrics(&mut videos, window_n, short_thresh, now);
                        ch.median_long_views = long_med;
                        ch.median_short_views = short_med;
                        ch.early_vph_median = early_vph;

                        let _ = db.upsert_channel(&ch);
                        for v in &videos {
                            let _ = db.upsert_video(v);
                            let _ = db.insert_snapshot(
                                &v.video_id,
                                now,
                                v.views,
                                v.likes,
                                v.comments,
                            );
                        }
                    }

                    Some((db, quota_used))
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                if let Ok(Some((updated_db, new_quota))) = result {
                    app.db = updated_db;
                    app.settings.api_quota_used_today = new_quota;
                    let _ = app.db.save_settings(&app.settings);
                    app.visible_card_count = 24;
                    app.reload_from_db();
                    app.prefetch_thumbnails(cx);
                    app.prefetch_channel_avatars(cx);
                }
                app.sync_progress = 0.0;
                app.is_syncing = false;
                app.run_auto_trend_radar_if_ready(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_sidebar_group(&mut self, group: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.collapsed_sidebar_groups.iter().position(|g| g == group) {
            self.collapsed_sidebar_groups.remove(pos);
        } else {
            self.collapsed_sidebar_groups.push(group.to_string());
        }
        cx.notify();
    }

    /// Show full video title on Trending Formats after hovering 300ms,
    /// and hide it after the cursor leaves for 250ms.
    pub fn on_format_title_hover(&mut self, key: String, hovered: bool, cx: &mut Context<Self>) {
        self.format_title_hover_seq = self.format_title_hover_seq.wrapping_add(1);
        let seq = self.format_title_hover_seq;
        let delay = if hovered {
            std::time::Duration::from_millis(300)
        } else {
            std::time::Duration::from_millis(250)
        };
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let _ = runtime
                .spawn(async move {
                    tokio::time::sleep(delay).await;
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.format_title_hover_seq != seq {
                    return;
                }
                if hovered {
                    app.hovered_format_title_key = Some(key);
                } else if app.hovered_format_title_key.as_deref() == Some(key.as_str()) {
                    app.hovered_format_title_key = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Export the outlier database as clean `.json` or `.txt` for uploading to any external AI
    /// (Gemini, Claude, ChatGPT, etc.) and copy the matching structured prompt to clipboard.
    ///
    /// Runs the native `rfd` Save dialog and file write off the GPUI UI thread so
    /// Win32 modal message loops can never re-enter GPUI and trigger a `RefCell` crash.
    pub fn export_db_for_ai(&self, as_json: bool, _window: &mut Window, cx: &mut Context<Self>) {
        let ext = if as_json { "json" } else { "txt" };
        let default_name = format!("outube_outliers.{ext}");
        let filter_label = ext.to_uppercase();
        let prompt = self.build_external_ai_prompt_text();

        // Build export payload without cloning the entire video library.
        let mut indices: Vec<usize> = (0..self.videos.len()).collect();
        indices.sort_unstable_by(|&a, &b| {
            self.videos[b]
                .outlier_score
                .partial_cmp(&self.videos[a].outlier_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let content = if as_json {
            let rows: Vec<serde_json::Value> = indices
                .into_iter()
                .take(400)
                .filter_map(|i| self.videos.get(i))
                .map(|v| {
                    let score = if v.outlier_score.is_finite() {
                        (v.outlier_score * 10.0).round() / 10.0
                    } else {
                        0.0
                    };
                    let vph = if v.vph.is_finite() && v.vph > 0.0 {
                        v.vph.round() as u64
                    } else {
                        0
                    };
                    serde_json::json!({
                        "video_id": v.video_id,
                        "title": v.title,
                        "channel": v.channel_title,
                        "outlier_score": score,
                        "views": v.views,
                        "vph": vph,
                        "duration_sec": v.duration_sec,
                        "language": v.language,
                        "published_at": v.published_at.to_rfc3339(),
                    })
                })
                .collect();
            serde_json::to_string_pretty(&serde_json::json!({ "videos": rows }))
                .unwrap_or_else(|_| "{\"videos\":[]}".to_string())
        } else {
            indices
                .into_iter()
                .take(400)
                .filter_map(|i| self.videos.get(i))
                .map(|v| {
                    format!(
                        "id={} | {:.1}x | {} views | {} VPH | {} | {} | {}",
                        v.video_id,
                        if v.outlier_score.is_finite() { v.outlier_score } else { 0.0 },
                        v.views,
                        crate::models::format_vph(v.vph),
                        v.channel_title,
                        v.language,
                        v.title
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };

        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let outcome = runtime
                .spawn(async move {
                    tokio::task::spawn_blocking(move || {
                        let Some(path) = rfd::FileDialog::new()
                            .set_file_name(&default_name)
                            .add_filter(&filter_label, &[ext])
                            .save_file()
                        else {
                            return None;
                        };
                        Some((path.clone(), std::fs::write(&path, content)))
                    })
                    .await
                    .ok()
                    .flatten()
                })
                .await;

            if let Ok(Some((path, write_res))) = outcome {
                let _ = this.update(cx, |_app, cx| {
                    match write_res {
                        Ok(()) => {
                            cx.write_to_clipboard(ClipboardItem::new_string(prompt));
                            crate::logger::info(format!(
                                "Exported outliers to {} and copied AI prompt",
                                path.display()
                            ));
                        }
                        Err(err) => {
                            crate::logger::warn(format!("Export failed: {err}"));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Build the top-400 outliers JSON + AI prompt and copy BOTH straight to the clipboard.
    pub fn copy_json_with_prompt(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut indices: Vec<usize> = (0..self.videos.len()).collect();
        indices.sort_unstable_by(|&a, &b| {
            self.videos[b]
                .outlier_score
                .partial_cmp(&self.videos[a].outlier_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let rows: Vec<serde_json::Value> = indices
            .into_iter()
            .take(400)
            .filter_map(|i| self.videos.get(i))
            .map(|v| {
                let score = if v.outlier_score.is_finite() {
                    (v.outlier_score * 10.0).round() / 10.0
                } else {
                    0.0
                };
                let vph = if v.vph.is_finite() && v.vph > 0.0 {
                    v.vph.round() as u64
                } else {
                    0
                };
                serde_json::json!({
                    "video_id": v.video_id,
                    "title": v.title,
                    "channel": v.channel_title,
                    "outlier_score": score,
                    "views": v.views,
                    "vph": vph,
                    "duration_sec": v.duration_sec,
                    "language": v.language,
                    "published_at": v.published_at.to_rfc3339(),
                })
            })
            .collect();
        let row_count = rows.len();
        let json_str = serde_json::to_string_pretty(&serde_json::json!({ "videos": rows }))
            .unwrap_or_else(|_| "{\"videos\":[]}".to_string());
        let prompt = self.build_external_ai_prompt_text();
        let combined = format!("{prompt}\n\n```json\n{json_str}\n```");
        cx.write_to_clipboard(ClipboardItem::new_string(combined));
        window.push_notification(
            format!("Copied JSON ({row_count} videos) + AI prompt to clipboard!"),
            cx,
        );
    }

    fn build_external_ai_prompt_text(&self) -> String {
        let mut seen = std::collections::HashSet::new();
        let mut existing_formats: Vec<String> = Vec::new();
        for &builtin in crate::analytics::FORMAT_LABELS {
            let key = builtin.trim().to_ascii_lowercase();
            if seen.insert(key) {
                existing_formats.push(builtin.to_string());
            }
        }
        for discovered in &self.settings.auto_trend_formats {
            let p = discovered.pattern.trim();
            if !p.is_empty() && seen.insert(p.to_ascii_lowercase()) {
                existing_formats.push(p.to_string());
            }
        }
        let existing_block = if existing_formats.is_empty() {
            String::new()
        } else {
            let bullets = existing_formats
                .iter()
                .map(|f| format!("- {f}"))
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "\n\nAlready-tracked formats in OuTube (DO NOT repeat these or waste time on minor variations of them — only return genuinely NEW formats):\n{bullets}"
            )
        };
        format!(
            "Analyze the OuTube outlier database below. Group the strongest videos into 5 to 12 emerging, reusable title/packaging formats (skip generic filler).{existing_block}\n\nReturn ONLY valid JSON matching this exact schema so I can paste it straight back into OuTube:\n\n{{\"formats\":[{{\"pattern\":\"Short Template [Topic]\",\"why_it_works\":\"One concise sentence\",\"video_ids\":[\"exact_video_id_1\",\"exact_video_id_2\"]}}]}}"
        )
    }

    pub fn copy_external_ai_prompt(&self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = self.build_external_ai_prompt_text();
        cx.write_to_clipboard(ClipboardItem::new_string(prompt));
        window.push_notification("AI prompt copied to clipboard (with existing formats excluded)", cx);
    }

    /// Run exact-word local analysis once on demand (Enter or Analyze button)
    /// and cache the result so typing, hovering, and scrolling never lag.
    pub fn run_word_analysis(&mut self, cx: &mut Context<Self>) {
        let query = self.word_analyzer_input.read(cx).value().trim().to_string();
        self.word_analyzer_query = query.clone();
        self.word_analyzer_report = crate::analytics::analyze_word_locally(&self.videos, &query);
        cx.notify();
    }

    /// Analyze the current word (or last analyzed word) and add it to the
    /// unlimited side-by-side comparison charts (updating if already present).
    pub fn add_word_to_comparison(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw_input = self.word_analyzer_input.read(cx).value().trim().to_string();
        let query = if !raw_input.is_empty() {
            raw_input
        } else {
            self.word_analyzer_query.trim().to_string()
        };
        if query.is_empty() {
            window.push_notification("Enter a word or phrase first", cx);
            return;
        }
        let report = crate::analytics::analyze_word_locally(&self.videos, &query);
        self.word_analyzer_query = query.clone();
        self.word_analyzer_report = report.clone();
        if let Some(existing) = self
            .word_comparisons
            .iter_mut()
            .find(|r| r.query.eq_ignore_ascii_case(&query))
        {
            *existing = report;
            window.push_notification(format!("Updated \"{query}\" in comparison"), cx);
        } else {
            self.word_comparisons.push(report);
            window.push_notification(format!("Added \"{query}\" to comparison"), cx);
        }
        cx.notify();
    }

    pub fn remove_word_from_comparison(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.word_comparisons.len() {
            self.word_comparisons.remove(index);
            cx.notify();
        }
    }

    pub fn clear_word_comparisons(&mut self, cx: &mut Context<Self>) {
        self.word_comparisons.clear();
        cx.notify();
    }

    pub fn open_note_editor(
        &mut self,
        video_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = self
            .video_notes
            .get(&video_id)
            .cloned()
            .unwrap_or_default();
        self.note_input
            .update(cx, |input, cx| input.set_value(existing, window, cx));
        self.editing_note_video_id = Some(video_id);
        cx.notify();
    }

    pub fn save_active_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(video_id) = self.editing_note_video_id.take() else {
            return;
        };
        let note = self.note_input.read(cx).value().trim().to_string();
        match self.db.save_video_note(&video_id, &note) {
            Ok(()) => {
                if note.is_empty() {
                    self.video_notes.remove(&video_id);
                    window.push_notification("Note cleared", cx);
                } else {
                    self.video_notes.insert(video_id, note);
                    window.push_notification("Note saved", cx);
                }
            }
            Err(err) => {
                window.push_notification(
                    Notification::new()
                        .title("Failed to save note")
                        .message(err.to_string()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn close_note_editor(&mut self, cx: &mut Context<Self>) {
        self.editing_note_video_id = None;
        cx.notify();
    }

    pub fn import_ai_formats_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.import_formats_input.read(cx).value().to_string();
        if raw.trim().is_empty() {
            window.push_notification("Paste the JSON from your AI first", cx);
            return;
        }
        self.apply_imported_ai_formats(&raw, window, cx);
    }

    pub fn import_ai_formats_from_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(raw) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            window.push_notification("Clipboard is empty — copy the AI's JSON response first", cx);
            return;
        };
        self.apply_imported_ai_formats(&raw, window, cx);
    }

    pub fn import_ai_formats_from_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = runtime
                .spawn(async move {
                    tokio::task::spawn_blocking(|| {
                        let path = rfd::FileDialog::new()
                            .add_filter("JSON / Text", &["json", "txt"])
                            .pick_file()?;
                        Some(std::fs::read_to_string(&path))
                    })
                    .await
                })
                .await;
            let Ok(Ok(Some(result))) = outcome else {
                return;
            };
            let _ = this.update_in(cx, |app, window, cx| match result {
                Ok(raw) => app.apply_imported_ai_formats(&raw, window, cx),
                Err(err) => {
                    window.push_notification(
                        Notification::new()
                            .title("Read failed")
                            .message(err.to_string()),
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    fn apply_imported_ai_formats(&mut self, raw: &str, window: &mut Window, cx: &mut Context<Self>) {
        crate::logger::info(format!(
            "Importing AI formats JSON ({} bytes)",
            raw.len()
        ));
        if raw.len() > 5 * 1024 * 1024 {
            crate::logger::warn(format!("Rejected oversized JSON import: {} bytes", raw.len()));
            window.push_notification(
                Notification::warning("Pasted JSON is too large (max 5 MB)."),
                cx,
            );
            return;
        }
        let mut parsed = crate::ai::parse_ai_formats_json(raw);
        let parsed_count = parsed.len();
        let valid_ids: std::collections::HashSet<&str> =
            self.videos.iter().map(|v| v.video_id.as_str()).collect();
        for fmt in &mut parsed {
            fmt.video_ids.retain(|id| valid_ids.contains(id.as_str()));
        }
        parsed.retain(|f| !f.video_ids.is_empty());
        crate::logger::info(format!(
            "AI formats import parsed={parsed_count}, matched_db={}",
            parsed.len()
        ));
        if parsed.is_empty() {
            window.push_notification(
                "No valid formats found matching video IDs in your database.",
                cx,
            );
            return;
        }
        let before = self.settings.auto_trend_formats.len();
        let merged =
            crate::ai::merge_discovered_formats(&self.settings.auto_trend_formats, &parsed);
        let after = merged.len();
        let new_count = after.saturating_sub(before);
        self.settings.auto_trend_formats = merged;
        self.settings.auto_trend_updated_at =
            format!("Imported {}", Utc::now().format("%Y-%m-%d %H:%M UTC"));
        if let Err(err) = self.db.save_settings(&self.settings) {
            crate::logger::error(format!("Failed saving imported AI formats: {err}"));
            window.push_notification(
                Notification::warning(format!("Could not save formats: {err}")),
                cx,
            );
            return;
        }
        self.active_section = NavSection::TrendingFormats;
        window.push_notification(
            format!("Merged formats: {new_count} new, {after} total imported"),
            cx,
        );
        cx.notify();
    }

    pub fn run_ai_analysis(
        &mut self,
        video_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.ai_enabled {
            window.push_notification("AI is disabled in Settings → AI", cx);
            return;
        }
        if self.is_analyzing {
            return;
        }
        let Some(video) = self.videos.iter().find(|v| v.video_id == video_id).cloned() else {
            return;
        };

        let analysis_type = self.selected_analysis_type;
        let model = self.settings.ai_model.clone();

        // Check SQLite cache first so users never re-pay for duplicate analyses.
        if let Ok(Some(_)) =
            self.db
                .get_cached_analysis(video_id, analysis_type, PROMPT_VERSION, &model)
        {
            window.push_notification("Loaded cached AI analysis from SQLite", cx);
            cx.notify();
            return;
        }

        self.is_analyzing = true;
        cx.notify();

        let runtime = self.runtime.clone();
        let settings = self.settings.clone();
        let mut db = self.db.clone();
        let vid_id = video_id.to_string();

        cx.spawn(async move |this, cx| {
            let output = runtime
                .spawn(async move {
                    let req = AnalysisRequest {
                        video,
                        analysis_type,
                        target_niche: settings.target_niche.clone(),
                        top_comments: Vec::new(),
                    };
                    let (text, used_model) =
                        OpenAiCompatProvider::analyze_with_fallback(&settings, &req).await?;
                    db.save_analysis(
                        &vid_id,
                        analysis_type,
                        &used_model,
                        PROMPT_VERSION,
                        &text,
                    )
                    .map_err(|e| crate::ai::AiError::ApiStatus {
                        status: 500,
                        body: e.to_string(),
                    })?;
                    Ok::<Database, crate::ai::AiError>(db)
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.is_analyzing = false;
                if let Ok(Ok(updated_db)) = output {
                    app.db = updated_db;
                    app.reload_from_db();
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// Zero-allocation ASCII case-insensitive string comparison for sorting.
fn cmp_ascii_case_insensitive(a: &str, b: &str) -> std::cmp::Ordering {
    for (ba, bb) in a.bytes().zip(b.bytes()) {
        let ord = ba.to_ascii_lowercase().cmp(&bb.to_ascii_lowercase());
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

/// Deterministic fast hash used for Home feed randomization and game rounds.
fn mix_hash(seed: u64, text: &str) -> u64 {
    let mut h = seed ^ 0x9E37_79B9_7F4A_7C15;
    for b in text.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
    }
    h ^ (h >> 31)
}

impl OutlierRadarApp {
    pub fn ensure_home_cache(&mut self) {
        let hrs = self.settings.home_rotation_hours.max(1) as i64;
        let bucket = Utc::now().timestamp().div_euclid(hrs * 3600);
        let seed = self.settings.home_shuffle_seed;
        if self.home_cache_version == self.videos_version
            && self.home_cache_bucket == bucket
            && self.home_cache_seed == seed
            && self.home_cache_format == self.home_format_filter
        {
            return;
        }
        let combined_seed = seed.wrapping_add((bucket as u64).wrapping_mul(0x517C_C1B7_2722_0A95));
        let mut items: Vec<(u64, usize)> = self
            .videos
            .iter()
            .enumerate()
            .filter(|(_, v)| match self.home_format_filter {
                FormatFilter::All => true,
                FormatFilter::LongForm => !v.is_short,
                FormatFilter::Shorts => v.is_short,
            })
            .map(|(i, v)| (mix_hash(combined_seed, &v.video_id), i))
            .collect();
        items.sort_unstable_by_key(|&(h, _)| h);

        self.cached_home_indices = items.into_iter().map(|(_, i)| i).collect();
        self.home_cache_version = self.videos_version;
        self.home_cache_bucket = bucket;
        self.home_cache_seed = seed;
        self.home_cache_format = self.home_format_filter;
    }

    pub fn set_home_format_filter(&mut self, fmt: FormatFilter, cx: &mut Context<Self>) {
        self.home_format_filter = fmt;
        self.ensure_home_cache();
        let priority_ids: Vec<String> = self
            .cached_home_indices
            .iter()
            .take(36)
            .filter_map(|&i| self.videos.get(i).map(|v| v.video_id.clone()))
            .collect();
        self.prefetch_thumbnails_priority(&priority_ids, cx);
        cx.notify();
    }

    pub fn refresh_home_random_order(&mut self, cx: &mut Context<Self>) {
        let nanos = Utc::now().timestamp_nanos_opt().unwrap_or(1) as u64;
        self.settings.home_shuffle_seed = self
            .settings
            .home_shuffle_seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(nanos | 1);
        self.save_settings_async();
        self.home_scrolled_down = false;
        self.home_scroll_handle
            .scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
        self.ensure_home_cache();
        let priority_ids: Vec<String> = self
            .cached_home_indices
            .iter()
            .take(36)
            .filter_map(|&i| self.videos.get(i).map(|v| v.video_id.clone()))
            .collect();
        self.prefetch_thumbnails_priority(&priority_ids, cx);
        cx.notify();
    }

    pub fn set_home_rotation_hours(&mut self, hours: u32, cx: &mut Context<Self>) {
        self.settings.home_rotation_hours = match hours {
            3 | 6 | 12 | 24 => hours,
            _ => 6,
        };
        let _ = self.db.save_settings(&self.settings);
        self.ensure_home_cache();
        cx.notify();
    }

    pub fn select_game_mode(&mut self, kind: GameKind, mode: GameMode, cx: &mut Context<Self>) {
        let target = match kind {
            GameKind::Thumbnail => &mut self.thumbnail_game_config,
            GameKind::Outlier => &mut self.outlier_game_config,
        };
        match mode {
            GameMode::Practice => *target = GameConfig::practice(),
            GameMode::Difficult => *target = GameConfig::difficult(),
            GameMode::Custom => target.mode = GameMode::Custom,
        }
        cx.notify();
    }

    pub fn update_game_custom_config(
        &mut self,
        kind: GameKind,
        time_limit_sec: Option<Option<u32>>,
        round_limit: Option<Option<usize>>,
        lives: Option<Option<u32>>,
        cx: &mut Context<Self>,
    ) {
        let target = match kind {
            GameKind::Thumbnail => &mut self.thumbnail_game_config,
            GameKind::Outlier => &mut self.outlier_game_config,
        };
        target.mode = GameMode::Custom;
        if let Some(t) = time_limit_sec {
            target.time_limit_sec = t;
        }
        if let Some(r) = round_limit {
            target.round_limit = r;
        }
        if let Some(l) = lives {
            target.lives = l;
        }
        cx.notify();
    }

    fn pick_next_round(
        &self,
        kind: GameKind,
        seed: u64,
        replay_round: Option<&[String]>,
    ) -> Option<(Vec<String>, usize, String)> {
        if let Some(ids) = replay_round {
            let vids: Vec<&Video> = ids
                .iter()
                .filter_map(|id| self.videos.iter().find(|v| &v.video_id == id))
                .collect();
            let required = match kind {
                GameKind::Thumbnail => 2,
                GameKind::Outlier => 3,
            };
            if vids.len() >= required {
                let chosen: Vec<&Video> = vids.into_iter().take(required).collect();
                let correct = match kind {
                    GameKind::Thumbnail => chosen
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, v)| v.views)
                        .map(|(i, _)| i)
                        .unwrap_or(0),
                    GameKind::Outlier => chosen
                        .iter()
                        .enumerate()
                        .max_by(|(_, a), (_, b)| {
                            a.outlier_score
                                .partial_cmp(&b.outlier_score)
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .map(|(i, _)| i)
                        .unwrap_or(0),
                };
                let ch_title = chosen[0].channel_title.clone();
                return Some((
                    chosen.into_iter().map(|v| v.video_id.clone()).collect(),
                    correct,
                    ch_title,
                ));
            }
        }

        match kind {
            GameKind::Thumbnail => {
                // Only use Long-form videos in the Thumbnail Game — Shorts thumbnails don't matter.
                let long_form: Vec<&Video> = self.videos.iter().filter(|v| !v.is_short).collect();
                if long_form.len() < 2 {
                    return None;
                }
                // Prefer videos with cached thumbnails so players never face blank cards.
                let cached_pool: Vec<(u64, &Video)> = long_form
                    .iter()
                    .copied()
                    .filter(|v| self.thumb_paths.contains_key(&v.video_id))
                    .map(|v| (mix_hash(seed, &v.video_id), v))
                    .collect();
                let mut pool: Vec<(u64, &Video)> = if cached_pool.len() >= 2 {
                    cached_pool
                } else {
                    long_form
                        .into_iter()
                        .map(|v| (mix_hash(seed, &v.video_id), v))
                        .collect()
                };
                pool.sort_unstable_by_key(|&(h, _)| h);
                let first = pool[0].1;
                let second = pool
                    .iter()
                    .skip(1)
                    .find(|(_, v)| v.views != first.views)
                    .map(|(_, v)| *v)
                    .unwrap_or(pool[1].1);
                let correct = if first.views >= second.views { 0 } else { 1 };
                Some((
                    vec![first.video_id.clone(), second.video_id.clone()],
                    correct,
                    String::new(),
                ))
            }
            GameKind::Outlier => {
                // Exclude Shorts so the Outlier Game compares Long-form videos from the same channel.
                let mut by_ch: HashMap<&str, Vec<&Video>> = HashMap::new();
                for v in self.videos.iter().filter(|v| !v.is_short) {
                    by_ch.entry(v.channel_id.as_str()).or_default().push(v);
                }
                let mut eligible: Vec<(&str, Vec<&Video>)> = by_ch
                    .into_iter()
                    .filter(|(_, vids)| vids.len() >= 3)
                    .collect();
                if eligible.is_empty() {
                    return None;
                }
                eligible.sort_unstable_by_key(|(ch_id, _)| mix_hash(seed, ch_id));
                let (_, mut vids) = eligible.swap_remove(0);
                vids.sort_unstable_by_key(|v| mix_hash(seed.wrapping_add(17), &v.video_id));
                let chosen: Vec<&Video> = vids.into_iter().take(3).collect();
                let correct = chosen
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| {
                        a.outlier_score
                            .partial_cmp(&b.outlier_score)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                let ch_title = chosen[0].channel_title.clone();
                Some((
                    chosen.into_iter().map(|v| v.video_id.clone()).collect(),
                    correct,
                    ch_title,
                ))
            }
        }
    }

    pub fn start_game(
        &mut self,
        kind: GameKind,
        replay_entry: Option<GameHistoryEntry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let config = replay_entry
            .as_ref()
            .map(|e| e.config.clone())
            .unwrap_or_else(|| match kind {
                GameKind::Thumbnail => self.thumbnail_game_config.clone(),
                GameKind::Outlier => self.outlier_game_config.clone(),
            });
        let replay_queue = replay_entry
            .as_ref()
            .map(|e| e.rounds.iter().map(|r| r.video_ids.clone()).collect::<Vec<_>>());
        let first_replay_round = replay_queue.as_ref().and_then(|q| q.first().map(|v| v.as_slice()));
        let seed = Utc::now().timestamp_nanos_opt().unwrap_or(1) as u64;
        let Some((video_ids, correct_idx, ch_title)) =
            self.pick_next_round(kind, seed, first_replay_round)
        else {
            let needed = match kind {
                GameKind::Thumbnail => "at least 2 long-form videos",
                GameKind::Outlier => "at least 3 long-form videos from the same channel",
            };
            window.push_notification(
                Notification::new()
                    .title("Not enough videos")
                    .message(format!("Scrape {needed} before starting {}.", kind.label())),
                cx,
            );
            return;
        };

        self.prefetch_thumbnails_priority(&video_ids, cx);
        self.inspecting_game_history_id = None;
        self.active_game = Some(ActiveGameState {
            kind,
            seconds_left: config.time_limit_sec,
            lives_left: config.lives,
            config,
            current_video_ids: video_ids,
            current_correct_index: correct_idx,
            current_chosen_index: None,
            current_timed_out: false,
            current_channel_title: ch_title,
            score: 0,
            correct_count: 0,
            current_streak: 0,
            best_streak: 0,
            rounds_played: Vec::new(),
            finished: false,
            replay_queue,
            replay_of_id: replay_entry.as_ref().map(|e| e.id),
            previous_score: replay_entry.as_ref().map(|e| e.score),
            seen_pairs: Vec::new(),
            timer_seq: 1,
        });
        self.start_game_timer_if_needed(cx);
        cx.notify();
    }

    pub fn submit_game_answer(&mut self, chosen_idx: usize, cx: &mut Context<Self>) {
        let Some(game) = self.active_game.as_mut() else {
            return;
        };
        if game.finished || game.current_chosen_index.is_some() || game.current_timed_out {
            return;
        }
        game.timer_seq = game.timer_seq.wrapping_add(1);
        game.current_chosen_index = Some(chosen_idx);
        let correct = chosen_idx == game.current_correct_index;
        if correct {
            game.score += 1;
            game.correct_count += 1;
            game.current_streak += 1;
            game.best_streak = game.best_streak.max(game.current_streak);
        } else {
            game.current_streak = 0;
            if let Some(lives) = game.lives_left.as_mut() {
                *lives = lives.saturating_sub(1);
            }
        }
        game.rounds_played.push(GameRoundRecord {
            round_index: game.rounds_played.len(),
            video_ids: game.current_video_ids.clone(),
            correct_index: game.current_correct_index,
            chosen_index: Some(chosen_idx),
            timed_out: false,
            channel_title: game.current_channel_title.clone(),
        });
        cx.notify();
    }

    pub fn advance_game_round(&mut self, cx: &mut Context<Self>) {
        let (should_finish, kind, next_replay, seed) = {
            let Some(game) = self.active_game.as_ref() else {
                return;
            };
            let out_of_lives = game.lives_left == Some(0);
            let hit_round_limit = game
                .config
                .round_limit
                .is_some_and(|limit| game.rounds_played.len() >= limit);
            let hit_replay_end = game
                .replay_queue
                .as_ref()
                .is_some_and(|q| game.rounds_played.len() >= q.len());
            let next_replay = game
                .replay_queue
                .as_ref()
                .and_then(|q| q.get(game.rounds_played.len()).cloned());
            let seed = Utc::now().timestamp_nanos_opt().unwrap_or(1) as u64
                ^ (game.rounds_played.len() as u64).wrapping_mul(0x9E37_79B9);
            (
                out_of_lives || hit_round_limit || hit_replay_end,
                game.kind,
                next_replay,
                seed,
            )
        };

        if should_finish {
            self.finish_active_game(cx);
            return;
        }

        let Some((video_ids, correct_idx, ch_title)) =
            self.pick_next_round(kind, seed, next_replay.as_deref())
        else {
            self.finish_active_game(cx);
            return;
        };

        self.prefetch_thumbnails_priority(&video_ids, cx);
        if let Some(game) = self.active_game.as_mut() {
            game.current_video_ids = video_ids;
            game.current_correct_index = correct_idx;
            game.current_chosen_index = None;
            game.current_timed_out = false;
            game.current_channel_title = ch_title;
            game.seconds_left = game.config.time_limit_sec;
            game.timer_seq = game.timer_seq.wrapping_add(1);
        }
        self.start_game_timer_if_needed(cx);
        cx.notify();
    }

    pub fn finish_active_game(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.active_game.as_mut() else {
            return;
        };
        if game.finished {
            return;
        }
        game.finished = true;
        game.timer_seq = game.timer_seq.wrapping_add(1);
        let entry = GameHistoryEntry {
            id: 0,
            kind: game.kind,
            config: game.config.clone(),
            score: game.score,
            correct_count: game.correct_count,
            total_rounds: game.rounds_played.len(),
            best_streak: game.best_streak,
            played_at: Utc::now(),
            replay_of_id: game.replay_of_id,
            previous_score: game.previous_score,
            rounds: game.rounds_played.clone(),
        };
        let kind = game.kind;
        if !entry.rounds.is_empty() && self.db.save_game_history(&entry).is_ok() {
            let list = self.db.list_game_history(kind).unwrap_or_default();
            match kind {
                GameKind::Thumbnail => self.thumbnail_game_history = list,
                GameKind::Outlier => self.outlier_game_history = list,
            }
        }
        cx.notify();
    }

    fn start_game_timer_if_needed(&self, cx: &mut Context<Self>) {
        let Some((seq, has_timer)) = self
            .active_game
            .as_ref()
            .map(|g| (g.timer_seq, g.config.time_limit_sec.is_some()))
        else {
            return;
        };
        if !has_timer {
            return;
        }
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let _ = runtime
                    .spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    })
                    .await;
                let keep_going = this.update(cx, |app, cx| {
                    let Some(game) = app.active_game.as_mut() else {
                        return false;
                    };
                    if game.timer_seq != seq
                        || game.finished
                        || game.current_chosen_index.is_some()
                        || game.current_timed_out
                    {
                        return false;
                    }
                    if let Some(left) = game.seconds_left.as_mut() {
                        if *left <= 1 {
                            *left = 0;
                            game.current_timed_out = true;
                            game.current_streak = 0;
                            if let Some(lives) = game.lives_left.as_mut() {
                                *lives = lives.saturating_sub(1);
                            }
                            game.rounds_played.push(GameRoundRecord {
                                round_index: game.rounds_played.len(),
                                video_ids: game.current_video_ids.clone(),
                                correct_index: game.current_correct_index,
                                chosen_index: None,
                                timed_out: true,
                                channel_title: game.current_channel_title.clone(),
                            });
                            cx.notify();
                            return false;
                        }
                        *left -= 1;
                        cx.notify();
                        return true;
                    }
                    false
                });
                if !matches!(keep_going, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }
}

impl Render for OutlierRadarApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.show_onboarding {
            return render_onboarding_screen(self, cx).into_any_element();
        }
        if matches!(self.active_section, NavSection::Home) {
            self.ensure_home_cache();
        } else if matches!(self.active_section, NavSection::OutliersFeed) {
            self.ensure_filtered_cache();
        } else if matches!(self.active_section, NavSection::TrendingFormats) {
            self.ensure_trending_formats_cache();
        }

        // Full-width content reserved for only the collapsed 56px rail so the
        // expanding sidebar floats OVER the videos without ever shifting the grid!
        div()
            .relative()
            .size_full()
            .bg(palette::bg())
            .text_color(palette::text_primary())
            .child(
                div()
                    .size_full()
                    .pl(px(56.0))
                    .child(match self.active_section {
                        NavSection::Home => render_home_view(self, window, cx).into_any_element(),
                        NavSection::OutliersFeed => render_feed_view(self, window, cx).into_any_element(),
                        NavSection::Saved => render_saved_view(self, window, cx).into_any_element(),
                        NavSection::Favorites => render_favorites_view(self, cx).into_any_element(),
                        NavSection::ThumbnailGame => render_game_view(self, GameKind::Thumbnail, cx).into_any_element(),
                        NavSection::OutlierGame => render_game_view(self, GameKind::Outlier, cx).into_any_element(),
                        NavSection::TrendingFormats => render_trending_formats_view(self, cx).into_any_element(),
                        NavSection::WordAnalyzer => render_word_analyzer_view(self, cx).into_any_element(),
                        NavSection::Changes => render_changes_view(self).into_any_element(),
                        NavSection::MyChannel => render_my_channel_view(self, window, cx).into_any_element(),
                        NavSection::Trends => render_trends_view(self).into_any_element(),
                        NavSection::ExportImport => render_export_import_view(self, cx).into_any_element(),
                        NavSection::Cleanup => render_cleanup_view(self, cx).into_any_element(),
                        NavSection::Settings => render_settings_view(self, window, cx).into_any_element(),
                    }),
            )
            // Floating overlay sidebar (never pushes or reflows the grid, occludes clicks behind it)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .bottom_0()
                    .occlude()
                    .child(render_sidebar(self, window, cx)),
            )
            // Floating frosted-glass Filters & Views dialog
            .when(self.show_filters_panel, |el| {
                el.child(render_filters_dialog(self, window, cx))
            })
            // Floating Video Note Editor modal (accessible from Bookmarks & any 3-dot card menu)
            .when_some(self.editing_note_video_id.clone(), |el, note_vid_id| {
                let vid_title = self
                    .videos
                    .iter()
                    .find(|v| v.video_id == note_vid_id)
                    .map(|v| v.title.clone())
                    .unwrap_or_else(|| note_vid_id.clone());
                el.child(
                    div()
                        .id("video-note-backdrop")
                        .absolute()
                        .inset_0()
                        .bg(gpui_kit::Hsla {
                            a: 0.65,
                            ..palette::bg()
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .occlude()
                        .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(|this, _, _, cx| {
                            this.close_note_editor(cx);
                        }))
                        .child(
                            div()
                                .id("video-note-dialog")
                                .w(px(560.0))
                                .max_w(gpui_kit::relative(0.9))
                                .p_5()
                                .rounded(px(18.0))
                                .border_1()
                                .border_color(palette::emerald_border())
                                .bg(palette::surface_elevated())
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(palette::text_primary())
                                        .child("Video Note"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(palette::text_secondary())
                                        .truncate()
                                        .child(vid_title),
                                )
                                .child(crate::ui::uiverse_input::uiverse_input_field(
                                    &self.note_input,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            gpui_kit::component::button::Button::new("note-cancel-btn")
                                                .small()
                                                .outline()
                                                .rounded_full()
                                                .label("Cancel")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.close_note_editor(cx);
                                                })),
                                        )
                                        .child(
                                            gpui_kit::component::button::Button::new("note-save-btn")
                                                .small()
                                                .primary()
                                                .rounded_full()
                                                .label("Save Note")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.save_active_note(window, cx);
                                                })),
                                        ),
                                ),
                        ),
                )
            })
            .into_any_element()
    }
}
