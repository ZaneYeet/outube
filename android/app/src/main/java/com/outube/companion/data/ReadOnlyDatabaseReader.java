package com.outube.companion.data;

import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import com.outube.companion.model.AiAnalysisRecord;
import com.outube.companion.model.ChannelRecord;
import com.outube.companion.model.DatabaseMeta;
import com.outube.companion.model.DiscoveredFormat;
import com.outube.companion.model.GameConfig;
import com.outube.companion.model.GameHistoryEntry;
import com.outube.companion.model.GameKind;
import com.outube.companion.model.GameMode;
import com.outube.companion.model.GameRoundRecord;
import com.outube.companion.model.RadarSnapshot;
import com.outube.companion.model.TitleChangeItem;
import com.outube.companion.model.VideoRecord;
import com.outube.companion.model.VideoSnapshotPoint;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Strictly read-only SQLite reader for yt_outlier_radar.db.
 *
 * SQL optimization notes:
 * - Always opens with SQLiteDatabase.OPEN_READONLY + PRAGMA query_only = ON.
 * - Uses explicit column projections (never SELECT *).
 * - Uses single-pass conditional aggregation for dashboard counts.
 * - Supports keyset (cursor) pagination matching idx_videos_outlier_id:
 *     WHERE (outlier_score < ?1) OR (outlier_score = ?1 AND video_id > ?2)
 *     ORDER BY outlier_score DESC, video_id ASC LIMIT ?3
 * - Introspects schema tables/columns so both v1 and v2 databases load safely.
 * - Intentionally never reads or retains youtube_api_key / ai_api_key.
 */
public final class ReadOnlyDatabaseReader {

    private ReadOnlyDatabaseReader() {}

    @NonNull
    public static RadarSnapshot loadSnapshot(@NonNull File dbFile) {
        try (SQLiteDatabase db = openReadOnly(dbFile)) {
            Set<String> tables = listTables(db);
            if (!tables.contains("videos") || !tables.contains("channels")) {
                throw new IllegalStateException(
                        "Database is missing required 'videos' or 'channels' tables."
                );
            }

            Set<String> channelCols = listColumns(db, "channels");
            Set<String> videoCols = listColumns(db, "videos");

            DatabaseMeta meta = readDatabaseMeta(db, dbFile, tables, videoCols);
            List<ChannelRecord> channels = readChannels(db, channelCols);
            List<VideoRecord> videos = readVideos(db, videoCols);

            List<TitleChangeItem> titleChanges = tables.contains("title_history")
                    ? readTitleChanges(db)
                    : Collections.emptyList();

            List<AiAnalysisRecord> aiAnalyses = tables.contains("ai_analyses")
                    ? readAiAnalyses(db)
                    : Collections.emptyList();

            ReadOnlyPrefs prefs = tables.contains("settings")
                    ? readSafeSettings(db)
                    : ReadOnlyPrefs.EMPTY;

            List<GameHistoryEntry> thumbnailHistory = tables.contains("game_history")
                    ? readGameHistory(db, GameKind.THUMBNAIL)
                    : Collections.emptyList();
            List<GameHistoryEntry> outlierHistory = tables.contains("game_history")
                    ? readGameHistory(db, GameKind.OUTLIER)
                    : Collections.emptyList();

            return new RadarSnapshot(
                    meta,
                    channels,
                    videos,
                    titleChanges,
                    aiAnalyses,
                    prefs.savedVideoIds,
                    prefs.favoriteChannelIds,
                    prefs.myChannelId,
                    prefs.autoTrendReport,
                    prefs.autoTrendFormats,
                    prefs.selectedLanguages,
                    prefs.homeRotationHours,
                    thumbnailHistory,
                    outlierHistory
            );
        }
    }

