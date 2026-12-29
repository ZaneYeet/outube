#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod analytics;
mod app;
mod cache;
mod db;
mod logger;
mod models;
mod player;
mod security;
mod theme;
mod ui;
mod youtube;

use gpui_kit::{AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};

use crate::app::OutlierRadarApp;
use crate::theme::apply_amoled_theme;

fn run_headless_pre_reset_scrape() {
    let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    else {
        return;
    };
    let Ok(mut db) = crate::db::Database::open(crate::db::Database::resolved_path()) else {
        return;
    };
    let mut settings = db.load_settings().unwrap_or_default();
    if !settings.auto_scrape_before_reset {
        return;
    }
    if settings.ensure_quota_fresh(chrono::Utc::now()) {
        let _ = db.save_settings(&settings);
    }
    let remaining = 10_000u32.saturating_sub(settings.api_quota_used_today);
    if remaining < 10 || settings.youtube_api_key.trim().is_empty() {
        return;
    }

    logger::notify_os(
        "OuTube Auto-Scrape Started",
        format!(
            "Running pre-reset background scrape ({remaining} quota units remaining before midnight PT / 1:30 PM IST)."
        ),
    );

    let api_key = settings.youtube_api_key.clone();
    let niche = settings.target_niche.clone();
    let window_n = settings.baseline_window_n;
    let short_thresh = settings.short_duration_threshold_sec;
    let languages = settings.selected_languages.clone();
    let languages_api = settings.selected_languages.clone();
    let skip_ids = db.recently_synced_channel_ids(chrono::Utc::now(), 24, 168);
    let topic_cursor = settings.scrape_topic_cursor;
    let cat_cursor = settings.scrape_category_cursor;
    let mut db_writer = db.clone();

    let (spent, inserted_total, updated_total, next_topic, next_cat) = rt.block_on(async move {
        let api = crate::youtube::YouTubeDataApiSource::new(api_key);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(
            Option<crate::models::Channel>,
            Vec<crate::models::Video>,
            u32,
            usize,
            usize,
        )>();
        let handle = tokio::spawn(async move {
            let mut total_spent = 0u32;
            let mut total_new = 0usize;
            let mut total_updated = 0usize;
            while let Some((opt_ch, mut ch_videos, s, _, _)) = rx.recv().await {
                total_spent = s;
                ch_videos.retain(|v| crate::youtube::is_allowed_language(&v.language, &languages));
                if ch_videos.is_empty() {
                    continue;
                }
                let now = chrono::Utc::now();
                let ch_out = opt_ch.map(|mut ch| {
                    let (lm, sm, ev) = crate::analytics::recompute_channel_metrics(
                        &mut ch_videos,
                        window_n,
                        short_thresh,
                        now,
                    );
                    ch.median_long_views = lm;
                    ch.median_short_views = sm;
                    ch.early_vph_median = ev;
                    ch.last_synced_at = Some(now);
                    ch
                });
                if let Ok((new_n, upd_n)) =
                    db_writer.upsert_channel_batch(ch_out.as_ref(), &ch_videos, now)
                {
                    total_new += new_n;
                    total_updated += upd_n;
                }
            }
            (total_spent, total_new, total_updated)
        });
        let outcome = tokio::time::timeout(
            std::time::Duration::from_secs(360),
            api.discover_outliers_streaming(
                &niche,
                remaining,
                window_n,
                &languages_api,
                &skip_ids,
                topic_cursor,
                cat_cursor,
                tx,
            ),
        )
        .await;
        let (streamed_spent, total_new, total_updated) = handle.await.unwrap_or((0, 0, 0));
        match outcome {
            Ok(Ok(out)) => (
                out.quota_used.max(streamed_spent),
                total_new,
                total_updated,
                out.next_topic_cursor,
                out.next_category_cursor,
            ),
            _ => (streamed_spent, total_new, total_updated, topic_cursor, cat_cursor),
        }
    });

    settings.api_quota_used_today = settings.api_quota_used_today.saturating_add(spent).min(10_000);
    settings.scrape_topic_cursor = next_topic;
    settings.scrape_category_cursor = next_cat;
    let _ = db.save_settings(&settings);
    logger::notify_os(
        "OuTube Auto-Scrape Complete",
        format!(
            "Added {inserted_total} new and updated {updated_total} videos ({spent} quota units used)."
        ),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--play-video")
        && let Some(video_id) = args.get(pos + 1)
    {
        logger::init();
        logger::info(format!("Launching ephemeral WebView2 player for {video_id}"));
        player::run_video_player_window(video_id);
        logger::info("Ephemeral WebView2 player exited");
        return;
    }

    logger::init();
    if args.iter().any(|a| a == "--auto-scrape-reset") {
        logger::info("Running headless --auto-scrape-reset scrape");
        run_headless_pre_reset_scrape();
        logger::info("Finished headless --auto-scrape-reset scrape");
        return;
    }

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            apply_amoled_theme(cx);

            let bounds = Bounds::centered(None, size(px(1380.0), px(860.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1024.0), px(640.0))),
                titlebar: Some(gpui_kit::TitlebarOptions {
                    title: Some("OuTube".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                // Scale rem-based typography, padding, and components across the entire app.
                window.set_rem_size(px(18.5));
                cx.new(|cx| OutlierRadarApp::new(window, cx))
            })
            .expect("failed to open OuTube window");
        });
}
