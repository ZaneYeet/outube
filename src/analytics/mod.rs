use chrono::{DateTime, Utc};

use crate::models::{Video, VideoSnapshot};

/// Minimum age in hours used when computing VPH to avoid division by zero
/// on videos published seconds ago.
const MIN_AGE_HOURS: f64 = 0.25;

/// Default age window (in hours) for flagging early breakout videos.
pub const EARLY_BREAKOUT_MAX_AGE_HOURS: f64 = 72.0;

/// Compute the median of a slice of view counts.
///
/// Returns `0.0` for empty slices. For even-length slices, returns the average
/// of the two middle values.
pub fn median(values: &[u64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] as f64 + sorted[mid] as f64) / 2.0
    } else {
        sorted[mid] as f64
    }
}

/// Compute a trimmed mean by discarding `trim_fraction` from both ends of the
/// sorted sample. Falls back to the plain median when the sample is too small
/// to trim cleanly.
pub fn trimmed_mean(values: &[u64], trim_fraction: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let fraction = trim_fraction.clamp(0.0, 0.4);
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let trim = (sorted.len() as f64 * fraction).floor() as usize;
    if trim * 2 >= sorted.len() {
        return median(&sorted);
    }
    let slice = &sorted[trim..sorted.len() - trim];
    let sum: f64 = slice.iter().map(|&v| v as f64).sum();
    sum / slice.len() as f64
}

/// Compute `video_views / baseline_views`.
///
/// Returns `0.0` if `baseline_views <= 0.0` (e.g., new channel with zero views).
pub fn compute_outlier_score(video_views: u64, baseline_views: f64) -> f64 {
    if baseline_views <= 0.0 || !baseline_views.is_finite() {
        return 0.0;
    }
    video_views as f64 / baseline_views
}

/// Compute average Views Per Hour since publication.
pub fn compute_vph(views: u64, published_at: DateTime<Utc>, now: DateTime<Utc>) -> f64 {
    let raw_hours = (now - published_at).num_seconds() as f64 / 3600.0;
    let age_hours = raw_hours.max(MIN_AGE_HOURS);
    views as f64 / age_hours
}

/// Compute incremental VPH between two consecutive snapshots.
///
/// Returns `0.0` when elapsed time is non-positive or views did not grow.
pub fn compute_vph_delta(previous: &VideoSnapshot, current: &VideoSnapshot) -> f64 {
    let elapsed_hours = (current.captured_at - previous.captured_at).num_seconds() as f64 / 3600.0;
    if elapsed_hours <= 0.0 {
        return 0.0;
    }
    let view_delta = current.views.saturating_sub(previous.views);
    view_delta as f64 / elapsed_hours
}

/// Compute engagement rate `(likes + comments) / views`.
///
/// Returns `None` if `views == 0` or both `likes` and `comments` are hidden.
pub fn compute_engagement_rate(
    views: u64,
    likes: Option<u64>,
    comments: Option<u64>,
) -> Option<f64> {
    if views == 0 || (likes.is_none() && comments.is_none()) {
        return None;
    }
    let numerator = likes.unwrap_or(0) as f64 + comments.unwrap_or(0) as f64;
    Some(numerator / views as f64)
}

/// Classify a video as a Short using duration threshold (typically 60 seconds).
pub fn is_short(duration_sec: u32, threshold_sec: u32) -> bool {
    duration_sec > 0 && duration_sec <= threshold_sec
}

