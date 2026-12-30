package com.outube.companion.model

/**
 * All read-only navigation sections mirrored from the desktop app (src/models.rs).
 * Deliberately excludes ExportImport, scraping, AI generation, and API key settings.
 */
enum class CompanionPage(
    val label: String,
    val shortLabel: String,
    val group: String,
    val subtitle: String,
) {
    HOME("Home", "Home", "Outliers", "Randomized outlier feed to spark new video ideas"),
    OUTLIERS("All Outliers", "Outliers", "Outliers", "All outlier videos ranked and filterable"),
    BOOKMARKS("Bookmarks", "Saved", "Outliers", "Videos bookmarked in your desktop database"),
    EARLY_BREAKOUTS("Early Breakouts", "Breakouts", "Outliers", "Recent uploads (< 72h) outpacing early velocity"),
    THUMBNAIL_GAME("Thumbnail Game", "Thumbnails", "Games", "Pick which video earned more views"),
    OUTLIER_GAME("Outlier Game", "Outliers", "Games", "Pick which video outperformed its channel most"),
    TRENDING_FORMATS("Trending Formats", "Formats", "Analyze", "Local pattern clusters & imported formats"),
    WORD_ANALYZER("Word Analyzer", "Words", "Analyze", "Exact whole-word outlier scoring & unlimited comparison"),
    CHANGES("Title Changes", "Changes", "Analyze", "Before -> After title edits logged across syncs"),
    AI_INSIGHTS("Cached Insights", "Insights", "Analyze", "Read-only cached analyses stored inside the DB"),
    FAVORITES("Favorite Channels", "Favorites", "Tracked", "Pinned creators — tap to view their videos"),
    MY_CHANNEL("My Channel", "Channel", "Tracked", "Your channel baselines and outlier uploads"),
    CHANNELS_LIBRARY("Channels & Library", "Library", "System", "Browse tracked channels and language counts"),
    DATABASE("Database & Display", "Database", "System", "Link Google Drive DB via stock file manager"),
}

enum class FormatFilter(val label: String) {
    ALL("All"),
    LONG_FORM("Long-form"),
    SHORTS("Shorts"),
}

enum class AgeFilter(val label: String, val maxHours: Double?) {
    ANY("All time", null),
    LAST_WEEK("Last week", 24.0 * 7.0),
    LAST_MONTH("Last month", 24.0 * 30.0),
    LAST_3_MONTHS("3 months", 24.0 * 90.0),
    LAST_6_MONTHS("6 months", 24.0 * 180.0),
    LAST_YEAR("1 year", 24.0 * 365.0),
    LAST_2_YEARS("2 years", 24.0 * 730.0),
}

enum class DurationFilter(val label: String) {
    ANY("Any"),
    UNDER_1M("< 1m"),
    FROM_1_TO_10M("1–10m"),
    FROM_10_TO_30M("10–30m"),
    OVER_30M("30m+");

    fun matches(durationSec: Int): Boolean = when (this) {
        ANY -> true
        UNDER_1M -> durationSec in 1..59
        FROM_1_TO_10M -> durationSec in 60..599
        FROM_10_TO_30M -> durationSec in 600..1799
        OVER_30M -> durationSec >= 1800
    }
}

enum class SortField(val label: String) {
    OUTLIER_SCORE("Outlier Score"),
    VPH("VPH"),
    VIEWS("Views"),
    PUBLISHED_AT("Published"),
    CHANNEL("Channel"),
    LANGUAGE("Language"),
}

data class FeedFilter(
    val query: String = "",
    val minOutlierScore: Double = 1.0,
    /** null means NO upper limit so outliers above 500x (e.g. 1,000x, 5,000x) are never hidden. */
    val maxOutlierScore: Double? = null,
    val minViews: Long = 0L,
    val maxViews: Long? = null,
    val format: FormatFilter = FormatFilter.ALL,
    val age: AgeFilter = AgeFilter.ANY,
    val duration: DurationFilter = DurationFilter.ANY,
    val sort: SortField = SortField.OUTLIER_SCORE,
    val sortAsc: Boolean = false,
    val languageFilter: String? = null,
    val channelFilterId: String? = null,
    val channelFilterTitle: String? = null,
) {
    fun hasActiveFilters(): Boolean =
        minOutlierScore > 1.0 ||
            maxOutlierScore != null ||
            minViews > 0L ||
            maxViews != null ||
            format != FormatFilter.ALL ||
            age != AgeFilter.ANY ||
            duration != DurationFilter.ANY ||
            languageFilter != null ||
            channelFilterId != null
}

enum class GameKind(val dbKey: String, val label: String, val description: String) {
    THUMBNAIL(
        "thumbnail",
        "Thumbnail Game",
        "Two long-form videos appear — pick the one with higher views.",
    ),
    OUTLIER(
        "outlier",
        "Outlier Game",
        "Three long-form videos from the same channel — pick the highest outlier score.",
    ),
}

enum class GameMode(val label: String, val description: String) {
    PRACTICE(
        "Practice",
        "Unlimited rounds · No lives · No time limit.",
    ),
    DIFFICULT(
        "Difficult",
        "3 lives · 30s per round.",
    ),
    CUSTOM(
        "Custom",
        "Configure timer, rounds, and lives below.",
    ),
}