    /**
     * Keyset (cursor) pagination over videos ordered by (outlier_score DESC, video_id ASC).
     * Runs in O(log N + limit) regardless of page depth when idx_videos_outlier_id exists.
     */
    @NonNull
    public static List<VideoRecord> loadVideosAfterCursor(
            @NonNull File dbFile,
            @Nullable Double lastScore,
            @Nullable String lastVideoId,
            int limit
    ) {
        int safeLimit = Math.max(1, Math.min(limit, 500));
        try (SQLiteDatabase db = openReadOnly(dbFile)) {
            Set<String> videoCols = listColumns(db, "videos");
            String langExpr = videoCols.contains("language") ? "COALESCE(v.language, 'en')" : "'en'";
            String sql;
            String[] args;
            if (lastScore != null && lastVideoId != null) {
                sql = "SELECT v.video_id, v.channel_id, COALESCE(c.title, v.channel_id), v.title, " +
                        "v.published_at, v.duration_sec, v.is_short, v.views, v.likes, v.comments, " +
                        "v.outlier_score, v.vph, v.engagement_rate, v.age_adjusted_flag, " +
                        "v.thumbnail_url, v.url, v.tags_json, " + langExpr + " " +
                        "FROM videos v " +
                        "LEFT JOIN channels c ON c.channel_id = v.channel_id " +
                        "WHERE (v.outlier_score < ?) OR (v.outlier_score = ? AND v.video_id > ?) " +
                        "ORDER BY v.outlier_score DESC, v.video_id ASC " +
                        "LIMIT ?";
                String scoreStr = Double.toString(lastScore);
                args = new String[]{scoreStr, scoreStr, lastVideoId, Integer.toString(safeLimit)};
            } else {
                sql = "SELECT v.video_id, v.channel_id, COALESCE(c.title, v.channel_id), v.title, " +
                        "v.published_at, v.duration_sec, v.is_short, v.views, v.likes, v.comments, " +
                        "v.outlier_score, v.vph, v.engagement_rate, v.age_adjusted_flag, " +
                        "v.thumbnail_url, v.url, v.tags_json, " + langExpr + " " +
                        "FROM videos v " +
                        "LEFT JOIN channels c ON c.channel_id = v.channel_id " +
                        "ORDER BY v.outlier_score DESC, v.video_id ASC " +
                        "LIMIT ?";
                args = new String[]{Integer.toString(safeLimit)};
            }
            return queryVideos(db, sql, args);
        }
    }

    @NonNull
    public static List<VideoSnapshotPoint> loadSnapshots(@NonNull File dbFile, @NonNull String videoId) {
        if (!dbFile.exists()) {
            return Collections.emptyList();
        }
        try (SQLiteDatabase db = openReadOnly(dbFile)) {
            Set<String> tables = listTables(db);
            if (!tables.contains("video_snapshots")) {
                return Collections.emptyList();
            }
            // Uses composite covering index idx_snapshots_video_time (video_id, captured_at ASC).
            String sql = "SELECT id, captured_at, views, likes, comments " +
                    "FROM video_snapshots " +
                    "WHERE video_id = ? " +
                    "ORDER BY captured_at ASC";
            List<VideoSnapshotPoint> out = new ArrayList<>();
            try (Cursor c = db.rawQuery(sql, new String[]{videoId})) {
                while (c.moveToNext()) {
                    long id = c.getLong(0);
                    String capturedAt = c.isNull(1) ? "" : c.getString(1);
                    long views = Math.max(0L, c.getLong(2));
                    Long likes = c.isNull(3) ? null : Math.max(0L, c.getLong(3));
                    Long comments = c.isNull(4) ? null : Math.max(0L, c.getLong(4));
                    out.add(new VideoSnapshotPoint(id, videoId, capturedAt, views, likes, comments));
                }
            }
            return out;
        }
    }

