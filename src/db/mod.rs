use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// Process-wide mutex serializing SQLite write transactions so background scraper,
/// Shorts reclassification, and UI actions never race into `database is locked`.
fn db_write_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

use chrono::{DateTime, Duration, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use thiserror::Error;

use crate::models::{
    AiAnalysis, AnalysisType, AppSettings, Channel, GameConfig, GameHistoryEntry, GameKind,
    GameRoundRecord, TitleChangeRecord, Video, VideoSnapshot, Watchlist,
};

/// Default SQLite filename stored in the user-selected (e.g. Google Drive) folder.
pub const DEFAULT_DB_FILENAME: &str = "yt_outlier_radar.db";

/// Current schema version applied by the migration runner.
const SCHEMA_VERSION: i32 = 4;

/// Maximum saved history sessions retained per game kind.
pub const MAX_GAME_HISTORY_PER_KIND: usize = 50;

/// Maximum rows deleted per chunk during large maintenance deletes so
/// rollback journals and lock windows stay bounded even on huge tables.
const DELETE_BATCH_SIZE: usize = 5_000;

/// Shared SELECT projection for `Video` rows (avoids duplicated column lists).
const VIDEO_SELECT_COLUMNS: &str = "
    v.video_id, v.channel_id, COALESCE(c.title, v.channel_id), v.title,
    v.published_at, v.duration_sec, v.is_short, v.views, v.likes, v.comments,
    v.outlier_score, v.vph, v.engagement_rate, v.age_adjusted_flag,
    v.thumbnail_url, v.url, v.tags_json, COALESCE(v.language, 'en')
";

/// Domain errors for SQLite persistence and Google Drive sync safety.
#[derive(Debug, Error)]
pub enum DbError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error(
        "database file was modified externally (for example by Google Drive sync). \
         Reload or create a backup snapshot before writing."
    )]
    ExternalModificationDetected,
}

/// Bundled result of a full UI refresh loaded over a **single** SQLite connection.
#[derive(Debug, Clone)]
pub struct ReloadSnapshot {
    pub channels: Vec<Channel>,
    pub videos: Vec<Video>,
    pub title_changes: Vec<TitleChangeRecord>,
    pub all_analyses: Vec<AiAnalysis>,
    pub selected_video_id: Option<String>,
    pub selected_snapshots: Vec<VideoSnapshot>,
    pub selected_analyses: Vec<AiAnalysis>,
}

/// Manages a single SQLite file configured for Google Drive sync safety.
///
/// Uses `PRAGMA journal_mode = DELETE` and `PRAGMA synchronous = FULL` so no
/// drifting `-wal` / `-shm` sidecar files are left behind between cloud syncs.
#[derive(Debug, Clone)]
pub struct Database {
    path: PathBuf,
    last_known_mtime: Option<SystemTime>,
}