data class GameConfig(
    val mode: GameMode = GameMode.PRACTICE,
    val timeLimitSec: Int? = null,
    val roundLimit: Int? = null,
    val lives: Int? = null,
)

data class GameRoundRecord(
    val roundIndex: Int,
    val videoIds: List<String>,
    val correctIndex: Int,
    val chosenIndex: Int?,
    val timedOut: Boolean,
)

data class GameHistoryEntry(
    val id: Long,
    val kind: GameKind,
    val config: GameConfig,
    val score: Int,
    val correctCount: Int,
    val totalRounds: Int,
    val bestStreak: Int,
    val playedAt: String,
    val previousScore: Int?,
    val rounds: List<GameRoundRecord>,
)

data class ActiveGameState(
    val kind: GameKind,
    val config: GameConfig,
    val replayRounds: List<GameRoundRecord>? = null,
    val replayCursor: Int = 0,
    val previousScore: Int? = null,
    val currentVideoIds: List<String> = emptyList(),
    val currentChannelTitle: String = "",
    val currentCorrectIndex: Int = 0,
    val currentChosenIndex: Int? = null,
    val currentTimedOut: Boolean = false,
    val score: Int = 0,
    val correctCount: Int = 0,
    val currentStreak: Int = 0,
    val bestStreak: Int = 0,
    val livesLeft: Int? = null,
    val secondsLeft: Int? = null,
    val roundsPlayed: List<GameRoundRecord> = emptyList(),
    val finished: Boolean = false,
)

data class DatabaseMeta(
    val path: String,
    val sizeBytes: Long,
    val journalMode: String,
    val schemaVersion: Int,
    val totalChannels: Int,
    val totalVideos: Int,
    val totalLongForm: Int,
    val totalShorts: Int,
    val highSignalCount: Int,
    val earlyBreakoutsCount: Int,
    val totalSnapshots: Int,
    val totalTitleChanges: Int,
    val totalAnalyses: Int,
    val indexes: List<String>,
    val languageCounts: Map<String, Int>,
)

data class ChannelRecord(
    val channelId: String,
    val title: String,
    val handle: String,
    val medianLongViews: Double,
    val medianShortViews: Double,
    val earlyVphMedian: Double,
    val lastSyncedAt: String?,
    val notes: String,
    val subscriberCount: Long?,
)

data class VideoRecord(
    val videoId: String,
    val channelId: String,
    val channelTitle: String,
    val title: String,
    val publishedAt: String,
    val durationSec: Int,
    val isShort: Boolean,
    val views: Long,
    val likes: Long?,
    val comments: Long?,
    val outlierScore: Double,
    val vph: Double,
    val engagementRate: Double?,
    val ageAdjustedFlag: Boolean,
    val thumbnailUrl: String,
    val url: String,
    val tags: List<String>,
    val language: String,
)

data class VideoSnapshotPoint(
    val id: Long,
    val videoId: String,
    val capturedAt: String,
    val views: Long,
    val likes: Long?,
    val comments: Long?,
)

data class TitleChangeItem(
    val id: Long,
    val videoId: String,
    val channelTitle: String,
    val oldTitle: String,
    val newTitle: String,
    val viewsAtChange: Long,
    val changedAt: String,
    val thumbnailUrl: String,
)

data class AiAnalysisRecord(
    val id: Long,
    val videoId: String,
    val videoTitle: String,
    val analysisType: String,
    val model: String,
    val promptVersion: String,
    val outputMd: String,
    val createdAt: String,
) {
    val displayType: String
        get() = when (analysisType) {
            "outlier_breakdown" -> "Outlier Breakdown"
            "derivative_ideas" -> "Derivative Ideas"
            "comment_sentiment" -> "Comment Sentiment"
            else -> analysisType
        }
}

data class DiscoveredFormat(
    val pattern: String,
    val whyItWorks: String,
    val videoIds: List<String>,
)

data class FormatCluster(
    val label: String,
    val description: String,
    val matchCount: Int,
    val avgOutlierScore: Double,
    val totalViews: Long,
    val sampleVideos: List<VideoRecord>,
    val isFromDb: Boolean,
)

data class RadarSnapshot(
    val meta: DatabaseMeta,
    val channels: List<ChannelRecord>,
    val videos: List<VideoRecord>,
    val titleChanges: List<TitleChangeItem>,
    val aiAnalyses: List<AiAnalysisRecord>,
    val savedVideoIds: Set<String>,
    val favoriteChannelIds: Set<String>,
    val myChannelId: String,
    val autoTrendReport: String,
    val autoTrendFormats: List<DiscoveredFormat>,
    val selectedLanguages: List<String>,
    val homeRotationHours: Int,
    val thumbnailGameHistory: List<GameHistoryEntry>,
    val outlierGameHistory: List<GameHistoryEntry>,
)

data class WordAnalysisReport(
    val query: String = "",
    val matchCount: Int = 0,
    val avgOutlierScore: Double = 0.0,
    val medianOutlierScore: Double = 0.0,
    val highSignalPct: Double = 0.0,
    val totalViews: Long = 0L,
    val topVideos: List<VideoRecord> = emptyList(),
)

data class LinkedDbInfo(
    val uriString: String,
    val displayName: String,
    val sizeBytes: Long,
    val lastSyncedEpochMs: Long,
    val remoteLastModifiedEpochMs: Long = 0L,
    val contentSha256: String = "",
)