    @NonNull
    private static SQLiteDatabase openReadOnly(@NonNull File dbFile) {
        SQLiteDatabase db = SQLiteDatabase.openDatabase(
                dbFile.getAbsolutePath(),
                null,
                SQLiteDatabase.OPEN_READONLY | SQLiteDatabase.NO_LOCALIZED_COLLATORS
        );
        try {
            db.execSQL("PRAGMA query_only = ON;");
        } catch (Exception ignored) {
            // Older Android SQLite builds may ignore query_only, OPEN_READONLY still enforces it.
        }
        try {
            db.execSQL("PRAGMA trusted_schema = OFF;");
        } catch (Exception ignored) {
            // Older SQLite versions may not recognize trusted_schema.
        }
        return db;
    }

    @NonNull
    private static DatabaseMeta readDatabaseMeta(
            @NonNull SQLiteDatabase db,
            @NonNull File dbFile,
            @NonNull Set<String> tables,
            @NonNull Set<String> videoCols
    ) {
        String journalMode = "unknown";
        try (Cursor c = db.rawQuery("PRAGMA journal_mode;", null)) {
            if (c.moveToFirst() && !c.isNull(0)) {
                journalMode = c.getString(0).toUpperCase();
            }
        } catch (Exception ignored) {}

        int schemaVersion = 1;
        if (tables.contains("schema_migrations")) {
            try (Cursor c = db.rawQuery("SELECT COALESCE(MAX(version), 1) FROM schema_migrations;", null)) {
                if (c.moveToFirst()) {
                    schemaVersion = c.getInt(0);
                }
            } catch (Exception ignored) {}
        }

        // Single-pass conditional aggregation (avoids 5 separate table scans).
        int totalVideos = 0;
        int totalShorts = 0;
        int totalLongForm = 0;
        int highSignalCount = 0;
        int earlyBreakoutsCount = 0;
        String aggSql = "SELECT " +
                "COUNT(*), " +
                "SUM(CASE WHEN is_short != 0 THEN 1 ELSE 0 END), " +
                "SUM(CASE WHEN is_short = 0 THEN 1 ELSE 0 END), " +
                "SUM(CASE WHEN outlier_score >= 3.0 THEN 1 ELSE 0 END), " +
                "SUM(CASE WHEN age_adjusted_flag != 0 THEN 1 ELSE 0 END) " +
                "FROM videos";
        try (Cursor c = db.rawQuery(aggSql, null)) {
            if (c.moveToFirst()) {
                totalVideos = c.getInt(0);
                totalShorts = c.getInt(1);
                totalLongForm = c.getInt(2);
                highSignalCount = c.getInt(3);
                earlyBreakoutsCount = c.getInt(4);
            }
        }

        int totalChannels = queryCount(db, "SELECT COUNT(*) FROM channels");
        int totalSnapshots = tables.contains("video_snapshots")
                ? queryCount(db, "SELECT COUNT(*) FROM video_snapshots")
                : 0;
        int totalTitleChanges = tables.contains("title_history")
                ? queryCount(db, "SELECT COUNT(*) FROM title_history")
                : 0;
        int totalAnalyses = tables.contains("ai_analyses")
                ? queryCount(db, "SELECT COUNT(*) FROM ai_analyses")
                : 0;

        List<String> indexes = new ArrayList<>();
        try (Cursor c = db.rawQuery(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND name NOT LIKE 'sqlite_%' ORDER BY name ASC",
                null
        )) {
            while (c.moveToNext()) {
                if (!c.isNull(0)) {
                    indexes.add(c.getString(0));
                }
            }
        } catch (Exception ignored) {}

        Map<String, Integer> languageCounts = new HashMap<>();
        if (videoCols.contains("language")) {
            try (Cursor c = db.rawQuery(
                    "SELECT COALESCE(language, 'en'), COUNT(*) FROM videos GROUP BY COALESCE(language, 'en') ORDER BY COUNT(*) DESC",
                    null
            )) {
                while (c.moveToNext()) {
                    languageCounts.put(c.getString(0), c.getInt(1));
                }
            } catch (Exception ignored) {}
        } else if (totalVideos > 0) {
            languageCounts.put("en", totalVideos);
        }

        return new DatabaseMeta(
                dbFile.getAbsolutePath(),
                dbFile.length(),
                journalMode,
                schemaVersion,
                totalChannels,
                totalVideos,
                totalLongForm,
                totalShorts,
                highSignalCount,
                earlyBreakoutsCount,
                totalSnapshots,
                totalTitleChanges,
                totalAnalyses,
                indexes,
                languageCounts
        );
    }