/// Zero-quota, multi-signal Shorts classifier handling YouTube's 3-minute (180s) Shorts limit
/// and short long-form videos (< 3 min) without spending extra API quota.
///
/// Signal order:
/// 1. `duration_sec > 180` -> definitively Long-form (`false`).
/// 2. Explicit `/shorts/` URL -> definitively Short (`true`).
/// 3. Explicit Shorts hashtags/tags in title or tags (`#shorts`, `#ytshorts`, etc.) -> Short (`true`).
/// 4. Cached thumbnail portrait aspect ratio (`height > width`) -> Short (`true`).
/// 5. Strong Long-form signals (`official trailer`, `official music video`, `full episode`, etc.) -> Long-form (`false`).
/// 6. Fallback: `duration_sec > 0 && duration_sec <= threshold_sec`.
pub fn is_short_robust(
    duration_sec: u32,
    threshold_sec: u32,
    title: &str,
    tags: &[String],
    url: &str,
    thumb_dims: Option<(u32, u32)>,
) -> bool {
    // YouTube Shorts hard maximum is 3 minutes (180s).
    if duration_sec > 180 {
        return false;
    }

    let url_low = url.to_ascii_lowercase();
    if url_low.contains("/shorts/") {
        return true;
    }

    let title_low = title.to_ascii_lowercase();
    const SHORTS_MARKERS: &[&str] = &[
        "#shorts",
        "#short",
        "#ytshorts",
        "#youtubeshorts",
        "#viralshorts",
        "#trendingshorts",
        "#shortsvideo",
        "#shortsfeed",
    ];
    if SHORTS_MARKERS.iter().any(|m| {
        title_low.contains(m)
            && title_low
                .match_indices(m)
                .any(|(idx, matched)| {
                    let after = title_low.as_bytes().get(idx + matched.len());
                    after.is_none_or(|b| !b.is_ascii_alphanumeric())
                })
    }) {
        return true;
    }
    if tags.iter().any(|t| {
        let tl = t.trim().to_ascii_lowercase();
        matches!(
            tl.as_str(),
            "shorts" | "#shorts" | "short" | "youtube shorts" | "ytshorts" | "shortsvideo"
        )
    }) {
        return true;
    }

    // Zero-quota aspect-ratio check on locally cached thumbnail.
    // Note: YouTube frequently serves 16:9 blurred-pillarbox thumbnails for Shorts,
    // so landscape dimensions do NOT prove a video is Long-form; only a true
    // portrait image (height > width) is treated as a positive Shorts signal.
    if let Some((w, h)) = thumb_dims
        && h > w
        && w > 0
        && (h as f64 / w as f64) >= 1.25
    {
        return true;
    }

    // Prevent trailers/teasers/music videos in the 61..=180s (or <=60s) range from polluting Shorts.
    const LONG_FORM_MARKERS: &[&str] = &[
        "official trailer",
        "teaser trailer",
        "official music video",
        "official audio",
        "lyric video",
        "full episode",
        "#trailer",
        "#musicvideo",
    ];
    if LONG_FORM_MARKERS.iter().any(|m| title_low.contains(m)) {
        return false;
    }

    // Ambiguous 61..=180s without explicit Shorts signals defaults to Long-form.
    is_short(duration_sec, threshold_sec)
}

/// Flag recent videos (< 72h old) whose current VPH exceeds the channel's
/// typical early velocity by at least 1.5x.
pub fn is_age_adjusted_breakout(
    published_at: DateTime<Utc>,
    now: DateTime<Utc>,
    vph: f64,
    channel_early_vph_median: f64,
) -> bool {
    let age_hours = (now - published_at).num_seconds() as f64 / 3600.0;
    if !(0.0..=EARLY_BREAKOUT_MAX_AGE_HOURS).contains(&age_hours) {
        return false;
    }
    if channel_early_vph_median <= 0.0 {
        return vph > 0.0;
    }
    vph >= channel_early_vph_median * 1.5
}