impl Database {
    /// Open or initialize the database at `path` and run pending migrations.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, DbError> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut db = Self {
            path,
            last_known_mtime: None,
        };
        let conn = db.connect_raw()?;
        // Set journal_mode=DELETE ONCE on open (after busy_timeout is already set)
        // so subsequent short-lived read/write connections never fight for write locks.
        let _ = conn.execute_batch(
            "PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;",
        );
        run_migrations(&conn)?;
        drop(conn);
        db.refresh_mtime();
        Ok(db)
    }

    /// Return the resolved default database path inside the OS app-data folder.
    pub fn default_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("yt-outlier-radar").join(DEFAULT_DB_FILENAME)
    }

    fn location_pointer_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("yt-outlier-radar").join("db_location.txt")
    }

    /// Return the last user-selected DB path (if it still exists or its folder exists),
    /// otherwise fall back to `default_path()`.
    pub fn resolved_path() -> PathBuf {
        let pointer = Self::location_pointer_path();
        if let Ok(raw) = std::fs::read_to_string(&pointer) {
            let candidate = PathBuf::from(raw.trim());
            if !raw.trim().is_empty()
                && candidate
                    .parent()
                    .map(|p| p.exists())
                    .unwrap_or(false)
            {
                return candidate;
            }
        }
        Self::default_path()
    }

    /// Persist a newly chosen database path so subsequent launches reopen the same location.
    pub fn remember_path(path: &Path) {
        #[cfg(test)]
        {
            let _ = path;
            return;
        }
        #[cfg(not(test))]
        {
            let pointer = Self::location_pointer_path();
            if let Some(parent) = pointer.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&pointer, path.to_string_lossy().as_bytes());
        }
    }

    /// Return `channel_id`s synced recently enough to skip during discovery:
    /// - tracked channels (notes not starting with "Discovered"): skipped if synced within `tracked_max_age_hours`
    /// - discovered channels: skipped if synced within `discovered_max_age_hours`
    /// Channels with an active early-breakout video (< 72h old) are never skipped.
    pub fn recently_synced_channel_ids(
        &self,
        now: DateTime<Utc>,
        tracked_max_age_hours: i64,
        discovered_max_age_hours: i64,
    ) -> std::collections::HashSet<String> {
        let mut skip = std::collections::HashSet::new();
        let Ok(conn) = self.connect_raw() else {
            return skip;
        };

        let mut active_breakouts = std::collections::HashSet::new();
        match conn.prepare(
            "SELECT channel_id
             FROM videos
             WHERE age_adjusted_flag = 1 AND published_at >= ?1",
        ) {
            Ok(mut stmt) => {
                let cutoff_72h = (now - chrono::Duration::hours(72)).to_rfc3339();
                if let Ok(rows) = stmt.query_map(params![cutoff_72h], |row| row.get::<_, String>(0))
                {
                    for id in rows.flatten() {
                        active_breakouts.insert(id);
                    }
                }
            }
            Err(err) => {
                tracing::warn!(%err, "failed to prepare active early-breakout query");
            }
        }

        if let Ok(mut stmt) =
            conn.prepare("SELECT channel_id, last_synced_at, notes FROM channels WHERE last_synced_at IS NOT NULL")
            && let Ok(rows) = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2).unwrap_or_default(),
                ))
            })
        {
            for (ch_id, ts_str, notes) in rows.flatten() {
                if active_breakouts.contains(&ch_id) {
                    continue;
                }
                let Ok(synced_at) = DateTime::parse_from_rfc3339(&ts_str) else {
                    continue;
                };
                let age_hours = (now - synced_at.with_timezone(&Utc)).num_hours();
                let is_discovered = notes.starts_with("Discovered");
                let limit = if is_discovered {
                    discovered_max_age_hours
                } else {
                    tracked_max_age_hours
                };
                if age_hours < limit {
                    skip.insert(ch_id);
                }
            }
        }
        skip
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Open a short-lived connection with Google Drive-safe PRAGMAs enabled.
    /// Sets `busy_timeout` FIRST so concurrent threads (or Google Drive briefly
    /// touching the file) wait cleanly instead of failing with `database is locked`.
    fn connect_raw(&self) -> Result<Connection, DbError> {
        let mut last_err = None;
        for attempt in 0..5u64 {
            match Connection::open(&self.path) {
                Ok(conn) => {
                    let _ = conn.busy_timeout(std::time::Duration::from_secs(15));
                    match conn.execute_batch(
                        "PRAGMA busy_timeout = 15000;
                         PRAGMA foreign_keys = ON;
                         PRAGMA temp_store = MEMORY;
                         PRAGMA cache_size = -65536;
                         PRAGMA mmap_size = 268435456;",
                    ) {
                        Ok(()) => return Ok(conn),
                        Err(e) => {
                            let msg = e.to_string().to_ascii_lowercase();
                            if (msg.contains("locked") || msg.contains("busy")) && attempt < 4 {
                                last_err = Some(e);
                                std::thread::sleep(std::time::Duration::from_millis(
                                    120 * (attempt + 1),
                                ));
                                continue;
                            }
                            return Err(DbError::Sqlite(e));
                        }
                    }
                }
                Err(e) => {
                    let msg = e.to_string().to_ascii_lowercase();
                    if (msg.contains("locked") || msg.contains("busy")) && attempt < 4 {
                        last_err = Some(e);
                        std::thread::sleep(std::time::Duration::from_millis(120 * (attempt + 1)));
                        continue;
                    }
                    return Err(DbError::Sqlite(e));
                }
            }
        }
        Err(DbError::Sqlite(last_err.unwrap()))
    }

    /// Check whether the DB file changed externally (e.g., synced from another machine).
    pub fn has_external_modification(&self) -> bool {
        let Some(known) = self.last_known_mtime else {
            return false;
        };
        match std::fs::metadata(&self.path).and_then(|m| m.modified()) {
            Ok(current) => current != known,
            Err(_) => false,
        }
    }

    /// Update the recorded mtime after a successful local write or reload.
    pub fn refresh_mtime(&mut self) {
        self.last_known_mtime = std::fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .ok();
    }

    /// Create a clean point-in-time `.db` backup snapshot at `dest_path`.
    pub fn backup_snapshot(&self, dest_path: &Path) -> Result<(), DbError> {
        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = self.connect_raw()?;
        let dest_str = dest_path.to_string_lossy();
        conn.execute("VACUUM INTO ?1;", params![dest_str.as_ref()])?;
        Ok(())
    }

    /// Move the current database file to `dest_path`, preserving all data.
    ///
    /// - If `dest_path` already exists, it is safely backed up to a `.bak.<ts>` file first.
    /// - Tries an atomic `std::fs::rename` first; on cross-drive / cloud-mount errors,
    ///   falls back to `VACUUM INTO` a staging file, verifies it, swaps it into place,
    ///   and removes the old database file.
    pub fn move_to_path(&mut self, dest_path: &Path) -> Result<Self, DbError> {
        let same_path = std::fs::canonicalize(&self.path)
            .ok()
            .zip(std::fs::canonicalize(dest_path).ok())
            .is_some_and(|(a, b)| a == b)
            || self.path == dest_path;
        if same_path {
            return Ok(self.clone());
        }

        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());

        // Preserve any pre-existing database in the destination folder as a timestamped backup.
        if dest_path.exists() {
            let ts = Utc::now().format("%Y%m%d_%H%M%S");
            let bak_name = format!(
                "{}.bak.{ts}",
                dest_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(DEFAULT_DB_FILENAME)
            );
            let bak_path = dest_path.with_file_name(bak_name);
            std::fs::rename(dest_path, &bak_path)?;
        }

        // Fast path: same-volume rename.
        if self.path.exists() {
            if std::fs::rename(&self.path, dest_path).is_err() {
                // Cross-drive / virtual-mount fallback: atomic SQLite VACUUM INTO staging file.
                let staging = dest_path.with_extension("db.moving_tmp");
                let _ = std::fs::remove_file(&staging);
                {
                    let conn = self.connect_raw()?;
                    let staging_str = staging.to_string_lossy();
                    conn.execute("VACUUM INTO ?1;", params![staging_str.as_ref()])?;
                }
                let staging_len = std::fs::metadata(&staging).map(|m| m.len()).unwrap_or(0);
                if staging_len == 0 {
                    let _ = std::fs::remove_file(&staging);
                    return Err(DbError::Io(std::io::Error::other(
                        "moved database staging file was empty",
                    )));
                }
                std::fs::rename(&staging, dest_path)?;
                let _ = std::fs::remove_file(&self.path);
            }
        }

        drop(_write_guard);
        let moved = Self::open(dest_path.to_path_buf())?;
        Self::remember_path(dest_path);
        Ok(moved)
    }

    /// Reclaim unused space inside the SQLite file.
    pub fn vacuum(&mut self) -> Result<u64, DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        conn.execute_batch("VACUUM; PRAGMA optimize;")?;
        drop(conn);
        self.refresh_mtime();
        Ok(std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0))
    }

    /// Delete snapshots older than `retention_days` in bounded chunks to keep
    /// rollback journals and lock windows small on large databases.
    pub fn prune_snapshots(&mut self, retention_days: u32) -> Result<usize, DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let cutoff = (Utc::now() - Duration::days(retention_days as i64)).to_rfc3339();
        let conn = self.connect_raw()?;
        let mut stmt = conn.prepare(
            "DELETE FROM video_snapshots
             WHERE id IN (
                 SELECT id FROM video_snapshots
                 WHERE captured_at < ?1
                 LIMIT ?2
             )",
        )?;
        let mut total_deleted = 0usize;
        loop {
            let deleted = stmt.execute(params![&cutoff, DELETE_BATCH_SIZE as i64])?;
            total_deleted += deleted;
            if deleted < DELETE_BATCH_SIZE {
                break;
            }
        }
        drop(stmt);
        drop(conn);
        self.refresh_mtime();
        Ok(total_deleted)
    }

    /// Return DB file size in bytes.
    pub fn file_size_bytes(&self) -> u64 {
        std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0)
    }

    /// Load channels, videos, title changes, AI analyses, and selected video
    /// details over a **single** SQLite connection (1 open + 1 PRAGMA batch
    /// instead of 6 separate opens per UI refresh).
    pub fn load_reload_snapshot(
        &self,
        selected_video_id: Option<&str>,
    ) -> Result<ReloadSnapshot, DbError> {
        let conn = self.connect_raw()?;

        let channels = {
            let mut stmt = conn.prepare(
                "SELECT channel_id, title, handle, median_long_views, median_short_views,
                        early_vph_median, last_synced_at, etag, notes, subscriber_count
                 FROM channels
                 ORDER BY title ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                let synced_raw: Option<String> = row.get(6)?;
                Ok(Channel {
                    channel_id: row.get(0)?,
                    title: row.get(1)?,
                    handle: row.get(2)?,
                    median_long_views: row.get(3)?,
                    median_short_views: row.get(4)?,
                    early_vph_median: row.get(5)?,
                    last_synced_at: synced_raw.and_then(|s| parse_rfc3339(&s)),
                    etag: row.get(7)?,
                    notes: row.get(8)?,
                    subscriber_count: row.get::<_, Option<i64>>(9)?.map(|v| v.max(0) as u64),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        let videos = {
            let sql = format!(
                "SELECT {VIDEO_SELECT_COLUMNS}
                 FROM videos v
                 LEFT JOIN channels c ON c.channel_id = v.channel_id
                 ORDER BY v.outlier_score DESC, v.video_id ASC"
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], map_video_row)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        let title_changes = {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.video_id, COALESCE(c.title, v.channel_id, ''), t.old_title,
                        t.new_title, t.views_at_change, t.changed_at
                 FROM title_history t
                 LEFT JOIN videos v ON v.video_id = t.video_id
                 LEFT JOIN channels c ON c.channel_id = v.channel_id
                 ORDER BY t.changed_at DESC
                 LIMIT 200",
            )?;
            let rows = stmt.query_map([], |row| {
                let dt_raw: String = row.get(6)?;
                Ok(TitleChangeRecord {
                    id: row.get(0)?,
                    video_id: row.get(1)?,
                    channel_title: row.get(2)?,
                    old_title: row.get(3)?,
                    new_title: row.get(4)?,
                    views_at_change: row.get::<_, i64>(5)?.max(0) as u64,
                    changed_at: parse_rfc3339(&dt_raw).unwrap_or_else(Utc::now),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        let all_analyses = {
            let mut stmt = conn.prepare(
                "SELECT a.id, a.video_id, COALESCE(v.title, a.video_id), a.analysis_type,
                        a.model, a.prompt_version, a.output_md, a.created_at
                 FROM ai_analyses a
                 LEFT JOIN videos v ON v.video_id = a.video_id
                 ORDER BY a.created_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                let kind_raw: String = row.get(3)?;
                let created_raw: String = row.get(7)?;
                Ok(AiAnalysis {
                    id: row.get(0)?,
                    video_id: row.get(1)?,
                    video_title: row.get(2)?,
                    analysis_type: AnalysisType::from_db_key(&kind_raw)
                        .unwrap_or(AnalysisType::OutlierBreakdown),
                    model: row.get(4)?,
                    prompt_version: row.get(5)?,
                    output_md: row.get(6)?,
                    created_at: parse_rfc3339(&created_raw).unwrap_or_else(Utc::now),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        let resolved_selected = selected_video_id
            .filter(|id| videos.iter().any(|v| v.video_id == *id))
            .map(str::to_string)
            .or_else(|| videos.first().map(|v| v.video_id.clone()));

        let (selected_snapshots, selected_analyses) = if let Some(id) = resolved_selected.as_deref()
        {
            let mut stmt = conn.prepare(
                "SELECT id, video_id, captured_at, views, likes, comments
                 FROM video_snapshots
                 WHERE video_id = ?1
                 ORDER BY captured_at ASC",
            )?;
            let snaps = stmt
                .query_map(params![id], |row| {
                    let captured_raw: String = row.get(2)?;
                    Ok(VideoSnapshot {
                        id: row.get(0)?,
                        video_id: row.get(1)?,
                        captured_at: parse_rfc3339(&captured_raw).unwrap_or_else(Utc::now),
                        views: row.get::<_, i64>(3)?.max(0) as u64,
                        likes: row.get::<_, Option<i64>>(4)?.map(|v| v.max(0) as u64),
                        comments: row.get::<_, Option<i64>>(5)?.map(|v| v.max(0) as u64),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let analyses = all_analyses
                .iter()
                .filter(|a| a.video_id == id)
                .cloned()
                .collect();
            (snaps, analyses)
        } else {
            (Vec::new(), Vec::new())
        };

        Ok(ReloadSnapshot {
            channels,
            videos,
            title_changes,
            all_analyses,
            selected_video_id: resolved_selected,
            selected_snapshots,
            selected_analyses,
        })
    }

    /// Reclassify every video in the database using the zero-quota multi-signal
    /// `is_short_robust` classifier (duration, `/shorts/` URL, hashtags/tags,
    /// cached thumbnail portrait aspect ratio, trailer/music-video guards) and
    /// recompute channel Long/Short medians & outlier scores in a single transaction.
    ///
    /// Only writes rows whose `is_short` flag or rounded outlier score changed.
    /// Returns `(reclassified_short_flag_count, total_video_count)`.
    pub fn reclassify_all_videos_shorts(
        &mut self,
        baseline_window_n: usize,
        short_threshold_sec: u32,
    ) -> Result<(usize, usize), DbError> {
        let all_videos = self.list_videos()?;
        let total = all_videos.len();
        if total == 0 {
            return Ok((0, 0));
        }

        let now = Utc::now();
        let mut by_channel: std::collections::HashMap<String, Vec<Video>> =
            std::collections::HashMap::new();
        for v in all_videos {
            by_channel.entry(v.channel_id.clone()).or_default().push(v);
        }

        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = self.connect_raw()?;
        let tx = conn.transaction()?;
        let mut flag_changes = 0usize;

        {
            let mut update_vid = tx.prepare(
                "UPDATE videos
                 SET is_short = ?1,
                     outlier_score = ?2,
                     vph = ?3,
                     engagement_rate = ?4,
                     age_adjusted_flag = ?5
                 WHERE video_id = ?6",
            )?;
            let mut update_ch = tx.prepare(
                "UPDATE channels
                 SET median_long_views = ?1,
                     median_short_views = ?2,
                     early_vph_median = ?3
                 WHERE channel_id = ?4",
            )?;

            for (ch_id, mut vids) in by_channel {
                let prev_flags: Vec<(String, bool, f64)> = vids
                    .iter()
                    .map(|v| (v.video_id.clone(), v.is_short, v.outlier_score))
                    .collect();

                let (long_med, short_med, early_vph) =
                    crate::analytics::recompute_channel_metrics(
                        &mut vids,
                        baseline_window_n,
                        short_threshold_sec,
                        now,
                    );

                let mut any_change = false;
                for (v, (_, old_short, old_score)) in vids.iter().zip(prev_flags.iter()) {
                    let short_changed = v.is_short != *old_short;
                    let score_changed = (v.outlier_score - *old_score).abs() > 0.01;
                    if short_changed {
                        flag_changes += 1;
                    }
                    if short_changed || score_changed {
                        any_change = true;
                        update_vid.execute(params![
                            i32::from(v.is_short),
                            v.outlier_score,
                            v.vph,
                            v.engagement_rate,
                            i32::from(v.age_adjusted_flag),
                            v.video_id,
                        ])?;
                    }
                }
                if any_change {
                    update_ch.execute(params![long_med, short_med, early_vph, ch_id])?;
                }
            }
        }

        tx.commit()?;
        drop(conn);
        self.refresh_mtime();
        Ok((flag_changes, total))
    }

    /// Read current `journal_mode` pragma (used for diagnostics and tests).
    pub fn journal_mode(&self) -> Result<String, DbError> {
        let conn = self.connect_raw()?;
        let mode: String = conn.query_row("PRAGMA journal_mode;", [], |row| row.get(0))?;
        Ok(mode)
    }

    // -----------------------------------------------------------------------
    // Channels
    // -----------------------------------------------------------------------

    pub fn upsert_channel(&mut self, channel: &Channel) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        conn.execute(
            "
            INSERT INTO channels (
                channel_id, title, handle, median_long_views, median_short_views,
                early_vph_median, last_synced_at, etag, notes, subscriber_count
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(channel_id) DO UPDATE SET
                title = excluded.title,
                handle = excluded.handle,
                median_long_views = excluded.median_long_views,
                median_short_views = excluded.median_short_views,
                early_vph_median = excluded.early_vph_median,
                last_synced_at = excluded.last_synced_at,
                etag = excluded.etag,
                notes = excluded.notes,
                subscriber_count = COALESCE(excluded.subscriber_count, channels.subscriber_count)
            ",
            params![
                channel.channel_id,
                channel.title,
                channel.handle,
                channel.median_long_views,
                channel.median_short_views,
                channel.early_vph_median,
                channel.last_synced_at.map(|dt| dt.to_rfc3339()),
                channel.etag,
                channel.notes,
                channel.subscriber_count.map(|v| v as i64),
            ],
        )?;
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    pub fn delete_channel(&mut self, channel_id: &str) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        conn.execute("DELETE FROM channels WHERE channel_id = ?1", params![channel_id])?;
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    pub fn delete_video(&mut self, video_id: &str) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        conn.execute("DELETE FROM videos WHERE video_id = ?1", params![video_id])?;
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    pub fn delete_videos_by_channel(&mut self, channel_id: &str) -> Result<usize, DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        let count = conn.execute("DELETE FROM videos WHERE channel_id = ?1", params![channel_id])?;
        drop(conn);
        self.refresh_mtime();
        Ok(count)
    }

    pub fn delete_videos_by_language(&mut self, language: &str) -> Result<usize, DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        let count = conn.execute("DELETE FROM videos WHERE language = ?1", params![language])?;
        drop(conn);
        self.refresh_mtime();
        Ok(count)
    }

    pub fn update_video_entry(
        &mut self,
        video_id: &str,
        title: &str,
        language: &str,
    ) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        conn.execute(
            "UPDATE videos SET title = ?1, language = ?2 WHERE video_id = ?3",
            params![title, language, video_id],
        )?;
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    /// Persist a verified Shorts classification (e.g. from the zero-quota
    /// `HEAD /shorts/{id}` redirect check). Upgrades the stored URL to
    /// `/shorts/{id}` when `is_short` is true so future reclassifications stay exact.
    /// Batch-persist verified Shorts classifications in a single SQLite
    /// transaction (1 fsync instead of N fsyncs — prevents UI lock stalls).
    pub fn mark_videos_is_short_batch(&mut self, video_ids: &[String]) -> Result<usize, DbError> {
        if video_ids.is_empty() {
            return Ok(0);
        }
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = self.connect_raw()?;
        let tx = conn.transaction()?;
        let mut updated = 0usize;
        {
            let mut stmt = tx.prepare("UPDATE videos SET is_short = 1, url = ?1 WHERE video_id = ?2")?;
            for id in video_ids {
                let shorts_url = format!("https://www.youtube.com/shorts/{id}");
                updated += stmt.execute(params![shorts_url, id])?;
            }
        }
        tx.commit()?;
        drop(conn);
        self.refresh_mtime();
        Ok(updated)
    }

    pub fn mark_video_is_short(&mut self, video_id: &str, is_short: bool) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        if is_short {
            let shorts_url = format!("https://www.youtube.com/shorts/{video_id}");
            conn.execute(
                "UPDATE videos SET is_short = 1, url = ?1 WHERE video_id = ?2",
                params![shorts_url, video_id],
            )?;
        } else {
            conn.execute(
                "UPDATE videos SET is_short = 0 WHERE video_id = ?1",
                params![video_id],
            )?;
        }
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    pub fn list_channels(&self) -> Result<Vec<Channel>, DbError> {
        let conn = self.connect_raw()?;
        let mut stmt = conn.prepare(
            "
            SELECT channel_id, title, handle, median_long_views, median_short_views,
                   early_vph_median, last_synced_at, etag, notes, subscriber_count
            FROM channels
            ORDER BY title ASC
            ",
        )?;
        let rows = stmt.query_map([], |row| {
            let synced_raw: Option<String> = row.get(6)?;
            Ok(Channel {
                channel_id: row.get(0)?,
                title: row.get(1)?,
                handle: row.get(2)?,
                median_long_views: row.get(3)?,
                median_short_views: row.get(4)?,
                early_vph_median: row.get(5)?,
                last_synced_at: synced_raw.and_then(|s| parse_rfc3339(&s)),
                etag: row.get(7)?,
                notes: row.get(8)?,
                subscriber_count: row.get::<_, Option<i64>>(9)?.map(|v| v.max(0) as u64),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    // -----------------------------------------------------------------------
    // Videos & Snapshots
    // -----------------------------------------------------------------------

    /// Atomically upsert a channel and its videos + snapshots in a **single** SQLite
    /// transaction (1 fsync instead of 2*N fsyncs — prevents UI freezes during scraping).
    /// Returns `(inserted_new, updated_existing)` video counts.
    pub fn upsert_channel_batch(
        &mut self,
        channel: Option<&Channel>,
        videos: &[Video],
        captured_at: DateTime<Utc>,
    ) -> Result<(usize, usize), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = self.connect_raw()?;
        let tx = conn.transaction()?;

        if let Some(ch) = channel {
            tx.execute(
                "
                INSERT INTO channels (
                    channel_id, title, handle, median_long_views, median_short_views,
                    early_vph_median, last_synced_at, etag, notes, subscriber_count
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT(channel_id) DO UPDATE SET
                    title = excluded.title,
                    handle = excluded.handle,
                    median_long_views = excluded.median_long_views,
                    median_short_views = excluded.median_short_views,
                    early_vph_median = excluded.early_vph_median,
                    last_synced_at = excluded.last_synced_at,
                    etag = excluded.etag,
                    notes = excluded.notes,
                    subscriber_count = COALESCE(excluded.subscriber_count, channels.subscriber_count)
                ",
                params![
                    ch.channel_id,
                    ch.title,
                    ch.handle,
                    ch.median_long_views,
                    ch.median_short_views,
                    ch.early_vph_median,
                    ch.last_synced_at.map(|dt| dt.to_rfc3339()),
                    ch.etag,
                    ch.notes,
                    ch.subscriber_count.map(|v| v as i64),
                ],
            )?;
        }

        let captured_str = captured_at.to_rfc3339();
        let mut inserted_new = 0usize;
        let mut updated_existing = 0usize;
        {
            let mut insert_discovered_ch = tx.prepare(
                "INSERT OR IGNORE INTO channels (channel_id, title, notes)
                 VALUES (?1, ?2, 'Discovered via Scrape')",
            )?;
            let mut select_existing_title =
                tx.prepare("SELECT title FROM videos WHERE video_id = ?1")?;
            let mut insert_title_history = tx.prepare(
                "INSERT INTO title_history (video_id, old_title, new_title, views_at_change, changed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            let mut upsert_vid = tx.prepare(
                "
                INSERT INTO videos (
                    video_id, channel_id, title, published_at, duration_sec, is_short,
                    views, likes, comments, outlier_score, vph, engagement_rate,
                    age_adjusted_flag, thumbnail_url, url, tags_json, language
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
                ON CONFLICT(video_id) DO UPDATE SET
                    channel_id = excluded.channel_id,
                    title = excluded.title,
                    published_at = excluded.published_at,
                    duration_sec = excluded.duration_sec,
                    is_short = excluded.is_short,
                    views = excluded.views,
                    likes = excluded.likes,
                    comments = excluded.comments,
                    outlier_score = excluded.outlier_score,
                    vph = excluded.vph,
                    engagement_rate = excluded.engagement_rate,
                    age_adjusted_flag = excluded.age_adjusted_flag,
                    thumbnail_url = excluded.thumbnail_url,
                    url = excluded.url,
                    tags_json = excluded.tags_json,
                    language = excluded.language
                ",
            )?;
            let mut insert_snap = tx.prepare(
                "INSERT INTO video_snapshots (video_id, captured_at, views, likes, comments)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;

            for video in videos {
                if channel.is_none() {
                    insert_discovered_ch.execute(params![video.channel_id, video.channel_title])?;
                }
                let existing_title: Option<String> = select_existing_title
                    .query_row(params![video.video_id], |row| row.get(0))
                    .optional()?;
                if existing_title.is_some() {
                    updated_existing += 1;
                } else {
                    inserted_new += 1;
                }
                if let Some(old_title) = existing_title
                    && old_title != video.title
                    && !old_title.trim().is_empty()
                {
                    insert_title_history.execute(params![
                        video.video_id,
                        old_title,
                        video.title,
                        video.views as i64,
                        &captured_str,
                    ])?;
                }

                let tags_json = serde_json::to_string(&video.tags)?;
                upsert_vid.execute(params![
                    video.video_id,
                    video.channel_id,
                    video.title,
                    video.published_at.to_rfc3339(),
                    video.duration_sec,
                    video.is_short as i32,
                    video.views as i64,
                    video.likes.map(|v| v as i64),
                    video.comments.map(|v| v as i64),
                    video.outlier_score,
                    video.vph,
                    video.engagement_rate,
                    video.age_adjusted_flag as i32,
                    video.thumbnail_url,
                    video.url,
                    tags_json,
                    video.language,
                ])?;
                insert_snap.execute(params![
                    video.video_id,
                    &captured_str,
                    video.views as i64,
                    video.likes.map(|v| v as i64),
                    video.comments.map(|v| v as i64),
                ])?;
            }
        }

        tx.commit()?;
        drop(conn);
        self.refresh_mtime();
        Ok((inserted_new, updated_existing))
    }

    pub fn upsert_video(&mut self, video: &Video) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        let tags_json = serde_json::to_string(&video.tags)?;
        conn.execute(
            "
            INSERT INTO videos (
                video_id, channel_id, title, published_at, duration_sec, is_short,
                views, likes, comments, outlier_score, vph, engagement_rate,
                age_adjusted_flag, thumbnail_url, url, tags_json, language
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            ON CONFLICT(video_id) DO UPDATE SET
                channel_id = excluded.channel_id,
                title = excluded.title,
                published_at = excluded.published_at,
                duration_sec = excluded.duration_sec,
                is_short = excluded.is_short,
                views = excluded.views,
                likes = excluded.likes,
                comments = excluded.comments,
                outlier_score = excluded.outlier_score,
                vph = excluded.vph,
                engagement_rate = excluded.engagement_rate,
                age_adjusted_flag = excluded.age_adjusted_flag,
                thumbnail_url = excluded.thumbnail_url,
                url = excluded.url,
                tags_json = excluded.tags_json,
                language = excluded.language
            ",
            params![
                video.video_id,
                video.channel_id,
                video.title,
                video.published_at.to_rfc3339(),
                video.duration_sec,
                video.is_short as i32,
                video.views as i64,
                video.likes.map(|v| v as i64),
                video.comments.map(|v| v as i64),
                video.outlier_score,
                video.vph,
                video.engagement_rate,
                video.age_adjusted_flag as i32,
                video.thumbnail_url,
                video.url,
                tags_json,
                video.language,
            ],
        )?;
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    pub fn count_videos(&self) -> Result<usize, DbError> {
        let conn = self.connect_raw()?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM videos", [], |row| row.get(0))?;
        Ok(count.max(0) as usize)
    }

    /// Load a single ordered page of videos (`ORDER BY outlier_score DESC, video_id ASC LIMIT ?1 OFFSET ?2`).
    /// For deep pagination at scale, prefer [`Self::list_videos_after_cursor`].
    pub fn list_videos_page(&self, limit: usize, offset: usize) -> Result<Vec<Video>, DbError> {
        let conn = self.connect_raw()?;
        let sql = format!(
            "SELECT {VIDEO_SELECT_COLUMNS}
             FROM videos v
             LEFT JOIN channels c ON c.channel_id = v.channel_id
             ORDER BY v.outlier_score DESC, v.video_id ASC
             LIMIT ?1 OFFSET ?2"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params![limit as i64, offset as i64], map_video_row)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    /// Keyset (cursor) pagination over videos ordered by `(outlier_score DESC, video_id ASC)`.
    /// Runs in O(log N + limit) time regardless of page depth using `idx_videos_outlier_id`,
    /// with deterministic tie-breaking so rows never duplicate or skip between pages.
    pub fn list_videos_after_cursor(
        &self,
        last_score: Option<f64>,
        last_video_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Video>, DbError> {
        let conn = self.connect_raw()?;
        match (last_score, last_video_id) {
            (Some(score), Some(video_id)) => {
                let sql = format!(
                    "SELECT {VIDEO_SELECT_COLUMNS}
                     FROM videos v
                     LEFT JOIN channels c ON c.channel_id = v.channel_id
                     WHERE (v.outlier_score < ?1)
                        OR (v.outlier_score = ?1 AND v.video_id > ?2)
                     ORDER BY v.outlier_score DESC, v.video_id ASC
                     LIMIT ?3"
                );
                let mut stmt = conn.prepare(&sql)?;
                let rows = stmt.query_map(params![score, video_id, limit as i64], map_video_row)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
            }
            _ => {
                let sql = format!(
                    "SELECT {VIDEO_SELECT_COLUMNS}
                     FROM videos v
                     LEFT JOIN channels c ON c.channel_id = v.channel_id
                     ORDER BY v.outlier_score DESC, v.video_id ASC
                     LIMIT ?1"
                );
                let mut stmt = conn.prepare(&sql)?;
                let rows = stmt.query_map(params![limit as i64], map_video_row)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
            }
        }
    }

    pub fn list_videos(&self) -> Result<Vec<Video>, DbError> {
        let conn = self.connect_raw()?;
        let sql = format!(
            "SELECT {VIDEO_SELECT_COLUMNS}
             FROM videos v
             LEFT JOIN channels c ON c.channel_id = v.channel_id
             ORDER BY v.outlier_score DESC, v.video_id ASC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], map_video_row)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn insert_snapshot(
        &mut self,
        video_id: &str,
        captured_at: DateTime<Utc>,
        views: u64,
        likes: Option<u64>,
        comments: Option<u64>,
    ) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        conn.execute(
            "
            INSERT INTO video_snapshots (video_id, captured_at, views, likes, comments)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ",
            params![
                video_id,
                captured_at.to_rfc3339(),
                views as i64,
                likes.map(|v| v as i64),
                comments.map(|v| v as i64),
            ],
        )?;
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    pub fn list_title_changes(&self) -> Result<Vec<TitleChangeRecord>, DbError> {
        let conn = self.connect_raw()?;
        let mut stmt = conn.prepare(
            "
            SELECT t.id, t.video_id, COALESCE(c.title, v.channel_id, ''), t.old_title,
                   t.new_title, t.views_at_change, t.changed_at
            FROM title_history t
            LEFT JOIN videos v ON v.video_id = t.video_id
            LEFT JOIN channels c ON c.channel_id = v.channel_id
            ORDER BY t.changed_at DESC
            LIMIT 200
            ",
        )?;
        let rows = stmt.query_map([], |row| {
            let dt_raw: String = row.get(6)?;
            Ok(TitleChangeRecord {
                id: row.get(0)?,
                video_id: row.get(1)?,
                channel_title: row.get(2)?,
                old_title: row.get(3)?,
                new_title: row.get(4)?,
                views_at_change: row.get::<_, i64>(5)?.max(0) as u64,
                changed_at: parse_rfc3339(&dt_raw).unwrap_or_else(Utc::now),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    pub fn list_snapshots(&self, video_id: &str) -> Result<Vec<VideoSnapshot>, DbError> {
        let conn = self.connect_raw()?;
        let mut stmt = conn.prepare(
            "
            SELECT id, video_id, captured_at, views, likes, comments
            FROM video_snapshots
            WHERE video_id = ?1
            ORDER BY captured_at ASC
            ",
        )?;
        let rows = stmt.query_map(params![video_id], |row| {
            let captured_raw: String = row.get(2)?;
            Ok(VideoSnapshot {
                id: row.get(0)?,
                video_id: row.get(1)?,
                captured_at: parse_rfc3339(&captured_raw).unwrap_or_else(Utc::now),
                views: row.get::<_, i64>(3)?.max(0) as u64,
                likes: row.get::<_, Option<i64>>(4)?.map(|v| v.max(0) as u64),
                comments: row.get::<_, Option<i64>>(5)?.map(|v| v.max(0) as u64),
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    // -----------------------------------------------------------------------
    // AI Analysis Cache
    // -----------------------------------------------------------------------

    pub fn get_cached_analysis(
        &self,
        video_id: &str,
        analysis_type: AnalysisType,
        prompt_version: &str,
        model: &str,
    ) -> Result<Option<AiAnalysis>, DbError> {
        let conn = self.connect_raw()?;
        let result = conn
            .query_row(
                "
                SELECT a.id, a.video_id, COALESCE(v.title, a.video_id), a.analysis_type,
                       a.model, a.prompt_version, a.output_md, a.created_at
                FROM ai_analyses a
                LEFT JOIN videos v ON v.video_id = a.video_id
                WHERE a.video_id = ?1 AND a.analysis_type = ?2
                  AND a.prompt_version = ?3 AND a.model = ?4
                LIMIT 1
                ",
                params![video_id, analysis_type.as_db_key(), prompt_version, model],
                |row| {
                    let kind_raw: String = row.get(3)?;
                    let created_raw: String = row.get(7)?;
                    Ok(AiAnalysis {
                        id: row.get(0)?,
                        video_id: row.get(1)?,
                        video_title: row.get(2)?,
                        analysis_type: AnalysisType::from_db_key(&kind_raw)
                            .unwrap_or(AnalysisType::OutlierBreakdown),
                        model: row.get(4)?,
                        prompt_version: row.get(5)?,
                        output_md: row.get(6)?,
                        created_at: parse_rfc3339(&created_raw).unwrap_or_else(Utc::now),
                    })
                },
            )
            .optional()?;
        Ok(result)
    }

    pub fn save_analysis(
        &mut self,
        video_id: &str,
        analysis_type: AnalysisType,
        model: &str,
        prompt_version: &str,
        output_md: &str,
    ) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        conn.execute(
            "
            INSERT INTO ai_analyses (
                video_id, analysis_type, model, prompt_version, output_md, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(video_id, analysis_type, prompt_version, model) DO UPDATE SET
                output_md = excluded.output_md,
                created_at = excluded.created_at
            ",
            params![
                video_id,
                analysis_type.as_db_key(),
                model,
                prompt_version,
                output_md,
                Utc::now().to_rfc3339(),
            ],
        )?;
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    pub fn list_analyses(&self, video_id: Option<&str>) -> Result<Vec<AiAnalysis>, DbError> {
        let conn = self.connect_raw()?;
        let sql = if video_id.is_some() {
            "
            SELECT a.id, a.video_id, COALESCE(v.title, a.video_id), a.analysis_type,
                   a.model, a.prompt_version, a.output_md, a.created_at
            FROM ai_analyses a
            LEFT JOIN videos v ON v.video_id = a.video_id
            WHERE a.video_id = ?1
            ORDER BY a.created_at DESC
            "
        } else {
            "
            SELECT a.id, a.video_id, COALESCE(v.title, a.video_id), a.analysis_type,
                   a.model, a.prompt_version, a.output_md, a.created_at
            FROM ai_analyses a
            LEFT JOIN videos v ON v.video_id = a.video_id
            ORDER BY a.created_at DESC
            "
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |row: &rusqlite::Row<'_>| {
            let kind_raw: String = row.get(3)?;
            let created_raw: String = row.get(7)?;
            Ok(AiAnalysis {
                id: row.get(0)?,
                video_id: row.get(1)?,
                video_title: row.get(2)?,
                analysis_type: AnalysisType::from_db_key(&kind_raw)
                    .unwrap_or(AnalysisType::OutlierBreakdown),
                model: row.get(4)?,
                prompt_version: row.get(5)?,
                output_md: row.get(6)?,
                created_at: parse_rfc3339(&created_raw).unwrap_or_else(Utc::now),
            })
        };
        let rows = if let Some(vid) = video_id {
            stmt.query_map(params![vid], map_row)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    // -----------------------------------------------------------------------
    // Watchlists
    // -----------------------------------------------------------------------

    pub fn list_watchlists(&self) -> Result<Vec<Watchlist>, DbError> {
        let conn = self.connect_raw()?;
        let mut stmt = conn.prepare(
            "SELECT w.id, w.name, wc.channel_id
             FROM watchlists w
             LEFT JOIN watchlist_channels wc ON wc.watchlist_id = w.id
             ORDER BY w.name ASC, wc.channel_id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?;

        let mut results: Vec<Watchlist> = Vec::new();
        for row in rows {
            let (id, name, channel_id) = row?;
            match results.last_mut() {
                Some(last) if last.id == id => {
                    if let Some(ch_id) = channel_id {
                        last.channel_ids.push(ch_id);
                    }
                }
                _ => {
                    let mut channel_ids = Vec::new();
                    if let Some(ch_id) = channel_id {
                        channel_ids.push(ch_id);
                    }
                    results.push(Watchlist {
                        id,
                        name,
                        channel_ids,
                    });
                }
            }
        }
        Ok(results)
    }

    // -----------------------------------------------------------------------
    // User Video Notes (for personal insights on any video)
    // -----------------------------------------------------------------------

    /// Load all saved user notes as a `video_id -> note` map.
    pub fn load_all_video_notes(&self) -> Result<std::collections::HashMap<String, String>, DbError> {
        let conn = self.connect_raw()?;
        let mut stmt = conn.prepare("SELECT video_id, note FROM video_notes")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut map = std::collections::HashMap::new();
        for row in rows {
            let (vid, note) = row?;
            if !note.trim().is_empty() {
                map.insert(vid, note);
            }
        }
        Ok(map)
    }

    /// Save (or clear if empty/whitespace) a user note on a video.
    pub fn save_video_note(&mut self, video_id: &str, note: &str) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        let trimmed = note.trim();
        if trimmed.is_empty() {
            conn.execute("DELETE FROM video_notes WHERE video_id = ?1", params![video_id])?;
        } else {
            conn.execute(
                "INSERT INTO video_notes (video_id, note, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(video_id) DO UPDATE SET
                     note = excluded.note,
                     updated_at = excluded.updated_at",
                params![video_id, trimmed, Utc::now().to_rfc3339()],
            )?;
        }
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Game History (capped at 50 entries per game kind)
    // -----------------------------------------------------------------------

    /// Save a completed game session and prune older entries beyond
    /// `MAX_GAME_HISTORY_PER_KIND` (50) for that `GameKind`.
    pub fn save_game_history(&mut self, entry: &GameHistoryEntry) -> Result<i64, DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = self.connect_raw()?;
        let tx = conn.transaction()?;

        let config_json = serde_json::to_string(&entry.config)?;
        let rounds_json = serde_json::to_string(&entry.rounds)?;
        let kind_key = entry.kind.as_db_key();

        tx.execute(
            "INSERT INTO game_history (
                kind, config_json, score, correct_count, total_rounds, best_streak,
                played_at, replay_of_id, previous_score, rounds_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                kind_key,
                config_json,
                entry.score as i64,
                entry.correct_count as i64,
                entry.total_rounds as i64,
                entry.best_streak as i64,
                entry.played_at.to_rfc3339(),
                entry.replay_of_id,
                entry.previous_score.map(|v| v as i64),
                rounds_json,
            ],
        )?;
        let new_id = tx.last_insert_rowid();

        tx.execute(
            "DELETE FROM game_history
             WHERE kind = ?1
               AND id NOT IN (
                   SELECT id FROM game_history
                   WHERE kind = ?1
                   ORDER BY played_at DESC, id DESC
                   LIMIT ?2
               )",
            params![kind_key, MAX_GAME_HISTORY_PER_KIND as i64],
        )?;

        tx.commit()?;
        drop(conn);
        self.refresh_mtime();
        Ok(new_id)
    }

    /// List up to 50 saved game sessions for `kind`, newest first.
    pub fn list_game_history(&self, kind: GameKind) -> Result<Vec<GameHistoryEntry>, DbError> {
        let conn = self.connect_raw()?;
        let mut stmt = conn.prepare(
            "SELECT id, kind, config_json, score, correct_count, total_rounds, best_streak,
                    played_at, replay_of_id, previous_score, rounds_json
             FROM game_history
             WHERE kind = ?1
             ORDER BY played_at DESC, id DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(
            params![kind.as_db_key(), MAX_GAME_HISTORY_PER_KIND as i64],
            |row| {
                let kind_raw: String = row.get(1)?;
                let config_raw: String = row.get(2)?;
                let played_raw: String = row.get(7)?;
                let rounds_raw: String = row.get(10)?;
                let config: GameConfig = serde_json::from_str(&config_raw).unwrap_or_default();
                let rounds: Vec<GameRoundRecord> =
                    serde_json::from_str(&rounds_raw).unwrap_or_default();
                Ok(GameHistoryEntry {
                    id: row.get(0)?,
                    kind: GameKind::from_db_key(&kind_raw).unwrap_or(kind),
                    config,
                    score: row.get::<_, i64>(3)?.max(0) as usize,
                    correct_count: row.get::<_, i64>(4)?.max(0) as usize,
                    total_rounds: row.get::<_, i64>(5)?.max(0) as usize,
                    best_streak: row.get::<_, i64>(6)?.max(0) as usize,
                    played_at: parse_rfc3339(&played_raw).unwrap_or_else(Utc::now),
                    replay_of_id: row.get(8)?,
                    previous_score: row.get::<_, Option<i64>>(9)?.map(|v| v.max(0) as usize),
                    rounds,
                })
            },
        )?;
        rows.collect::<Result<Vec<_>, _>>().map_err(DbError::from)
    }

    // -----------------------------------------------------------------------
    // Settings
    // -----------------------------------------------------------------------

    pub fn load_settings(&self) -> Result<AppSettings, DbError> {
        let conn = self.connect_raw()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => match serde_json::from_str(&json) {
                Ok(settings) => Ok(settings),
                Err(err) => {
                    tracing::warn!(%err, "failed to deserialize app_settings; falling back to defaults");
                    Ok(AppSettings::default())
                }
            },
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&mut self, settings: &AppSettings) -> Result<(), DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.connect_raw()?;
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "
            INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value
            ",
            params![json],
        )?;
        drop(conn);
        self.refresh_mtime();
        Ok(())
    }

    /// Populate representative sample data when the DB is empty so users can
    /// explore the full AMOLED UI, growth curves, and AI cache immediately.
    /// Executes in a single SQLite transaction (1 fsync) and checks emptiness
    /// via `SELECT EXISTS(SELECT 1 FROM videos)` (O(1)).
    pub fn seed_demo_data_if_empty(&mut self) -> Result<bool, DbError> {
        let _write_guard = db_write_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = self.connect_raw()?;
        let has_videos: i64 =
            conn.query_row("SELECT EXISTS(SELECT 1 FROM videos)", [], |row| row.get(0))?;
        if has_videos != 0 {
            return Ok(false);
        }

        let tx = conn.transaction()?;
        let now = Utc::now();
        let channels = vec![
            Channel {
                channel_id: "UCX6OQ3DkcsbYNE6H8uQQuVA".into(),
                title: "MrBeast".into(),
                handle: "@MrBeast".into(),
                median_long_views: 92_000_000.0,
                median_short_views: 110_000_000.0,
                early_vph_median: 1_850_000.0,
                last_synced_at: Some(now - Duration::minutes(18)),
                etag: None,
                notes: "High-budget challenges & entertainment".into(),
                subscriber_count: Some(340_000_000),
            },
            Channel {
                channel_id: "UCHnyfMqiRRG1u-2MsSQLbXA".into(),
                title: "Veritasium".into(),
                handle: "@veritasium".into(),
                median_long_views: 5_400_000.0,
                median_short_views: 3_100_000.0,
                early_vph_median: 98_000.0,
                last_synced_at: Some(now - Duration::minutes(32)),
                etag: None,
                notes: "Science, engineering & curiosity explainers".into(),
                subscriber_count: Some(17_200_000),
            },
            Channel {
                channel_id: "UCsXVk37bltHxD1rDPwtNM8Q".into(),
                title: "Kurzgesagt".into(),
                handle: "@kurzgesagt".into(),
                median_long_views: 6_800_000.0,
                median_short_views: 4_200_000.0,
                early_vph_median: 120_000.0,
                last_synced_at: Some(now - Duration::minutes(47)),
                etag: None,
                notes: "Animated science & big-idea documentaries".into(),
                subscriber_count: Some(23_400_000),
            },
            Channel {
                channel_id: "UCBJycsmduvYEL83R_U4JriQ".into(),
                title: "Marques Brownlee".into(),
                handle: "@mkbhd".into(),
                median_long_views: 3_200_000.0,
                median_short_views: 2_800_000.0,
                early_vph_median: 74_000.0,
                last_synced_at: Some(now - Duration::hours(1)),
                etag: None,
                notes: "Consumer technology & product reviews".into(),
                subscriber_count: Some(19_800_000),
            },
        ];

        {
            let mut ch_stmt = tx.prepare(
                "INSERT INTO channels (
                    channel_id, title, handle, median_long_views, median_short_views,
                    early_vph_median, last_synced_at, etag, notes, subscriber_count
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT(channel_id) DO UPDATE SET
                    title = excluded.title,
                    handle = excluded.handle,
                    median_long_views = excluded.median_long_views,
                    median_short_views = excluded.median_short_views,
                    early_vph_median = excluded.early_vph_median,
                    last_synced_at = excluded.last_synced_at,
                    etag = excluded.etag,
                    notes = excluded.notes,
                    subscriber_count = COALESCE(excluded.subscriber_count, channels.subscriber_count)",
            )?;
            for ch in &channels {
                ch_stmt.execute(params![
                    ch.channel_id,
                    ch.title,
                    ch.handle,
                    ch.median_long_views,
                    ch.median_short_views,
                    ch.early_vph_median,
                    ch.last_synced_at.map(|dt| dt.to_rfc3339()),
                    ch.etag,
                    ch.notes,
                    ch.subscriber_count.map(|v| v as i64),
                ])?;
            }
        }

        let videos = vec![
            (
                "demo_01",
                "UCX6OQ3DkcsbYNE6H8uQQuVA",
                "MrBeast",
                "Survive 100 Days Trapped, Win $500,000",
                14,
                1_640,
                false,
                312_000_000u64,
                14_200_000u64,
                410_000u64,
                3.4,
                2_228_571.0,
                true,
                vec!["challenge", "entertainment"],
            ),
            (
                "demo_02",
                "UCHnyfMqiRRG1u-2MsSQLbXA",
                "Veritasium",
                "The simplest math problem no one can solve",
                26,
                1_328,
                false,
                29_700_000,
                1_250_000,
                68_400,
                5.5,
                1_142_307.0,
                true,
                vec!["science", "mystery", "explained"],
            ),
            (
                "demo_03",
                "UCsXVk37bltHxD1rDPwtNM8Q",
                "Kurzgesagt",
                "What if we built a city on the bottom of the ocean?",
                42,
                745,
                false,
                24_480_000,
                1_110_000,
                52_910,
                3.6,
                582_857.0,
                true,
                vec!["documentary", "future", "science"],
            ),
            (
                "demo_04",
                "UCBJycsmduvYEL83R_U4JriQ",
                "Marques Brownlee",
                "Why every smartphone looks identical now",
                110,
                890,
                false,
                12_160_000,
                482_000,
                27_120,
                3.8,
                110_545.0,
                false,
                vec!["tech", "design"],
            ),
            (
                "demo_05",
                "UCX6OQ3DkcsbYNE6H8uQQuVA",
                "MrBeast",
                "World's fastest reaction test in 45 seconds",
                19,
                45,
                true,
                286_000_000,
                12_800_000,
                198_400,
                2.6,
                1_505_263.0,
                true,
                vec!["shorts", "challenge"],
            ),
            (
                "demo_06",
                "UCHnyfMqiRRG1u-2MsSQLbXA",
                "Veritasium",
                "Why silent airplane cabins actually feel louder",
                188,
                1_120,
                false,
                12_420_000,
                540_000,
                23_400,
                2.3,
                66_063.0,
                false,
                vec!["science", "physics"],
            ),
            (
                "demo_07",
                "UCsXVk37bltHxD1rDPwtNM8Q",
                "Kurzgesagt",
                "How your immune system remembers forever",
                310,
                680,
                false,
                14_280_000,
                680_000,
                19_280,
                2.1,
                46_064.0,
                false,
                vec!["biology", "explained"],
            ),
            (
                "demo_08",
                "UCBJycsmduvYEL83R_U4JriQ",
                "Marques Brownlee",
                "Testing the weirdest camera lens ever made",
                520,
                940,
                false,
                5_440_000,
                214_000,
                8_610,
                1.7,
                10_461.0,
                false,
                vec!["camera", "tech"],
            ),
        ];

        {
            let mut vid_stmt = tx.prepare(
                "INSERT INTO videos (
                    video_id, channel_id, title, published_at, duration_sec, is_short,
                    views, likes, comments, outlier_score, vph, engagement_rate,
                    age_adjusted_flag, thumbnail_url, url, tags_json, language
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
                ON CONFLICT(video_id) DO UPDATE SET
                    channel_id = excluded.channel_id,
                    title = excluded.title,
                    published_at = excluded.published_at,
                    duration_sec = excluded.duration_sec,
                    is_short = excluded.is_short,
                    views = excluded.views,
                    likes = excluded.likes,
                    comments = excluded.comments,
                    outlier_score = excluded.outlier_score,
                    vph = excluded.vph,
                    engagement_rate = excluded.engagement_rate,
                    age_adjusted_flag = excluded.age_adjusted_flag,
                    thumbnail_url = excluded.thumbnail_url,
                    url = excluded.url,
                    tags_json = excluded.tags_json,
                    language = excluded.language",
            )?;
            let mut snap_stmt = tx.prepare(
                "INSERT INTO video_snapshots (video_id, captured_at, views, likes, comments)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;

            for (id, ch_id, _ch_title, title, hours_ago, dur, is_short, views, likes, comments, score, vph, flag, tags) in videos {
                let eng = (likes + comments) as f64 / views as f64;
                let tags_json = serde_json::to_string(&tags)?;
                vid_stmt.execute(params![
                    id,
                    ch_id,
                    title,
                    (now - Duration::hours(hours_ago)).to_rfc3339(),
                    dur,
                    is_short as i32,
                    views as i64,
                    likes as i64,
                    comments as i64,
                    score,
                    vph,
                    eng,
                    flag as i32,
                    format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
                    format!("https://www.youtube.com/watch?v={id}"),
                    tags_json,
                    "en",
                ])?;

                // Seed 6 progressive snapshots so the growth curve renders cleanly.
                let fractions = [0.08, 0.21, 0.39, 0.61, 0.83, 1.0];
                for (idx, frac) in fractions.iter().enumerate() {
                    let offset_hours = ((hours_ago as f64) * (1.0 - idx as f64 / 5.0)).round() as i64;
                    snap_stmt.execute(params![
                        id,
                        (now - Duration::hours(offset_hours)).to_rfc3339(),
                        (views as f64 * frac).round() as i64,
                        (likes as f64 * frac).round() as i64,
                        (comments as f64 * frac).round() as i64,
                    ])?;
                }
            }
        }

        // Seed one cached AI analysis so the right drawer immediately shows how cached insights look.
        tx.execute(
            "INSERT INTO ai_analyses (
                video_id, analysis_type, model, prompt_version, output_md, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(video_id, analysis_type, prompt_version, model) DO UPDATE SET
                output_md = excluded.output_md,
                created_at = excluded.created_at",
            params![
                "demo_01",
                AnalysisType::OutlierBreakdown.as_db_key(),
                "llama3.2",
                "v1",
                "### Title Hook & Curiosity Gap\n\
                 \"Silently stall\" triggers loss aversion among systems engineers—bugs that don't crash or panic are the hardest to diagnose.\n\n\
                 ### Topic Angle\n\
                 Challenges conventional wisdom: most developers assume lock-free automatically beats mutexes. Calling out modern CPU cache-line bouncing flips the mental model.\n\n\
                 ### Timing & Format\n\
                 30-minute deep dive fits the channel's core audience; high retention drives recommendations outside Rust into general C++/systems feeds.\n\n\
                 ### Transferable Formula\n\
                 `Why [trusted optimization] silently [failure mode] on [modern hardware/runtime]`.",
                now.to_rfc3339(),
            ],
        )?;

        tx.commit()?;
        drop(conn);
        self.refresh_mtime();
        Ok(true)
    }
}

fn map_video_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Video> {
    let published_raw: String = row.get(4)?;
    let tags_raw: String = row.get(16)?;
    let tags: Vec<String> = serde_json::from_str(&tags_raw).unwrap_or_default();
    Ok(Video {
        video_id: row.get(0)?,
        channel_id: row.get(1)?,
        channel_title: row.get(2)?,
        title: row.get(3)?,
        published_at: parse_rfc3339(&published_raw).unwrap_or_else(Utc::now),
        duration_sec: row.get(5)?,
        is_short: row.get::<_, i32>(6)? != 0,
        views: row.get::<_, i64>(7)?.max(0) as u64,
        likes: row.get::<_, Option<i64>>(8)?.map(|v| v.max(0) as u64),
        comments: row.get::<_, Option<i64>>(9)?.map(|v| v.max(0) as u64),
        outlier_score: row.get(10)?,
        vph: row.get(11)?,
        engagement_rate: row.get(12)?,
        age_adjusted_flag: row.get::<_, i32>(13)? != 0,
        thumbnail_url: row.get(14)?,
        url: row.get(15)?,
        tags,
        language: row.get(17)?,
    })
}

fn parse_rfc3339(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn run_migrations(conn: &Connection) -> Result<(), DbError> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );
        ",
    )?;

    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if current < SCHEMA_VERSION {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS channels (
                channel_id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                handle TEXT NOT NULL DEFAULT '',
                median_long_views REAL NOT NULL DEFAULT 0,
                median_short_views REAL NOT NULL DEFAULT 0,
                early_vph_median REAL NOT NULL DEFAULT 0,
                last_synced_at TEXT,
                etag TEXT,
                notes TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS videos (
                video_id TEXT PRIMARY KEY,
                channel_id TEXT NOT NULL,
                title TEXT NOT NULL,
                published_at TEXT NOT NULL,
                duration_sec INTEGER NOT NULL DEFAULT 0,
                is_short INTEGER NOT NULL DEFAULT 0,
                views INTEGER NOT NULL DEFAULT 0,
                likes INTEGER,
                comments INTEGER,
                outlier_score REAL NOT NULL DEFAULT 0,
                vph REAL NOT NULL DEFAULT 0,
                engagement_rate REAL,
                age_adjusted_flag INTEGER NOT NULL DEFAULT 0,
                thumbnail_url TEXT NOT NULL DEFAULT '',
                url TEXT NOT NULL,
                tags_json TEXT NOT NULL DEFAULT '[]',
                FOREIGN KEY(channel_id) REFERENCES channels(channel_id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_videos_channel_id ON videos(channel_id);
            CREATE INDEX IF NOT EXISTS idx_videos_outlier_score ON videos(outlier_score DESC);
            CREATE INDEX IF NOT EXISTS idx_videos_published_at ON videos(published_at DESC);

            CREATE TABLE IF NOT EXISTS video_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL,
                captured_at TEXT NOT NULL,
                views INTEGER NOT NULL,
                likes INTEGER,
                comments INTEGER,
                FOREIGN KEY(video_id) REFERENCES videos(video_id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_snapshots_video_time
                ON video_snapshots(video_id, captured_at ASC);

            CREATE TABLE IF NOT EXISTS ai_analyses (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL,
                analysis_type TEXT NOT NULL,
                model TEXT NOT NULL,
                prompt_version TEXT NOT NULL,
                output_md TEXT NOT NULL,
                created_at TEXT NOT NULL,
                UNIQUE(video_id, analysis_type, prompt_version, model),
                FOREIGN KEY(video_id) REFERENCES videos(video_id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_ai_analyses_video_id ON ai_analyses(video_id);

            CREATE TABLE IF NOT EXISTS watchlists (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE
            );

            CREATE TABLE IF NOT EXISTS watchlist_channels (
                watchlist_id INTEGER NOT NULL,
                channel_id TEXT NOT NULL,
                PRIMARY KEY(watchlist_id, channel_id),
                FOREIGN KEY(watchlist_id) REFERENCES watchlists(id) ON DELETE CASCADE,
                FOREIGN KEY(channel_id) REFERENCES channels(channel_id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )?;

        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![SCHEMA_VERSION, Utc::now().to_rfc3339()],
        )?;
    }

    // Safe additive migration for existing DBs created before `language` was added.
    let _ = conn.execute(
        "ALTER TABLE videos ADD COLUMN language TEXT NOT NULL DEFAULT 'en'",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE channels ADD COLUMN subscriber_count INTEGER",
        [],
    );

    // Title & Thumbnail change tracking tables (always active across syncs).
    let _ = conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS title_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            video_id TEXT NOT NULL,
            old_title TEXT NOT NULL,
            new_title TEXT NOT NULL,
            views_at_change INTEGER NOT NULL DEFAULT 0,
            changed_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_title_history_video ON title_history(video_id, changed_at DESC);

        CREATE TABLE IF NOT EXISTS thumbnail_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            video_id TEXT NOT NULL,
            dhash INTEGER NOT NULL,
            local_path TEXT NOT NULL,
            captured_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_thumb_history_video ON thumbnail_history(video_id, captured_at DESC);
        ",
    );

    if current < 2 {
        // v2: high-scale composite, partial, and sort-covering indexes.
        // Drop redundant single-column outlier_score index replaced by (outlier_score DESC, video_id ASC).
        conn.execute_batch(
            "
            DROP INDEX IF EXISTS idx_videos_outlier_score;
            CREATE INDEX IF NOT EXISTS idx_videos_outlier_id
                ON videos(outlier_score DESC, video_id ASC);
            CREATE INDEX IF NOT EXISTS idx_videos_language
                ON videos(language);
            CREATE INDEX IF NOT EXISTS idx_videos_early_breakout_published
                ON videos(published_at DESC, channel_id)
                WHERE age_adjusted_flag = 1;
            CREATE INDEX IF NOT EXISTS idx_snapshots_captured_at
                ON video_snapshots(captured_at);
            CREATE INDEX IF NOT EXISTS idx_title_history_changed_at
                ON title_history(changed_at DESC);
            CREATE INDEX IF NOT EXISTS idx_ai_analyses_created_at
                ON ai_analyses(created_at DESC);
            ",
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![2, Utc::now().to_rfc3339()],
        )?;
    }

    if current < 3 {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS game_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL,
                config_json TEXT NOT NULL,
                score INTEGER NOT NULL DEFAULT 0,
                correct_count INTEGER NOT NULL DEFAULT 0,
                total_rounds INTEGER NOT NULL DEFAULT 0,
                best_streak INTEGER NOT NULL DEFAULT 0,
                played_at TEXT NOT NULL,
                replay_of_id INTEGER,
                previous_score INTEGER,
                rounds_json TEXT NOT NULL DEFAULT '[]'
            );
            CREATE INDEX IF NOT EXISTS idx_game_history_kind_played
                ON game_history(kind, played_at DESC, id DESC);
            ",
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![3, Utc::now().to_rfc3339()],
        )?;
    }

    if current < 4 {
        // v4: add user video notes table and purge redundant cached AI insights to reclaim DB space.
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS video_notes (
                video_id TEXT PRIMARY KEY,
                note TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY(video_id) REFERENCES videos(video_id) ON DELETE CASCADE
            );
            DELETE FROM ai_analyses;
            ",
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![4, Utc::now().to_rfc3339()],
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(name: &str) -> (Database, PathBuf) {
        let dir = std::env::temp_dir().join("yt_outlier_radar_tests");
        let path = dir.join(format!("{name}_{}.db", Utc::now().timestamp_nanos_opt().unwrap_or(0)));
        let db = Database::open(&path).expect("open temp db");
        (db, path)
    }

    #[test]
    fn settings_should_preserve_api_keys_when_loading_older_json_schema() {
        let (db, path) = temp_db("settings_compat");
        let conn = db.connect_raw().expect("conn");
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)",
            params![r#"{"youtube_api_key":"YT_SECRET_123","ai_api_key":"AI_SECRET_456"}"#],
        )
        .expect("insert legacy settings");
        drop(conn);

        let loaded = db.load_settings().expect("load settings");
        assert_eq!(loaded.youtube_api_key, "YT_SECRET_123");
        assert_eq!(loaded.ai_api_key, "AI_SECRET_456");

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn database_should_use_delete_journal_mode_for_drive_sync_safety() {
        let (db, path) = temp_db("journal_mode");
        assert_eq!(db.journal_mode().expect("journal mode").to_lowercase(), "delete");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn snapshots_should_persist_and_prune_by_retention_window() {
        let (mut db, path) = temp_db("snapshots");
        let now = Utc::now();
        db.upsert_channel(&Channel {
            channel_id: "UC1".into(),
            title: "Chan".into(),
            handle: "@chan".into(),
            median_long_views: 100.0,
            median_short_views: 0.0,
            early_vph_median: 10.0,
            last_synced_at: Some(now),
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        })
        .expect("upsert channel");
        db.upsert_video(&Video {
            video_id: "v1".into(),
            channel_id: "UC1".into(),
            channel_title: "Chan".into(),
            title: "Test".into(),
            published_at: now - Duration::days(10),
            duration_sec: 300,
            is_short: false,
            views: 500,
            likes: Some(25),
            comments: Some(5),
            outlier_score: 5.0,
            vph: 2.0,
            engagement_rate: Some(0.06),
            age_adjusted_flag: false,
            thumbnail_url: String::new(),
            url: "https://www.youtube.com/watch?v=v1".into(),
            tags: vec![],
            language: "en".into(),
        })
        .expect("upsert video");

        db.insert_snapshot("v1", now - Duration::days(120), 100, None, None)
            .expect("insert old snapshot");
        db.insert_snapshot("v1", now - Duration::days(2), 500, Some(25), Some(5))
            .expect("insert recent snapshot");

        let pruned = db.prune_snapshots(90).expect("prune snapshots");
        assert_eq!(pruned, 1);
        assert_eq!(db.list_snapshots("v1").expect("list").len(), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn ai_cache_should_deduplicate_by_video_type_version_and_model() {
        let (mut db, path) = temp_db("ai_cache");
        let now = Utc::now();
        db.upsert_channel(&Channel {
            channel_id: "UC1".into(),
            title: "Chan".into(),
            handle: "@chan".into(),
            median_long_views: 100.0,
            median_short_views: 0.0,
            early_vph_median: 10.0,
            last_synced_at: Some(now),
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        })
        .expect("upsert channel");
        db.upsert_video(&Video {
            video_id: "v1".into(),
            channel_id: "UC1".into(),
            channel_title: "Chan".into(),
            title: "Test".into(),
            published_at: now,
            duration_sec: 300,
            is_short: false,
            views: 500,
            likes: None,
            comments: None,
            outlier_score: 5.0,
            vph: 100.0,
            engagement_rate: None,
            age_adjusted_flag: true,
            thumbnail_url: String::new(),
            url: "https://www.youtube.com/watch?v=v1".into(),
            tags: vec![],
            language: "en".into(),
        })
        .expect("upsert video");

        db.save_analysis("v1", AnalysisType::OutlierBreakdown, "gpt-4o-mini", "v1", "first")
            .expect("save first");
        db.save_analysis("v1", AnalysisType::OutlierBreakdown, "gpt-4o-mini", "v1", "updated")
            .expect("update same key");

        let cached = db
            .get_cached_analysis("v1", AnalysisType::OutlierBreakdown, "v1", "gpt-4o-mini")
            .expect("get cached")
            .expect("present");
        assert_eq!(cached.output_md, "updated");

        let miss = db
            .get_cached_analysis("v1", AnalysisType::OutlierBreakdown, "v2", "gpt-4o-mini")
            .expect("get miss");
        assert!(miss.is_none());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn upsert_channel_batch_should_report_new_vs_updated_and_preserve_subscribers() {
        let (mut db, path) = temp_db("batch_counts_subs");
        let now = Utc::now();
        let ch_with_subs = Channel {
            channel_id: "UCsubs".into(),
            title: "SubChan".into(),
            handle: "@subchan".into(),
            median_long_views: 1_000.0,
            median_short_views: 0.0,
            early_vph_median: 50.0,
            last_synced_at: Some(now),
            etag: None,
            notes: String::new(),
            subscriber_count: Some(125_000),
        };
        let make_vid = |id: &str, views: u64| Video {
            video_id: id.into(),
            channel_id: "UCsubs".into(),
            channel_title: "SubChan".into(),
            title: format!("Video {id}"),
            published_at: now,
            duration_sec: 300,
            is_short: false,
            views,
            likes: Some(10),
            comments: Some(2),
            outlier_score: 2.0,
            vph: 100.0,
            engagement_rate: None,
            age_adjusted_flag: false,
            thumbnail_url: String::new(),
            url: format!("https://www.youtube.com/watch?v={id}"),
            tags: vec![],
            language: "en".into(),
        };

        let (ins, upd) = db
            .upsert_channel_batch(Some(&ch_with_subs), &[make_vid("a", 100), make_vid("b", 200)], now)
            .expect("first batch");
        assert_eq!((ins, upd), (2, 0));

        // Second batch with subscriber_count = None should preserve 125_000
        // and count 1 new + 1 updated video.
        let ch_no_subs = Channel {
            subscriber_count: None,
            ..ch_with_subs
        };
        let (ins2, upd2) = db
            .upsert_channel_batch(Some(&ch_no_subs), &[make_vid("b", 250), make_vid("c", 300)], now)
            .expect("second batch");
        assert_eq!((ins2, upd2), (1, 1));

        let channels = db.list_channels().expect("list channels");
        let saved = channels.iter().find(|c| c.channel_id == "UCsubs").expect("channel saved");
        assert_eq!(saved.subscriber_count, Some(125_000));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn reclassify_all_videos_shorts_should_fix_old_db_rows() {
        let (mut db, path) = temp_db("reclassify_shorts");
        let now = Utc::now();
        db.upsert_channel(&Channel {
            channel_id: "UCr".into(),
            title: "Reclass".into(),
            handle: "@reclass".into(),
            median_long_views: 1_000.0,
            median_short_views: 1_000.0,
            early_vph_median: 50.0,
            last_synced_at: Some(now),
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        })
        .expect("channel");

        // Old DB row 1: 150s #shorts incorrectly marked as Long-form (is_short = false)
        db.upsert_video(&Video {
            video_id: "old_long_short".into(),
            channel_id: "UCr".into(),
            channel_title: "Reclass".into(),
            title: "Crazy Trick #shorts".into(),
            published_at: now,
            duration_sec: 150,
            is_short: false,
            views: 5_000,
            likes: None,
            comments: None,
            outlier_score: 5.0,
            vph: 100.0,
            engagement_rate: None,
            age_adjusted_flag: false,
            thumbnail_url: String::new(),
            url: "https://www.youtube.com/watch?v=old_long_short".into(),
            tags: vec![],
            language: "en".into(),
        })
        .expect("v1");

        // Old DB row 2: 55s Official Trailer incorrectly marked as Short (is_short = true)
        db.upsert_video(&Video {
            video_id: "old_short_trailer".into(),
            channel_id: "UCr".into(),
            channel_title: "Reclass".into(),
            title: "Epic Game Official Trailer".into(),
            published_at: now,
            duration_sec: 55,
            is_short: true,
            views: 20_000,
            likes: None,
            comments: None,
            outlier_score: 20.0,
            vph: 400.0,
            engagement_rate: None,
            age_adjusted_flag: false,
            thumbnail_url: String::new(),
            url: "https://www.youtube.com/watch?v=old_short_trailer".into(),
            tags: vec![],
            language: "en".into(),
        })
        .expect("v2");

        let (changed, total) = db.reclassify_all_videos_shorts(20, 60).expect("reclassify");
        assert_eq!(total, 2);
        assert_eq!(changed, 2);

        let videos = db.list_videos().expect("list");
        let v1 = videos.iter().find(|v| v.video_id == "old_long_short").unwrap();
        let v2 = videos.iter().find(|v| v.video_id == "old_short_trailer").unwrap();
        assert!(v1.is_short, "150s #shorts should be reclassified as Short");
        assert!(!v2.is_short, "55s official trailer should be reclassified as Long-form");

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn recently_synced_channel_ids_should_never_skip_active_early_breakouts() {
        let (mut db, path) = temp_db("recent_breakout");
        let now = Utc::now();
        let make_ch = |id: &str| Channel {
            channel_id: id.into(),
            title: id.into(),
            handle: format!("@{id}"),
            median_long_views: 1_000.0,
            median_short_views: 0.0,
            early_vph_median: 50.0,
            last_synced_at: Some(now - Duration::minutes(10)),
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        };
        db.upsert_channel(&make_ch("UC_breakout")).expect("ch1");
        db.upsert_channel(&make_ch("UC_normal")).expect("ch2");

        // Active early-breakout video (< 72h old) with age_adjusted_flag = true.
        db.upsert_video(&Video {
            video_id: "vb1".into(),
            channel_id: "UC_breakout".into(),
            channel_title: "UC_breakout".into(),
            title: "Breaking Out".into(),
            published_at: now - Duration::hours(12),
            duration_sec: 600,
            is_short: false,
            views: 50_000,
            likes: None,
            comments: None,
            outlier_score: 50.0,
            vph: 4_000.0,
            engagement_rate: None,
            age_adjusted_flag: true,
            thumbnail_url: String::new(),
            url: "https://www.youtube.com/watch?v=vb1".into(),
            tags: vec![],
            language: "en".into(),
        })
        .expect("breakout video");

        let skip = db.recently_synced_channel_ids(now, 24, 72);
        assert!(
            !skip.contains("UC_breakout"),
            "channel with active early breakout must never be skipped"
        );
        assert!(
            skip.contains("UC_normal"),
            "recently synced channel without breakout should be skipped"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn list_videos_after_cursor_should_paginate_deterministically_with_ties() {
        let (mut db, path) = temp_db("cursor_pagination");
        let now = Utc::now();
        db.upsert_channel(&Channel {
            channel_id: "UCc".into(),
            title: "CursorChan".into(),
            handle: "@cursor".into(),
            median_long_views: 1_000.0,
            median_short_views: 0.0,
            early_vph_median: 50.0,
            last_synced_at: Some(now),
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        })
        .expect("channel");

        let entries = [
            ("v_a", 5.0),
            ("v_b", 5.0),
            ("v_c", 5.0),
            ("v_d", 3.0),
            ("v_e", 1.5),
        ];
        for (id, score) in entries {
            db.upsert_video(&Video {
                video_id: id.into(),
                channel_id: "UCc".into(),
                channel_title: "CursorChan".into(),
                title: id.into(),
                published_at: now,
                duration_sec: 300,
                is_short: false,
                views: 1_000,
                likes: None,
                comments: None,
                outlier_score: score,
                vph: 100.0,
                engagement_rate: None,
                age_adjusted_flag: false,
                thumbnail_url: String::new(),
                url: format!("https://www.youtube.com/watch?v={id}"),
                tags: vec![],
                language: "en".into(),
            })
            .expect("video");
        }

        let page1 = db.list_videos_after_cursor(None, None, 2).expect("page 1");
        let ids1: Vec<&str> = page1.iter().map(|v| v.video_id.as_str()).collect();
        assert_eq!(ids1, vec!["v_a", "v_b"]);

        let last1 = page1.last().unwrap();
        let page2 = db
            .list_videos_after_cursor(Some(last1.outlier_score), Some(&last1.video_id), 2)
            .expect("page 2");
        let ids2: Vec<&str> = page2.iter().map(|v| v.video_id.as_str()).collect();
        assert_eq!(ids2, vec!["v_c", "v_d"]);

        let last2 = page2.last().unwrap();
        let page3 = db
            .list_videos_after_cursor(Some(last2.outlier_score), Some(&last2.video_id), 2)
            .expect("page 3");
        let ids3: Vec<&str> = page3.iter().map(|v| v.video_id.as_str()).collect();
        assert_eq!(ids3, vec!["v_e"]);

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn list_watchlists_should_return_empty_and_populated_lists_via_single_join() {
        let (db, path) = temp_db("watchlists_join");
        let conn = db.connect_raw().expect("conn");
        conn.execute_batch(
            "
            INSERT INTO channels (channel_id, title) VALUES ('UC1', 'One'), ('UC2', 'Two');
            INSERT INTO watchlists (id, name) VALUES (1, 'Alpha'), (2, 'Beta');
            INSERT INTO watchlist_channels (watchlist_id, channel_id) VALUES (1, 'UC2'), (1, 'UC1');
            ",
        )
        .expect("seed watchlists");
        drop(conn);

        let lists = db.list_watchlists().expect("list watchlists");
        assert_eq!(lists.len(), 2);
        assert_eq!(lists[0].name, "Alpha");
        assert_eq!(lists[0].channel_ids, vec!["UC1", "UC2"]);
        assert_eq!(lists[1].name, "Beta");
        assert!(lists[1].channel_ids.is_empty());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn seed_demo_data_should_run_once_and_skip_when_populated() {
        let (mut db, path) = temp_db("seed_once");
        assert!(db.seed_demo_data_if_empty().expect("first seed"));
        assert!(!db.seed_demo_data_if_empty().expect("second seed skips"));
        assert_eq!(db.count_videos().expect("video count"), 8);
        assert_eq!(db.list_channels().expect("channel count").len(), 4);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn query_plans_should_use_indexes_for_hot_paths() {
        let (db, path) = temp_db("query_plans");
        let conn = db.connect_raw().expect("conn");

        let plan_for = |sql: &str| -> String {
            let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).expect("explain");
            stmt.query_map([], |row| row.get::<_, String>(3))
                .expect("plan rows")
                .filter_map(Result::ok)
                .collect::<Vec<_>>()
                .join(" | ")
        };

        let breakout_plan = plan_for(
            "SELECT channel_id FROM videos WHERE age_adjusted_flag = 1 AND published_at >= '2026-01-01T00:00:00Z'",
        );
        assert!(
            breakout_plan.contains("idx_videos_early_breakout_published"),
            "expected partial index in plan, got: {breakout_plan}"
        );

        let prune_plan = plan_for(
            "DELETE FROM video_snapshots WHERE id IN (SELECT id FROM video_snapshots WHERE captured_at < '2026-01-01T00:00:00Z' LIMIT 5000)",
        );
        assert!(
            prune_plan.contains("idx_snapshots_captured_at"),
            "expected captured_at index in plan, got: {prune_plan}"
        );

        let title_plan = plan_for(
            "SELECT id FROM title_history ORDER BY changed_at DESC LIMIT 200",
        );
        assert!(
            title_plan.contains("idx_title_history_changed_at"),
            "expected changed_at index in plan, got: {title_plan}"
        );

        let analysis_plan = plan_for(
            "SELECT id FROM ai_analyses ORDER BY created_at DESC",
        );
        assert!(
            analysis_plan.contains("idx_ai_analyses_created_at"),
            "expected created_at index in plan, got: {analysis_plan}"
        );

        let cursor_plan = plan_for(
            "SELECT video_id FROM videos WHERE (outlier_score < 5.0) OR (outlier_score = 5.0 AND video_id > 'abc') ORDER BY outlier_score DESC, video_id ASC LIMIT 50",
        );
        assert!(
            cursor_plan.contains("idx_videos_outlier_id"),
            "expected composite outlier index in plan, got: {cursor_plan}"
        );

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn move_to_path_should_preserve_all_data_and_remove_old_file() {
        let (mut db, old_path) = temp_db("move_src");
        let new_dir = std::env::temp_dir().join(format!(
            "yt_outlier_radar_move_dest_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let new_path = new_dir.join(DEFAULT_DB_FILENAME);

        db.upsert_channel(&Channel {
            channel_id: "UCm".into(),
            title: "MovedChannel".into(),
            handle: "@moved".into(),
            median_long_views: 100.0,
            median_short_views: 0.0,
            early_vph_median: 10.0,
            last_synced_at: None,
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        })
        .expect("seed channel");

        let moved = db.move_to_path(&new_path).expect("move db");
        assert!(new_path.exists(), "moved DB should exist at destination");
        assert!(!old_path.exists(), "old DB should be removed after move");
        assert_eq!(moved.list_channels().expect("channels").len(), 1);
        assert_eq!(moved.list_channels().unwrap()[0].title, "MovedChannel");

        let _ = std::fs::remove_dir_all(new_dir);
    }

    #[test]
    fn game_history_should_cap_at_50_entries_per_kind() {
        let (mut db, path) = temp_db("game_history_cap");
        for i in 0..55usize {
            let entry = GameHistoryEntry {
                id: 0,
                kind: GameKind::Thumbnail,
                config: GameConfig::practice(),
                score: i,
                correct_count: i,
                total_rounds: 60,
                best_streak: i,
                played_at: Utc::now() + Duration::seconds(i as i64),
                replay_of_id: None,
                previous_score: None,
                rounds: vec![],
            };
            db.save_game_history(&entry).expect("save history");
        }

        let hist = db
            .list_game_history(GameKind::Thumbnail)
            .expect("list history");
        assert_eq!(hist.len(), MAX_GAME_HISTORY_PER_KIND);
        assert_eq!(hist[0].score, 54);
        assert_eq!(hist.last().unwrap().score, 5);

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn video_notes_should_save_update_and_clear() {
        let (mut db, path) = temp_db("video_notes");
        let now = Utc::now();
        db.upsert_channel(&Channel {
            channel_id: "UCn".into(),
            title: "NoteChan".into(),
            handle: "@note".into(),
            median_long_views: 100.0,
            median_short_views: 0.0,
            early_vph_median: 10.0,
            last_synced_at: Some(now),
            etag: None,
            notes: String::new(),
            subscriber_count: None,
        })
        .expect("ch");
        db.upsert_video(&Video {
            video_id: "vn1".into(),
            channel_id: "UCn".into(),
            channel_title: "NoteChan".into(),
            title: "Insightful Video".into(),
            published_at: now,
            duration_sec: 600,
            is_short: false,
            views: 1_000,
            likes: None,
            comments: None,
            outlier_score: 2.5,
            vph: 10.0,
            engagement_rate: None,
            age_adjusted_flag: false,
            thumbnail_url: String::new(),
            url: "https://www.youtube.com/watch?v=vn1".into(),
            tags: vec![],
            language: "en".into(),
        })
        .expect("vid");

        db.save_video_note("vn1", "Strong curiosity gap").expect("save");
        assert_eq!(
            db.load_all_video_notes().unwrap().get("vn1").map(String::as_str),
            Some("Strong curiosity gap")
        );

        db.save_video_note("vn1", "Updated insight").expect("update");
        assert_eq!(
            db.load_all_video_notes().unwrap().get("vn1").map(String::as_str),
            Some("Updated insight")
        );

        db.save_video_note("vn1", "   ").expect("clear");
        assert!(db.load_all_video_notes().unwrap().is_empty());

        let _ = std::fs::remove_file(path);
    }
}
