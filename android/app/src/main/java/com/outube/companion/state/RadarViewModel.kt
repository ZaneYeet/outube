package com.outube.companion.state

import android.app.Application
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.outube.companion.data.FormatClusterEngine
import com.outube.companion.data.Formatters
import com.outube.companion.data.ReadOnlyDatabaseReader
import com.outube.companion.data.SqliteDatabaseCopier
import com.outube.companion.model.ActiveGameState
import com.outube.companion.model.AiAnalysisRecord
import com.outube.companion.model.ChannelRecord
import com.outube.companion.model.CompanionPage
import com.outube.companion.model.FeedFilter
import com.outube.companion.model.FormatCluster
import com.outube.companion.model.FormatFilter
import com.outube.companion.model.GameConfig
import com.outube.companion.model.GameHistoryEntry
import com.outube.companion.model.GameKind
import com.outube.companion.model.GameMode
import com.outube.companion.model.GameRoundRecord
import com.outube.companion.model.LinkedDbInfo
import com.outube.companion.model.RadarSnapshot
import com.outube.companion.model.SortField
import com.outube.companion.model.VideoRecord
import com.outube.companion.model.VideoSnapshotPoint
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.Instant
import kotlin.random.Random

data class RadarUiState(
    val activePage: CompanionPage = CompanionPage.HOME,
    val linkedDbInfo: LinkedDbInfo? = null,
    val snapshot: RadarSnapshot? = null,
    val homeFormatFilter: FormatFilter = FormatFilter.ALL,
    val homeVideos: List<VideoRecord> = emptyList(),
    val homeSeed: Long = System.currentTimeMillis() / (1000L * 60L * 60L * 24L),
    val filteredVideos: List<VideoRecord> = emptyList(),
    val maxDatasetOutlierScore: Double = 1000.0,
    val bookmarkedVideos: List<VideoRecord> = emptyList(),
    val earlyBreakoutVideos: List<VideoRecord> = emptyList(),
    val favoriteChannels: List<ChannelRecord> = emptyList(),
    val myChannel: ChannelRecord? = null,
    val myChannelVideos: List<VideoRecord> = emptyList(),
    val localFormatClusters: List<FormatCluster> = emptyList(),
    val importedFormatClusters: List<FormatCluster> = emptyList(),
    val videoCountsByChannel: Map<String, Int> = emptyMap(),
    val channelsById: Map<String, ChannelRecord> = emptyMap(),
    val videosById: Map<String, VideoRecord> = emptyMap(),
    val thumbnailGameConfig: GameConfig = GameConfig(GameMode.PRACTICE, null, null, null),
    val outlierGameConfig: GameConfig = GameConfig(GameMode.PRACTICE, null, null, null),
    val activeGame: ActiveGameState? = null,
    val thumbnailGameHistory: List<GameHistoryEntry> = emptyList(),
    val outlierGameHistory: List<GameHistoryEntry> = emptyList(),
    val inspectingHistoryEntry: GameHistoryEntry? = null,
    val filter: FeedFilter = FeedFilter(),
    val showFiltersSheet: Boolean = false,
    val selectedVideo: VideoRecord? = null,
    val selectedVideoSnapshots: List<VideoSnapshotPoint> = emptyList(),
    val selectedVideoAnalyses: List<AiAnalysisRecord> = emptyList(),
    val isLoadingSnapshots: Boolean = false,
    val isLoadingDb: Boolean = false,
    val statusMessage: String? = null,
    val errorMessage: String? = null,
    val darkTheme: Boolean = true,
    val dynamicColor: Boolean = false,
    val reducedMotion: Boolean = false,
)

class RadarViewModel(application: Application) : AndroidViewModel(application) {
    private val prefs = RadarPreferences(application)
    private var nextSessionHistoryId = -1L

    private val _uiState = MutableStateFlow(
        RadarUiState(
            linkedDbInfo = prefs.getLinkedDbInfo(),
            darkTheme = prefs.isDarkTheme(),
            dynamicColor = prefs.isDynamicColor(),
            reducedMotion = prefs.isReducedMotion(),
        )
    )
    val uiState: StateFlow<RadarUiState> = _uiState.asStateFlow()