/// Recompute separate Long-form and Shorts baselines for a single channel's
/// videos and update each video's outlier score, VPH, engagement rate, and
/// age-adjusted breakout flag in place.
///
/// Returns `(median_long_views, median_short_views, early_vph_median)`.
pub fn recompute_channel_metrics(
    videos: &mut [Video],
    baseline_window_n: usize,
    short_threshold_sec: u32,
    now: DateTime<Utc>,
) -> (f64, f64, f64) {
    let window = baseline_window_n.max(1);

    // Ensure format classification is consistent before separating baselines
    // using zero-quota multi-signal detection (duration, URL, hashtags/tags, cached thumbnail aspect ratio).
    for video in videos.iter_mut() {
        let thumb_dims = crate::cache::cached_thumbnail_dimensions(&video.video_id);
        video.is_short = is_short_robust(
            video.duration_sec,
            short_threshold_sec,
            &video.title,
            &video.tags,
            &video.url,
            thumb_dims,
        );
    }

    // Sort indices by publish date descending so baseline uses the last N uploads.
    let mut indices: Vec<usize> = (0..videos.len()).collect();
    indices.sort_by(|&a, &b| videos[b].published_at.cmp(&videos[a].published_at));

    let long_views: Vec<u64> = indices
        .iter()
        .map(|&i| &videos[i])
        .filter(|v| !v.is_short)
        .take(window)
        .map(|v| v.views)
        .collect();

    let short_views: Vec<u64> = indices
        .iter()
        .map(|&i| &videos[i])
        .filter(|v| v.is_short)
        .take(window)
        .map(|v| v.views)
        .collect();

    let median_long = median(&long_views);
    let median_short = median(&short_views);

    let early_vphs: Vec<u64> = indices
        .iter()
        .map(|&i| &videos[i])
        .take(window)
        .map(|v| compute_vph(v.views, v.published_at, now).round() as u64)
        .collect();
    let early_vph_median = median(&early_vphs);

    for video in videos.iter_mut() {
        let baseline = if video.is_short {
            median_short
        } else {
            median_long
        };
        video.outlier_score = compute_outlier_score(video.views, baseline);
        video.vph = compute_vph(video.views, video.published_at, now);
        video.engagement_rate = compute_engagement_rate(video.views, video.likes, video.comments);
        video.age_adjusted_flag =
            is_age_adjusted_breakout(video.published_at, now, video.vph, early_vph_median);
    }

    (median_long, median_short, early_vph_median)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn sample_video(id: &str, views: u64, duration_sec: u32, hours_ago: i64) -> Video {
        Video {
            video_id: id.to_string(),
            channel_id: "UCtest".to_string(),
            channel_title: "Test Channel".to_string(),
            title: format!("Video {id}"),
            published_at: Utc::now() - Duration::hours(hours_ago),
            duration_sec,
            is_short: duration_sec <= 60,
            views,
            likes: Some(views / 20),
            comments: Some(views / 100),
            outlier_score: 0.0,
            vph: 0.0,
            engagement_rate: None,
            age_adjusted_flag: false,
            thumbnail_url: String::new(),
            url: format!("https://www.youtube.com/watch?v={id}"),
            tags: Vec::new(),
            language: "en".to_string(),
        }
    }

    #[test]
    fn median_should_return_zero_when_empty() {
        assert_eq!(median(&[]), 0.0);
    }

    #[test]
    fn median_should_handle_odd_and_even_lengths() {
        assert_eq!(median(&[500, 100, 300]), 300.0);
        assert_eq!(median(&[100, 200, 300, 400]), 250.0);
    }

    #[test]
    fn median_should_handle_single_element() {
        assert_eq!(median(&[42]), 42.0);
    }

    #[test]
    fn trimmed_mean_should_ignore_extreme_outliers() {
        // Discarding 20% from each end drops 10 and 1_000_000.
        let values = [10, 100, 100, 100, 1_000_000];
        assert_eq!(trimmed_mean(&values, 0.2), 100.0);
    }

    #[test]
    fn outlier_score_should_return_zero_when_baseline_is_zero() {
        assert_eq!(compute_outlier_score(10_000, 0.0), 0.0);
    }

    #[test]
    fn outlier_score_should_divide_views_by_baseline() {
        assert!((compute_outlier_score(35_000, 10_000.0) - 3.5).abs() < 1e-6);
    }

    #[test]
    fn vph_should_clamp_minimum_age_for_brand_new_videos() {
        let now = Utc::now();
        assert_eq!(compute_vph(100, now, now), 400.0);
    }

    #[test]
    fn vph_delta_should_compute_growth_rate_between_snapshots() {
        let t0 = Utc::now() - Duration::hours(4);
        let t1 = Utc::now();
        let s0 = VideoSnapshot {
            id: 1,
            video_id: "v1".into(),
            captured_at: t0,
            views: 1_000,
            likes: None,
            comments: None,
        };
        let s1 = VideoSnapshot {
            id: 2,
            video_id: "v1".into(),
            captured_at: t1,
            views: 5_000,
            likes: None,
            comments: None,
        };
        assert!((compute_vph_delta(&s0, &s1) - 1_000.0).abs() < 1.0);
    }

    #[test]
    fn engagement_rate_should_return_none_when_views_are_zero() {
        assert_eq!(compute_engagement_rate(0, Some(10), Some(5)), None);
    }

    #[test]
    fn engagement_rate_should_handle_hidden_counts() {
        assert_eq!(compute_engagement_rate(1_000, None, None), None);
        assert_eq!(compute_engagement_rate(1_000, Some(50), None), Some(0.05));
    }

    #[test]
    fn recompute_should_separate_long_form_and_shorts_baselines() {
        let now = Utc::now();
        let mut videos = vec![
            // Long-form videos: median 10_000 -> v3 is 4.0x
            sample_video("l1", 10_000, 600, 200),
            sample_video("l2", 10_000, 720, 150),
            sample_video("l3", 40_000, 900, 24),
            // Shorts: median 500_000 -> must NOT skew long-form baseline
            sample_video("s1", 500_000, 45, 100),
            sample_video("s2", 500_000, 30, 50),
        ];

        let (long_med, short_med, _) = recompute_channel_metrics(&mut videos, 20, 60, now);

        assert_eq!(long_med, 10_000.0);
        assert_eq!(short_med, 500_000.0);
        assert!((videos[2].outlier_score - 4.0).abs() < 1e-6);
        assert!((videos[3].outlier_score - 1.0).abs() < 1e-6);
    }

    #[test]
    fn title_format_detector_should_respect_word_boundaries() {
        // Must NOT falsely match "pranking" as "ranking" / "I Ranked Every".
        let prank = detect_title_formats("Pranking Every Friend For 24 Hours");
        assert!(
            !prank.contains(&"I Ranked Every [Item]"),
            "pranking must not match I Ranked Every: {prank:?}"
        );
        assert!(
            !prank.contains(&"I Tried [Challenge]"),
            "must not match I Tried without explicit challenge phrasing: {prank:?}"
        );

        // Must match genuine ranking formats.
        assert!(detect_title_formats("I Ranked Every MCU Movie").contains(&"I Ranked Every [Item]"));
        assert!(detect_title_formats("Ranking Every iPhone Ever Made").contains(&"I Ranked Every [Item]"));
        assert!(detect_title_formats("Ultimate Tier List of Coding Languages").contains(&"I Ranked Every [Item]"));

        // Must NOT match "revs", "devs", "fridays", "holidays".
        assert!(detect_title_formats("Best Devs Talk About Fridays and Holidays").is_empty());

        // Must match genuine comparison, explainer, listicle, and challenge titles.
        assert!(detect_title_formats("Rust vs C++: Speed Test").contains(&"[A] vs [B]"));
        assert!(detect_title_formats("Every Programming Language Explained in 10 Minutes").contains(&"Every [Topic] Explained"));
        assert!(detect_title_formats("I Spent 100 Hours Building a Game").contains(&"I Tried [Challenge]"));
        assert!(detect_title_formats("7 Mistakes Every Beginner Makes").contains(&"[Number] Things / Secrets"));
        assert!(detect_title_formats("How I Built a $10K/mo App").contains(&"How I [Verb / Result]"));
        assert!(detect_title_formats("What If the Moon Disappeared?").contains(&"What If [Scenario]?"));
    }

    #[test]
    fn robust_shorts_detection_should_handle_over_60s_shorts_and_under_3m_long_form() {
        // 150s video with #shorts hashtag => Short
        assert!(is_short_robust(
            150,
            60,
            "Insane Trick Shot #shorts",
            &[],
            "https://www.youtube.com/watch?v=abc",
            None
        ));

        // 120s video with portrait cached thumbnail => Short
        assert!(is_short_robust(
            120,
            60,
            "Quick Cooking Tip",
            &[],
            "https://www.youtube.com/watch?v=abc",
            Some((180, 320))
        ));

        // 120s video with /shorts/ URL => Short
        assert!(is_short_robust(
            120,
            60,
            "Quick Clip",
            &[],
            "https://www.youtube.com/shorts/abc123",
            None
        ));

        // 120s landscape explainer with no Shorts signal => Long-form
        assert!(!is_short_robust(
            120,
            60,
            "Why Bridges Collapse",
            &["engineering".to_string()],
            "https://www.youtube.com/watch?v=abc",
            Some((320, 180))
        ));

        // 55s official trailer => Long-form
        assert!(!is_short_robust(
            55,
            60,
            "New Sci-Fi Movie Official Trailer",
            &[],
            "https://www.youtube.com/watch?v=abc",
            Some((320, 180))
        ));

        // > 180s video even with #shorts tag => Long-form (YouTube Shorts hard cap is 3m)
        assert!(!is_short_robust(
            210,
            60,
            "Full Breakdown #shorts",
            &["shorts".to_string()],
            "https://www.youtube.com/watch?v=abc",
            Some((180, 320))
        ));

        // Word boundary: "#shortcuts" must NOT falsely match "#short"
        assert!(!is_short_robust(
            140,
            60,
            "Top Mac #shortcuts for devs",
            &[],
            "https://www.youtube.com/watch?v=abc",
            None
        ));
    }
}