    @NonNull
    private static List<ChannelRecord> readChannels(@NonNull SQLiteDatabase db, @NonNull Set<String> cols) {
        String subExpr = cols.contains("subscriber_count") ? "subscriber_count" : "NULL";
        String sql = "SELECT channel_id, title, handle, median_long_views, median_short_views, " +
                "early_vph_median, last_synced_at, notes, " + subExpr + " " +
                "FROM channels ORDER BY title ASC";
        List<ChannelRecord> out = new ArrayList<>();
        try (Cursor c = db.rawQuery(sql, null)) {
            while (c.moveToNext()) {
                out.add(new ChannelRecord(
                        safeString(c, 0),
                        safeString(c, 1),
                        safeString(c, 2),
                        c.isNull(3) ? 0.0 : c.getDouble(3),
                        c.isNull(4) ? 0.0 : c.getDouble(4),
                        c.isNull(5) ? 0.0 : c.getDouble(5),
                        c.isNull(6) ? null : c.getString(6),
                        safeString(c, 7),
                        c.isNull(8) ? null : Math.max(0L, c.getLong(8))
                ));
            }
        }
        return out;
    }

    @NonNull
    private static List<VideoRecord> readVideos(@NonNull SQLiteDatabase db, @NonNull Set<String> videoCols) {
        String langExpr = videoCols.contains("language") ? "COALESCE(v.language, 'en')" : "'en'";
        String sql = "SELECT v.video_id, v.channel_id, COALESCE(c.title, v.channel_id), v.title, " +
                "v.published_at, v.duration_sec, v.is_short, v.views, v.likes, v.comments, " +
                "v.outlier_score, v.vph, v.engagement_rate, v.age_adjusted_flag, " +
                "v.thumbnail_url, v.url, v.tags_json, " + langExpr + " " +
                "FROM videos v " +
                "LEFT JOIN channels c ON c.channel_id = v.channel_id " +
                "ORDER BY v.outlier_score DESC, v.video_id ASC";
        return queryVideos(db, sql, null);
    }

    @NonNull
    private static List<VideoRecord> queryVideos(
            @NonNull SQLiteDatabase db,
            @NonNull String sql,
            @Nullable String[] args
    ) {
        List<VideoRecord> out = new ArrayList<>();
        try (Cursor c = db.rawQuery(sql, args)) {
            while (c.moveToNext()) {
                String tagsRaw = c.isNull(16) ? "[]" : c.getString(16);
                List<String> tags = parseStringList(tagsRaw);
                out.add(new VideoRecord(
                        safeString(c, 0),
                        safeString(c, 1),
                        safeString(c, 2),
                        safeString(c, 3),
                        safeString(c, 4),
                        c.isNull(5) ? 0 : Math.max(0, c.getInt(5)),
                        !c.isNull(6) && c.getInt(6) != 0,
                        c.isNull(7) ? 0L : Math.max(0L, c.getLong(7)),
                        c.isNull(8) ? null : Math.max(0L, c.getLong(8)),
                        c.isNull(9) ? null : Math.max(0L, c.getLong(9)),
                        c.isNull(10) ? 0.0 : c.getDouble(10),
                        c.isNull(11) ? 0.0 : c.getDouble(11),
                        c.isNull(12) ? null : c.getDouble(12),
                        !c.isNull(13) && c.getInt(13) != 0,
                        safeString(c, 14),
                        safeString(c, 15),
                        tags,
                        safeString(c, 17, "en")
                ));
            }
        }
        return out;
    }