    init {
        loadExistingLocalCopyIfPresent()
    }

    private fun loadExistingLocalCopyIfPresent() {
        val localFile = SqliteDatabaseCopier.getLocalDatabaseFile(getApplication())
        if (!localFile.exists()) return
        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingDb = true, errorMessage = null) }
            try {
                val snapshot = withContext(Dispatchers.IO) {
                    ReadOnlyDatabaseReader.loadSnapshot(localFile)
                }
                applySnapshot(snapshot, prefs.getLinkedDbInfo(), status = null)
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(
                        isLoadingDb = false,
                        errorMessage = "Could not open cached database: ${e.message ?: "unknown error"}",
                    )
                }
            }
        }
    }

    fun linkDatabaseUri(uri: Uri) {
        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingDb = true, errorMessage = null, statusMessage = null) }
            try {
                val app = getApplication<Application>()
                val copyResult = withContext(Dispatchers.IO) {
                    SqliteDatabaseCopier.copyFromUri(app, uri)
                }
                val info = LinkedDbInfo(
                    uriString = uri.toString(),
                    displayName = copyResult.displayName,
                    sizeBytes = copyResult.sizeBytes,
                    lastSyncedEpochMs = copyResult.copiedAtEpochMs,
                )
                val snapshot = withContext(Dispatchers.IO) {
                    ReadOnlyDatabaseReader.loadSnapshot(copyResult.dbFile)
                }
                prefs.saveLinkedDbInfo(info)
                applySnapshot(
                    snapshot = snapshot,
                    linkedInfo = info,
                    status = "Linked ${copyResult.displayName} (${snapshot.meta.totalVideos} videos, read-only)",
                )
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(
                        isLoadingDb = false,
                        errorMessage = e.message ?: "Failed to link database from file manager.",
                    )
                }
            }
        }
    }

    fun reloadFromLinkedUri() {
        val info = _uiState.value.linkedDbInfo ?: return
        val uri = try {
            Uri.parse(info.uriString)
        } catch (_: Exception) {
            _uiState.update { it.copy(errorMessage = "Saved file link is invalid. Please re-link.") }
            return
        }
        linkDatabaseUri(uri)
    }

    fun unlinkDatabase() {
        SqliteDatabaseCopier.clearLocalCopy(getApplication())
        prefs.clearLinkedDbInfo()
        _uiState.update {
            it.copy(
                linkedDbInfo = null,
                snapshot = null,
                homeVideos = emptyList(),
                filteredVideos = emptyList(),
                bookmarkedVideos = emptyList(),
                earlyBreakoutVideos = emptyList(),
                favoriteChannels = emptyList(),
                myChannel = null,
                myChannelVideos = emptyList(),
                localFormatClusters = emptyList(),
                importedFormatClusters = emptyList(),
                videoCountsByChannel = emptyMap(),
                channelsById = emptyMap(),
                videosById = emptyMap(),
                activeGame = null,
                thumbnailGameHistory = emptyList(),
                outlierGameHistory = emptyList(),
                inspectingHistoryEntry = null,
                selectedVideo = null,
                selectedVideoSnapshots = emptyList(),
                selectedVideoAnalyses = emptyList(),
                statusMessage = "Database unlinked and local copy removed.",
                errorMessage = null,
            )
        }
    }

    fun selectPage(page: CompanionPage) {
        _uiState.update {
            it.copy(
                activePage = page,
                inspectingHistoryEntry = if (page == CompanionPage.THUMBNAIL_GAME || page == CompanionPage.OUTLIER_GAME) {
                    it.inspectingHistoryEntry
                } else {
                    null
                },
            )
        }
    }

    // -----------------------------------------------------------------------
    // Home Feed (randomized outliers with format pill & manual shuffle)
    // -----------------------------------------------------------------------

    fun setHomeFormatFilter(format: FormatFilter) {
        val snap = _uiState.value.snapshot ?: return
        val seed = _uiState.value.homeSeed
        _uiState.update {
            it.copy(
                homeFormatFilter = format,
                homeVideos = buildHomeVideos(snap.videos, format, seed),
            )
        }
    }

    fun refreshHomeRandomOrder() {
        val snap = _uiState.value.snapshot ?: return
        val newSeed = System.nanoTime()
        val fmt = _uiState.value.homeFormatFilter
        _uiState.update {
            it.copy(
                homeSeed = newSeed,
                homeVideos = buildHomeVideos(snap.videos, fmt, newSeed),
            )
        }
    }

    private fun buildHomeVideos(
        videos: List<VideoRecord>,
        format: FormatFilter,
        seed: Long,
    ): List<VideoRecord> {
        val matching = videos.filter { v ->
            when (format) {
                FormatFilter.ALL -> true
                FormatFilter.LONG_FORM -> !v.isShort
                FormatFilter.SHORTS -> v.isShort
            }
        }
        return matching.shuffled(Random(seed))
    }

    // -----------------------------------------------------------------------
    // Filters & Sorting (uncapped above 500x!)
    // -----------------------------------------------------------------------

    fun updateFilter(transform: (FeedFilter) -> FeedFilter) {
        val nextFilter = transform(_uiState.value.filter)
        val snap = _uiState.value.snapshot
        _uiState.update {
            it.copy(
                filter = nextFilter,
                filteredVideos = if (snap != null) applyFilters(snap.videos, nextFilter) else emptyList(),
            )
        }
    }

    fun resetFilters() {
        updateFilter { FeedFilter(query = it.query) }
    }

    fun setShowFiltersSheet(show: Boolean) {
        _uiState.update { it.copy(showFiltersSheet = show) }
    }

    fun viewChannelInOutliers(channelId: String, channelTitle: String) {
        updateFilter {
            it.copy(
                channelFilterId = channelId,
                channelFilterTitle = channelTitle,
            )
        }
        _uiState.update { it.copy(activePage = CompanionPage.OUTLIERS) }
    }

    // -----------------------------------------------------------------------
    // Video Detail
    // -----------------------------------------------------------------------

    fun openVideoDetail(video: VideoRecord) {
        val analyses = _uiState.value.snapshot
            ?.aiAnalyses
            ?.filter { it.videoId == video.videoId }
            ?: emptyList()
        _uiState.update {
            it.copy(
                selectedVideo = video,
                selectedVideoSnapshots = emptyList(),
                selectedVideoAnalyses = analyses,
                isLoadingSnapshots = true,
            )
        }
        viewModelScope.launch {
            val localFile = SqliteDatabaseCopier.getLocalDatabaseFile(getApplication())
            val snapshots = withContext(Dispatchers.IO) {
                try {
                    ReadOnlyDatabaseReader.loadSnapshots(localFile, video.videoId)
                } catch (_: Exception) {
                    emptyList()
                }
            }
            _uiState.update { current ->
                if (current.selectedVideo?.videoId == video.videoId) {
                    current.copy(selectedVideoSnapshots = snapshots, isLoadingSnapshots = false)
                } else {
                    current
                }
            }
        }
    }

    fun closeVideoDetail() {
        _uiState.update {
            it.copy(
                selectedVideo = null,
                selectedVideoSnapshots = emptyList(),
                selectedVideoAnalyses = emptyList(),
                isLoadingSnapshots = false,
            )
        }
    }

    // -----------------------------------------------------------------------
    // Thumbnail Game & Outlier Game (strictly read-only against DB)
    // -----------------------------------------------------------------------

    fun selectGameMode(kind: GameKind, mode: GameMode) {
        val next = when (mode) {
            GameMode.PRACTICE -> GameConfig(mode, null, null, null)
            GameMode.DIFFICULT -> GameConfig(mode, timeLimitSec = 30, roundLimit = null, lives = 3)
            GameMode.CUSTOM -> {
                val cur = if (kind == GameKind.THUMBNAIL) _uiState.value.thumbnailGameConfig else _uiState.value.outlierGameConfig
                cur.copy(mode = GameMode.CUSTOM)
            }
        }
        _uiState.update {
            if (kind == GameKind.THUMBNAIL) it.copy(thumbnailGameConfig = next)
            else it.copy(outlierGameConfig = next)
        }
    }

    fun updateGameCustomConfig(
        kind: GameKind,
        timeLimitSec: Int? = null,
        updateTime: Boolean = false,
        roundLimit: Int? = null,
        updateRounds: Boolean = false,
        lives: Int? = null,
        updateLives: Boolean = false,
    ) {
        _uiState.update { st ->
            val cur = if (kind == GameKind.THUMBNAIL) st.thumbnailGameConfig else st.outlierGameConfig
            val updated = cur.copy(
                mode = GameMode.CUSTOM,
                timeLimitSec = if (updateTime) timeLimitSec else cur.timeLimitSec,
                roundLimit = if (updateRounds) roundLimit else cur.roundLimit,
                lives = if (updateLives) lives else cur.lives,
            )
            if (kind == GameKind.THUMBNAIL) st.copy(thumbnailGameConfig = updated)
            else st.copy(outlierGameConfig = updated)
        }
    }

    fun startGame(kind: GameKind, replayEntry: GameHistoryEntry? = null) {
        val st = _uiState.value
        val snap = st.snapshot ?: return
        val config = replayEntry?.config ?: if (kind == GameKind.THUMBNAIL) st.thumbnailGameConfig else st.outlierGameConfig
        val replayRounds = replayEntry?.rounds?.takeIf { it.isNotEmpty() }

        val firstRound = if (replayRounds != null) {
            buildReplayRound(replayRounds[0], st.videosById)
        } else {
            generateRandomRound(kind, snap.videos)
        }

        if (firstRound == null) {
            _uiState.update {
                it.copy(
                    errorMessage = if (kind == GameKind.THUMBNAIL) {
                        "Need at least 2 long-form videos with different view counts."
                    } else {
                        "Need at least one channel with 3+ long-form videos."
                    }
                )
            }
            return
        }

        _uiState.update {
            it.copy(
                inspectingHistoryEntry = null,
                activeGame = ActiveGameState(
                    kind = kind,
                    config = config,
                    replayRounds = replayRounds,
                    replayCursor = 0,
                    previousScore = replayEntry?.score,
                    currentVideoIds = firstRound.videoIds,
                    currentChannelTitle = firstRound.channelTitle,
                    currentCorrectIndex = firstRound.correctIndex,
                    livesLeft = config.lives,
                    secondsLeft = config.timeLimitSec,
                ),
            )
        }
    }

    fun submitGameAnswer(chosenIndex: Int) {
        _uiState.update { st ->
            val game = st.activeGame ?: return@update st
            if (game.finished || game.currentChosenIndex != null || game.currentTimedOut) return@update st
            val isCorrect = chosenIndex == game.currentCorrectIndex
            val nextScore = if (isCorrect) game.score + 1 else game.score
            val nextCorrect = if (isCorrect) game.correctCount + 1 else game.correctCount
            val nextStreak = if (isCorrect) game.currentStreak + 1 else 0
            val nextBest = maxOf(game.bestStreak, nextStreak)
            val nextLives = game.livesLeft?.let { if (isCorrect) it else (it - 1).coerceAtLeast(0) }
            val record = GameRoundRecord(
                roundIndex = game.roundsPlayed.size,
                videoIds = game.currentVideoIds,
                correctIndex = game.currentCorrectIndex,
                chosenIndex = chosenIndex,
                timedOut = false,
            )
            st.copy(
                activeGame = game.copy(
                    currentChosenIndex = chosenIndex,
                    score = nextScore,
                    correctCount = nextCorrect,
                    currentStreak = nextStreak,
                    bestStreak = nextBest,
                    livesLeft = nextLives,
                    roundsPlayed = game.roundsPlayed + record,
                )
            )
        }
    }

    fun tickGameTimer() {
        _uiState.update { st ->
            val game = st.activeGame ?: return@update st
            if (game.finished || game.currentChosenIndex != null || game.currentTimedOut) return@update st
            val secs = game.secondsLeft ?: return@update st
            if (secs > 1) {
                st.copy(activeGame = game.copy(secondsLeft = secs - 1))
            } else {
                val nextLives = game.livesLeft?.let { (it - 1).coerceAtLeast(0) }
                val record = GameRoundRecord(
                    roundIndex = game.roundsPlayed.size,
                    videoIds = game.currentVideoIds,
                    correctIndex = game.currentCorrectIndex,
                    chosenIndex = null,
                    timedOut = true,
                )
                st.copy(
                    activeGame = game.copy(
                        secondsLeft = 0,
                        currentTimedOut = true,
                        currentStreak = 0,
                        livesLeft = nextLives,
                        roundsPlayed = game.roundsPlayed + record,
                    )
                )
            }
        }
    }

    fun advanceGameRound() {
        val st = _uiState.value
        val game = st.activeGame ?: return
        val snap = st.snapshot ?: return
        val hitLives = game.livesLeft != null && game.livesLeft <= 0
        val hitRounds = game.config.roundLimit != null && game.roundsPlayed.size >= game.config.roundLimit
        val replayFinished = game.replayRounds != null && (game.replayCursor + 1) >= game.replayRounds.size

        if (hitLives || hitRounds || replayFinished) {
            finishActiveGame()
            return
        }

        val nextCursor = game.replayCursor + 1
        val nextRound = if (game.replayRounds != null) {
            buildReplayRound(game.replayRounds[nextCursor], st.videosById)
        } else {
            generateRandomRound(game.kind, snap.videos)
        }

        if (nextRound == null) {
            finishActiveGame()
            return
        }

        _uiState.update {
            it.copy(
                activeGame = game.copy(
                    replayCursor = nextCursor,
                    currentVideoIds = nextRound.videoIds,
                    currentChannelTitle = nextRound.channelTitle,
                    currentCorrectIndex = nextRound.correctIndex,
                    currentChosenIndex = null,
                    currentTimedOut = false,
                    secondsLeft = game.config.timeLimitSec,
                )
            )
        }
    }

    fun finishActiveGame() {
        _uiState.update { st ->
            val game = st.activeGame ?: return@update st
            if (game.finished) return@update st
            val finishedGame = game.copy(finished = true)
            if (game.roundsPlayed.isEmpty()) {
                return@update st.copy(activeGame = null)
            }
            val entry = GameHistoryEntry(
                id = nextSessionHistoryId--,
                kind = game.kind,
                config = game.config,
                score = game.score,
                correctCount = game.correctCount,
                totalRounds = game.roundsPlayed.size,
                bestStreak = game.bestStreak,
                playedAt = Instant.now().toString(),
                previousScore = game.previousScore,
                rounds = game.roundsPlayed,
            )
            if (game.kind == GameKind.THUMBNAIL) {
                st.copy(
                    activeGame = finishedGame,
                    thumbnailGameHistory = (listOf(entry) + st.thumbnailGameHistory).take(50),
                )
            } else {
                st.copy(
                    activeGame = finishedGame,
                    outlierGameHistory = (listOf(entry) + st.outlierGameHistory).take(50),
                )
            }
        }
    }

    fun exitActiveGame() {
        _uiState.update { it.copy(activeGame = null) }
    }

    fun inspectGameHistory(entry: GameHistoryEntry?) {
        _uiState.update { it.copy(inspectingHistoryEntry = entry) }
    }

    private data class GeneratedRound(
        val videoIds: List<String>,
        val channelTitle: String,
        val correctIndex: Int,
    )

    private fun buildReplayRound(
        record: GameRoundRecord,
        videosById: Map<String, VideoRecord>,
    ): GeneratedRound? {
        if (record.videoIds.size < 2) return null
        val chTitle = videosById[record.videoIds.first()]?.channelTitle ?: ""
        return GeneratedRound(
            videoIds = record.videoIds,
            channelTitle = chTitle,
            correctIndex = record.correctIndex.coerceIn(0, record.videoIds.lastIndex),
        )
    }

    private fun generateRandomRound(kind: GameKind, videos: List<VideoRecord>): GeneratedRound? {
        val longForm = videos.filter { !it.isShort && it.views > 0L }
        return when (kind) {
            GameKind.THUMBNAIL -> {
                if (longForm.size < 2) return null
                repeat(20) {
                    val first = longForm.random()
                    val second = longForm.random()
                    if (first.videoId != second.videoId && first.views != second.views) {
                        val correctIdx = if (first.views > second.views) 0 else 1
                        return GeneratedRound(
                            videoIds = listOf(first.videoId, second.videoId),
                            channelTitle = "",
                            correctIndex = correctIdx,
                        )
                    }
                }
                null
            }
            GameKind.OUTLIER -> {
                val eligibleChannels = longForm
                    .groupBy { it.channelId }
                    .values
                    .filter { it.size >= 3 }
                if (eligibleChannels.isEmpty()) return null
                val bucket = eligibleChannels.random()
                val picked = bucket.shuffled().take(3)
                val bestIdx = picked.indices.maxByOrNull { picked[it].outlierScore } ?: 0
                GeneratedRound(
                    videoIds = picked.map { it.videoId },
                    channelTitle = picked.first().channelTitle,
                    correctIndex = bestIdx,
                )
            }
        }
    }

    // -----------------------------------------------------------------------
    // Display & Messages
    // -----------------------------------------------------------------------

    fun dismissMessages() {
        _uiState.update { it.copy(statusMessage = null, errorMessage = null) }
    }

    fun toggleDarkTheme(dark: Boolean) {
        prefs.setDarkTheme(dark)
        _uiState.update { it.copy(darkTheme = dark) }
    }

    fun toggleDynamicColor(enabled: Boolean) {
        prefs.setDynamicColor(enabled)
        _uiState.update { it.copy(dynamicColor = enabled) }
    }

    fun toggleReducedMotion(enabled: Boolean) {
        prefs.setReducedMotion(enabled)
        _uiState.update { it.copy(reducedMotion = enabled) }
    }

    private suspend fun applySnapshot(
        snapshot: RadarSnapshot,
        linkedInfo: LinkedDbInfo?,
        status: String?,
    ) {
        val seed = _uiState.value.homeSeed
        val homeFmt = _uiState.value.homeFormatFilter

        val computed = withContext(Dispatchers.Default) {
            val channelsById = snapshot.channels.associateBy { it.channelId }
            val videosById = snapshot.videos.associateBy { it.videoId }
            val countsByCh = snapshot.videos.groupingBy { it.channelId }.eachCount()
            val maxOutlier = snapshot.videos.maxOfOrNull { it.outlierScore }?.coerceAtLeast(1000.0) ?: 1000.0
            val bookmarked = snapshot.videos
                .filter { snapshot.savedVideoIds.contains(it.videoId) }
                .sortedByDescending { it.outlierScore }
            val breakouts = snapshot.videos
                .filter { it.ageAdjustedFlag }
                .sortedByDescending { it.vph }
            val favChannels = snapshot.channels
                .filter { snapshot.favoriteChannelIds.contains(it.channelId) }
            val myCh = snapshot.myChannelId.takeIf { it.isNotBlank() }?.let { channelsById[it] }
            val myVids = if (snapshot.myChannelId.isNotBlank()) {
                snapshot.videos.filter { it.channelId == snapshot.myChannelId }
            } else {
                emptyList()
            }
            val localClusters = FormatClusterEngine.buildLocalClusters(snapshot.videos)
            val importedClusters = snapshot.autoTrendFormats.mapNotNull { fmt ->
                val matched = fmt.videoIds.mapNotNull { videosById[it] }
                    .sortedByDescending { it.outlierScore }
                val avg = if (matched.isEmpty()) 0.0 else matched.map { it.outlierScore }.average()
                val views = matched.sumOf { it.views }
                FormatCluster(
                    label = fmt.pattern,
                    description = fmt.whyItWorks,
                    matchCount = matched.size,
                    avgOutlierScore = avg,
                    totalViews = views,
                    sampleVideos = matched.take(8),
                    isFromDb = true,
                )
            }
            val currentFilter = _uiState.value.filter
            val filtered = applyFilters(snapshot.videos, currentFilter)
            val homeVids = buildHomeVideos(snapshot.videos, homeFmt, seed)
            ComputedSnapshotData(
                channelsById = channelsById,
                videosById = videosById,
                countsByCh = countsByCh,
                maxOutlier = maxOutlier,
                homeVideos = homeVids,
                bookmarked = bookmarked,
                breakouts = breakouts,
                favChannels = favChannels,
                myCh = myCh,
                myVids = myVids,
                localClusters = localClusters,
                importedClusters = importedClusters,
                filtered = filtered,
            )
        }

        _uiState.update {
            it.copy(
                linkedDbInfo = linkedInfo,
                snapshot = snapshot,
                homeVideos = computed.homeVideos,
                filteredVideos = computed.filtered,
                maxDatasetOutlierScore = computed.maxOutlier,
                bookmarkedVideos = computed.bookmarked,
                earlyBreakoutVideos = computed.breakouts,
                favoriteChannels = computed.favChannels,
                myChannel = computed.myCh,
                myChannelVideos = computed.myVids,
                localFormatClusters = computed.localClusters,
                importedFormatClusters = computed.importedClusters,
                videoCountsByChannel = computed.countsByCh,
                channelsById = computed.channelsById,
                videosById = computed.videosById,
                thumbnailGameHistory = snapshot.thumbnailGameHistory,
                outlierGameHistory = snapshot.outlierGameHistory,
                isLoadingDb = false,
                statusMessage = status,
                errorMessage = null,
            )
        }
    }

    private fun applyFilters(videos: List<VideoRecord>, filter: FeedFilter): List<VideoRecord> {
        val nowMs = System.currentTimeMillis()
        val maxHours = filter.age.maxHours
        val query = filter.query.trim()

        val filtered = videos.filter { v ->
            if (filter.channelFilterId != null && v.channelId != filter.channelFilterId) return@filter false
            if (filter.languageFilter != null && !v.language.equals(filter.languageFilter, ignoreCase = true)) return@filter false
            when (filter.format) {
                FormatFilter.ALL -> {}
                FormatFilter.LONG_FORM -> if (v.isShort) return@filter false
                FormatFilter.SHORTS -> if (!v.isShort) return@filter false
            }
            if (v.outlierScore < filter.minOutlierScore) return@filter false
            // Uncapped when maxOutlierScore is null so >500x outliers ALWAYS show!
            if (filter.maxOutlierScore != null && v.outlierScore > filter.maxOutlierScore) return@filter false
            if (v.views < filter.minViews) return@filter false
            if (filter.maxViews != null && v.views > filter.maxViews) return@filter false
            if (!filter.duration.matches(v.durationSec)) return@filter false
            if (maxHours != null && Formatters.hoursSince(v.publishedAt, nowMs) > maxHours) return@filter false
            if (query.isNotEmpty()) {
                val matchesTitle = Formatters.fuzzyMatches(v.title, query)
                val matchesCh = Formatters.fuzzyMatches(v.channelTitle, query)
                if (!matchesTitle && !matchesCh) return@filter false
            }
            true
        }

        val comparator = when (filter.sort) {
            SortField.OUTLIER_SCORE -> compareBy<VideoRecord> { it.outlierScore }.thenBy { it.videoId }
            SortField.VPH -> compareBy<VideoRecord> { it.vph }.thenBy { it.videoId }
            SortField.VIEWS -> compareBy<VideoRecord> { it.views }.thenBy { it.videoId }
            SortField.PUBLISHED_AT -> compareBy<VideoRecord> { Formatters.parseIsoToEpochMs(it.publishedAt) }
            SortField.CHANNEL -> compareBy<VideoRecord> { it.channelTitle.lowercase() }.thenBy { it.videoId }
            SortField.LANGUAGE -> compareBy<VideoRecord> { it.language.lowercase() }.thenBy { it.videoId }
        }
        return if (filter.sortAsc) {
            filtered.sortedWith(comparator)
        } else {
            filtered.sortedWith(comparator.reversed())
        }
    }

    private data class ComputedSnapshotData(
        val channelsById: Map<String, ChannelRecord>,
        val videosById: Map<String, VideoRecord>,
        val countsByCh: Map<String, Int>,
        val maxOutlier: Double,
        val homeVideos: List<VideoRecord>,
        val bookmarked: List<VideoRecord>,
        val breakouts: List<VideoRecord>,
        val favChannels: List<ChannelRecord>,
        val myCh: ChannelRecord?,
        val myVids: List<VideoRecord>,
        val localClusters: List<FormatCluster>,
        val importedClusters: List<FormatCluster>,
        val filtered: List<VideoRecord>,
    )
}