/// Canonical list of zero-AI trending title formats.
pub const FORMAT_LABELS: &[&str] = &[
    "How I [Verb / Result]",
    "Why [Topic / Belief] Fails",
    "Every [Topic] Explained",
    "I Tried [Challenge]",
    "I Ranked Every [Item]",
    "What If [Scenario]?",
    "[A] vs [B]",
    "[Number] Things / Secrets",
];

/// Split a title into lowercase word tokens with punctuation stripped, keeping
/// internal apostrophes so contractions like `i'd` or `don't` remain intact.
fn tokenize_title(title: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                cur.push(lc);
            }
        } else if (ch == '\'' || ch == '\u{2019}') && !cur.is_empty() {
            cur.push('\'');
        } else if !cur.is_empty() {
            while cur.ends_with('\'') {
                cur.pop();
            }
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
        }
    }
    while cur.ends_with('\'') {
        cur.pop();
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

fn contains_seq(tokens: &[String], seq: &[&str]) -> bool {
    if seq.is_empty() || tokens.len() < seq.len() {
        return false;
    }
    tokens
        .windows(seq.len())
        .any(|w| w.iter().zip(seq.iter()).all(|(a, b)| a == b))
}

fn starts_with_seq(tokens: &[String], seq: &[&str]) -> bool {
    tokens.len() >= seq.len() && tokens.iter().zip(seq.iter()).all(|(a, b)| a == b)
}

fn is_number_token(tok: &str) -> bool {
    tok.chars().all(|c| c.is_ascii_digit())
        || matches!(
            tok,
            "one" | "two" | "three" | "four" | "five" | "six" | "seven" | "eight" | "nine" | "ten"
        )
}

/// Result of local, zero-AI outlier scoring for a word or short title phrase.
#[derive(Debug, Clone, Default)]
pub struct WordAnalysisReport {
    pub query: String,
    pub match_count: usize,
    pub avg_outlier_score: f64,
    pub median_outlier_score: f64,
    pub high_signal_pct: f64,
    pub total_views: u64,
    pub top_video_indices: Vec<usize>,
}

/// Score a word or short title phrase locally against all videos in memory
/// using **exact whole-word matching only** (never fuzzy search).
pub fn analyze_word_locally(videos: &[Video], query: &str) -> WordAnalysisReport {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return WordAnalysisReport::default();
    }
    let mut matched: Vec<usize> = videos
        .iter()
        .enumerate()
        .filter(|(_, v)| {
            // Search video titles only (never channel names) using exact whole-word matching.
            // Multiple space-separated words must all appear in the title, in any position.
            crate::models::matches_exact_search_query(&v.title, "", trimmed)
        })
        .map(|(i, _)| i)
        .collect();
    if matched.is_empty() {
        return WordAnalysisReport {
            query: trimmed.to_string(),
            ..Default::default()
        };
    }
    matched.sort_unstable_by(|&a, &b| {
        videos[b]
            .outlier_score
            .partial_cmp(&videos[a].outlier_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let match_count = matched.len();
    let total_views: u64 = matched.iter().map(|&i| videos[i].views).sum();
    let sum_score: f64 = matched.iter().map(|&i| videos[i].outlier_score).sum();
    let avg_outlier_score = sum_score / match_count as f64;
    let mut scores: Vec<f64> = matched.iter().map(|&i| videos[i].outlier_score).collect();
    scores.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median_outlier_score = if scores.len() % 2 == 1 {
        scores[scores.len() / 2]
    } else {
        (scores[scores.len() / 2 - 1] + scores[scores.len() / 2]) / 2.0
    };
    let high_signal_count = matched
        .iter()
        .filter(|&&i| videos[i].outlier_score >= 3.0)
        .count();
    let high_signal_pct = (high_signal_count as f64 / match_count as f64) * 100.0;
    matched.truncate(30);
    WordAnalysisReport {
        query: trimmed.to_string(),
        match_count,
        avg_outlier_score,
        median_outlier_score,
        high_signal_pct,
        total_views,
        top_video_indices: matched,
    }
}

/// Robust, word-boundary-safe local title pattern classifier (zero AI required).
///
/// Prevents false substring matches such as `"pranking every"` hitting `"I Ranked Every"`
/// or `"holidays"` hitting `"days"`.
pub fn detect_title_formats(title: &str) -> Vec<&'static str> {
    let tokens = tokenize_title(title);
    if tokens.is_empty() {
        return Vec::new();
    }
    let has = |w: &str| tokens.iter().any(|t| t == w);
    let mut out = Vec::new();

    // 1. How I [Verb / Result]
    if starts_with_seq(&tokens, &["how", "i"])
        || starts_with_seq(&tokens, &["how", "i'd"])
        || contains_seq(&tokens, &["how", "i"])
    {
        out.push("How I [Verb / Result]");
    }

    // 2. Why [Topic / Belief] Fails (must appear near the start as a real "why" question/thesis)
    if tokens.iter().take(3).any(|t| t == "why") {
        out.push("Why [Topic / Belief] Fails");
    }

    // 3. Every [Topic] Explained (requires BOTH explainer signal AND scope/format word)
    let has_explained = has("explained");
    if (has_explained && (has("every") || has("all") || contains_seq(&tokens, &["explained", "in"])))
        || starts_with_seq(&tokens, &["every"]) && has_explained
    {
        out.push("Every [Topic] Explained");
    }

    // 4. I Tried [Challenge] (explicit first-person action or "for N days/hours")
    let has_first_person_challenge = contains_seq(&tokens, &["i", "tried"])
        || contains_seq(&tokens, &["i", "spent"])
        || contains_seq(&tokens, &["i", "survived"])
        || contains_seq(&tokens, &["i", "tested"])
        || contains_seq(&tokens, &["i", "built"])
        || contains_seq(&tokens, &["i", "lived"]);
    let has_duration_challenge = tokens.windows(3).any(|w| {
        w[0] == "for"
            && is_number_token(&w[1])
            && matches!(w[2].as_str(), "hour" | "hours" | "day" | "days" | "week" | "weeks")
            && (has("i") || has("we") || has("my"))
    });
    if has_first_person_challenge || has_duration_challenge {
        out.push("I Tried [Challenge]");
    }

    // 5. I Ranked Every [Item] — strictly whole-word "ranked"/"ranking"/"tier list",
    //    never substrings like "pranking", "cranking", "banking".
    let is_ranking = contains_seq(&tokens, &["i", "ranked"])
        || contains_seq(&tokens, &["ranking", "every"])
        || contains_seq(&tokens, &["ranking", "all"])
        || contains_seq(&tokens, &["ranking", "the"])
        || contains_seq(&tokens, &["tier", "list"])
        || (has("ranking") && tokens.len() >= 3);
    if is_ranking {
        out.push("I Ranked Every [Item]");
    }

    // 6. What If [Scenario]?
    if contains_seq(&tokens, &["what", "if"]) {
        out.push("What If [Scenario]?");
    }

    // 7. [A] vs [B] — must be a standalone token strictly between two words.
    if tokens.len() >= 3
        && tokens[1..tokens.len() - 1]
            .iter()
            .any(|t| t == "vs" || t == "versus")
    {
        out.push("[A] vs [B]");
    }

    // 8. [Number] Things / Secrets / Mistakes — number followed within 3 words by a listicle noun.
    const LISTICLE_NOUNS: &[&str] = &[
        "ways", "things", "secrets", "mistakes", "tips", "rules", "reasons", "habits", "lessons",
        "signs", "hacks", "facts", "steps", "tricks",
    ];
    let is_listicle = tokens.iter().enumerate().any(|(i, tok)| {
        if !is_number_token(tok) {
            return false;
        }
        tokens
            .iter()
            .skip(i + 1)
            .take(3)
            .any(|next| LISTICLE_NOUNS.contains(&next.as_str()))
    });
    if is_listicle {
        out.push("[Number] Things / Secrets");
    }

    out
}