    @NonNull
    private static List<TitleChangeItem> readTitleChanges(@NonNull SQLiteDatabase db) {
        String sql = "SELECT t.id, t.video_id, COALESCE(c.title, v.channel_id, ''), t.old_title, " +
                "t.new_title, t.views_at_change, t.changed_at, COALESCE(v.thumbnail_url, '') " +
                "FROM title_history t " +
                "LEFT JOIN videos v ON v.video_id = t.video_id " +
                "LEFT JOIN channels c ON c.channel_id = v.channel_id " +
                "ORDER BY t.changed_at DESC " +
                "LIMIT 200";
        List<TitleChangeItem> out = new ArrayList<>();
        try (Cursor c = db.rawQuery(sql, null)) {
            while (c.moveToNext()) {
                out.add(new TitleChangeItem(
                        c.getLong(0),
                        safeString(c, 1),
                        safeString(c, 2),
                        safeString(c, 3),
                        safeString(c, 4),
                        c.isNull(5) ? 0L : Math.max(0L, c.getLong(5)),
                        safeString(c, 6),
                        safeString(c, 7)
                ));
            }
        } catch (Exception ignored) {}
        return out;
    }

    @NonNull
    private static List<AiAnalysisRecord> readAiAnalyses(@NonNull SQLiteDatabase db) {
        String sql = "SELECT a.id, a.video_id, COALESCE(v.title, a.video_id), a.analysis_type, " +
                "a.model, a.prompt_version, a.output_md, a.created_at " +
                "FROM ai_analyses a " +
                "LEFT JOIN videos v ON v.video_id = a.video_id " +
                "ORDER BY a.created_at DESC " +
                "LIMIT 300";
        List<AiAnalysisRecord> out = new ArrayList<>();
        try (Cursor c = db.rawQuery(sql, null)) {
            while (c.moveToNext()) {
                out.add(new AiAnalysisRecord(
                        c.getLong(0),
                        safeString(c, 1),
                        safeString(c, 2),
                        safeString(c, 3),
                        safeString(c, 4),
                        safeString(c, 5),
                        safeString(c, 6),
                        safeString(c, 7)
                ));
            }
        } catch (Exception ignored) {}
        return out;
    }

    @NonNull
    private static ReadOnlyPrefs readSafeSettings(@NonNull SQLiteDatabase db) {
        String jsonRaw = null;
        try (Cursor c = db.rawQuery(
                "SELECT value FROM settings WHERE key = 'app_settings' LIMIT 1",
                null
        )) {
            if (c.moveToFirst() && !c.isNull(0)) {
                jsonRaw = c.getString(0);
            }
        } catch (Exception ignored) {}

        if (jsonRaw == null || jsonRaw.isBlank()) {
            return ReadOnlyPrefs.EMPTY;
        }

        try {
            JSONObject obj = new JSONObject(jsonRaw);
            Set<String> savedIds = parseJsonStringSet(obj.optJSONArray("saved_video_ids"));
            Set<String> favIds = parseJsonStringSet(obj.optJSONArray("favorite_channel_ids"));
            List<String> langs = new ArrayList<>(parseJsonStringSet(obj.optJSONArray("selected_languages")));
            String myChannelId = obj.optString("my_channel_id", "").trim();
            String autoReport = obj.optString("auto_trend_report", "").trim();
            if (autoReport.length() > 50_000) {
                autoReport = autoReport.substring(0, 50_000);
            }

            List<DiscoveredFormat> discovered = new ArrayList<>();
            JSONArray fmtArr = obj.optJSONArray("auto_trend_formats");
            if (fmtArr != null) {
                int maxFormats = Math.min(fmtArr.length(), 200);
                for (int i = 0; i < maxFormats; i++) {
                    JSONObject item = fmtArr.optJSONObject(i);
                    if (item == null) continue;
                    String pattern = item.optString("pattern", "").trim();
                    if (pattern.isEmpty()) continue;
                    String why = item.optString("why_it_works", "").trim();
                    List<String> vids = new ArrayList<>(parseJsonStringSet(item.optJSONArray("video_ids")));
                    discovered.add(new DiscoveredFormat(pattern, why, vids));
                }
            }

            int homeRotationHours = Math.max(1, obj.optInt("home_rotation_hours", 24));
            return new ReadOnlyPrefs(savedIds, favIds, myChannelId, autoReport, discovered, langs, homeRotationHours);
        } catch (Exception ignored) {
            return ReadOnlyPrefs.EMPTY;
        }
    }

    @NonNull
    private static List<GameHistoryEntry> readGameHistory(@NonNull SQLiteDatabase db, @NonNull GameKind kind) {
        String sql = "SELECT id, config_json, score, correct_count, total_rounds, best_streak, " +
                "played_at, previous_score, rounds_json " +
                "FROM game_history " +
                "WHERE kind = ? " +
                "ORDER BY played_at DESC, id DESC " +
                "LIMIT 50";
        List<GameHistoryEntry> out = new ArrayList<>();
        try (Cursor c = db.rawQuery(sql, new String[]{kind.getDbKey()})) {
            while (c.moveToNext()) {
                long id = c.getLong(0);
                String configRaw = c.isNull(1) ? "{}" : c.getString(1);
                int score = c.getInt(2);
                int correct = c.getInt(3);
                int total = c.getInt(4);
                int bestStreak = c.getInt(5);
                String playedAt = safeString(c, 6);
                Integer prevScore = c.isNull(7) ? null : c.getInt(7);
                String roundsRaw = c.isNull(8) ? "[]" : c.getString(8);

                GameConfig config = parseGameConfig(configRaw);
                List<GameRoundRecord> rounds = parseGameRounds(roundsRaw);
                out.add(new GameHistoryEntry(
                        id, kind, config, score, correct, total, bestStreak, playedAt, prevScore, rounds
                ));
            }
        } catch (Exception ignored) {}
        return out;
    }

    @NonNull
    private static GameConfig parseGameConfig(@NonNull String rawJson) {
        try {
            JSONObject obj = new JSONObject(rawJson);
            String modeRaw = obj.optString("mode", "Practice").toLowerCase();
            GameMode mode;
            if (modeRaw.contains("difficult")) {
                mode = GameMode.DIFFICULT;
            } else if (modeRaw.contains("custom")) {
                mode = GameMode.CUSTOM;
            } else {
                mode = GameMode.PRACTICE;
            }
            Integer timeLimit = obj.isNull("time_limit_sec") ? null : obj.optInt("time_limit_sec");
            Integer roundLimit = obj.isNull("round_limit") ? null : obj.optInt("round_limit");
            Integer lives = obj.isNull("lives") ? null : obj.optInt("lives");
            return new GameConfig(mode, timeLimit, roundLimit, lives);
        } catch (Exception e) {
            return new GameConfig(GameMode.PRACTICE, null, null, null);
        }
    }

    @NonNull
    private static List<GameRoundRecord> parseGameRounds(@NonNull String rawJson) {
        List<GameRoundRecord> out = new ArrayList<>();
        try {
            JSONArray arr = new JSONArray(rawJson);
            int maxRounds = Math.min(arr.length(), 200);
            for (int i = 0; i < maxRounds; i++) {
                JSONObject obj = arr.optJSONObject(i);
                if (obj == null) continue;
                int roundIdx = obj.optInt("round_index", i);
                List<String> videoIds = parseStringList(
                        obj.optJSONArray("video_ids") != null ? obj.optJSONArray("video_ids").toString() : "[]"
                );
                int correctIdx = obj.optInt("correct_index", 0);
                Integer chosenIdx = obj.isNull("chosen_index") ? null : obj.optInt("chosen_index");
                boolean timedOut = obj.optBoolean("timed_out", false);
                out.add(new GameRoundRecord(roundIdx, videoIds, correctIdx, chosenIdx, timedOut));
            }
        } catch (Exception ignored) {}
        return out;
    }

    private static int queryCount(@NonNull SQLiteDatabase db, @NonNull String sql) {
        try (Cursor c = db.rawQuery(sql, null)) {
            if (c.moveToFirst()) {
                return c.getInt(0);
            }
        } catch (Exception ignored) {}
        return 0;
    }

    @NonNull
    private static Set<String> listTables(@NonNull SQLiteDatabase db) {
        Set<String> tables = new HashSet<>();
        try (Cursor c = db.rawQuery(
                "SELECT name FROM sqlite_master WHERE type = 'table'",
                null
        )) {
            while (c.moveToNext()) {
                if (!c.isNull(0)) {
                    tables.add(c.getString(0));
                }
            }
        }
        return tables;
    }

    @NonNull
    private static Set<String> listColumns(@NonNull SQLiteDatabase db, @NonNull String tableName) {
        if (!"channels".equals(tableName) && !"videos".equals(tableName)) {
            throw new IllegalArgumentException("Unexpected table name: " + tableName);
        }
        Set<String> cols = new HashSet<>();
        // Explicitly allowlisted constant internal table names only.
        try (Cursor c = db.rawQuery("PRAGMA table_info(" + tableName + ");", null)) {
            int nameIdx = c.getColumnIndex("name");
            while (c.moveToNext()) {
                if (nameIdx >= 0 && !c.isNull(nameIdx)) {
                    cols.add(c.getString(nameIdx));
                }
            }
        }
        return cols;
    }

    @NonNull
    private static List<String> parseStringList(@NonNull String rawJson) {
        try {
            JSONArray arr = new JSONArray(rawJson);
            List<String> out = new ArrayList<>(arr.length());
            for (int i = 0; i < arr.length(); i++) {
                String v = arr.optString(i, "").trim();
                if (!v.isEmpty()) {
                    out.add(v);
                }
            }
            return out;
        } catch (Exception e) {
            return Collections.emptyList();
        }
    }

    @NonNull
    private static Set<String> parseJsonStringSet(@Nullable JSONArray arr) {
        if (arr == null || arr.length() == 0) {
            return Collections.emptySet();
        }
        Set<String> out = new LinkedHashSet<>(arr.length());
        for (int i = 0; i < arr.length(); i++) {
            String v = arr.optString(i, "").trim();
            if (!v.isEmpty()) {
                out.add(v);
            }
        }
        return out;
    }

    @NonNull
    private static String safeString(@NonNull Cursor c, int idx) {
        return safeString(c, idx, "");
    }

    @NonNull
    private static String safeString(@NonNull Cursor c, int idx, @NonNull String fallback) {
        if (c.isNull(idx)) return fallback;
        String v = c.getString(idx);
        return v != null ? v : fallback;
    }

    private static final class ReadOnlyPrefs {
        static final ReadOnlyPrefs EMPTY = new ReadOnlyPrefs(
                Collections.emptySet(),
                Collections.emptySet(),
                "",
                "",
                Collections.emptyList(),
                Collections.emptyList(),
                24
        );

        final Set<String> savedVideoIds;
        final Set<String> favoriteChannelIds;
        final String myChannelId;
        final String autoTrendReport;
        final List<DiscoveredFormat> autoTrendFormats;
        final List<String> selectedLanguages;
        final int homeRotationHours;

        ReadOnlyPrefs(
                Set<String> savedVideoIds,
                Set<String> favoriteChannelIds,
                String myChannelId,
                String autoTrendReport,
                List<DiscoveredFormat> autoTrendFormats,
                List<String> selectedLanguages,
                int homeRotationHours
        ) {
            this.savedVideoIds = savedVideoIds;
            this.favoriteChannelIds = favoriteChannelIds;
            this.myChannelId = myChannelId;
            this.autoTrendReport = autoTrendReport;
            this.autoTrendFormats = autoTrendFormats;
            this.selectedLanguages = selectedLanguages;
            this.homeRotationHours = homeRotationHours;
        }
    }
}
