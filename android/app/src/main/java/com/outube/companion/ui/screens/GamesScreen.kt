package com.outube.companion.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.model.ActiveGameState
import com.outube.companion.model.GameConfig
import com.outube.companion.model.GameHistoryEntry
import com.outube.companion.model.GameKind
import com.outube.companion.model.GameMode
import com.outube.companion.model.GameRoundRecord
import com.outube.companion.state.RadarUiState
import com.outube.companion.state.RadarViewModel
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.ExpressivePressCard
import com.outube.companion.ui.components.MetricChip
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.PageHeader
import com.outube.companion.ui.components.VideoThumbnailBox
import kotlinx.coroutines.delay
import java.util.Locale

@Composable
fun GamesScreen(
    state: RadarUiState,
    kind: GameKind,
    viewModel: RadarViewModel,
    onPickFromDrive: () -> Unit,
) {
    val activeGame = state.activeGame?.takeIf { it.kind == kind }
    val history = if (kind == GameKind.THUMBNAIL) state.thumbnailGameHistory else state.outlierGameHistory
    val inspecting = state.inspectingHistoryEntry?.takeIf { it.kind == kind }

    // Countdown timer loop for active timed rounds
    val isTimedActive = activeGame != null &&
        !activeGame.finished &&
        activeGame.currentChosenIndex == null &&
        !activeGame.currentTimedOut &&
        activeGame.secondsLeft != null

    LaunchedEffect(isTimedActive, activeGame?.roundsPlayed?.size) {
        while (isTimedActive) {
            delay(1000L)
            viewModel.tickGameTimer()
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (state.snapshot == null) {
            item(key = "header") {
                PageHeader(
                    title = kind.label,
                    subtitle = kind.description,
                    countBadge = "No DB",
                )
            }
            item(key = "no-db") {
                Spacer(Modifier.height(12.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        when {
            activeGame != null && activeGame.finished -> {
                item(key = "summary") {
                    GameSummaryView(
                        state = state,
                        game = activeGame,
                        onBack = viewModel::exitActiveGame,
                        onPlayAgain = {
                            viewModel.exitActiveGame()
                            viewModel.startGame(kind)
                        },
                    )
                }
            }
            activeGame != null -> {
                item(key = "active") {
                    ActiveGameView(
                        state = state,
                        game = activeGame,
                        onSelectOption = viewModel::submitGameAnswer,
                        onNextRound = viewModel::advanceGameRound,
                        onEndGame = viewModel::finishActiveGame,
                    )
                }
            }
            inspecting != null -> {
                item(key = "history-detail") {
                    HistoryDetailView(
                        state = state,
                        entry = inspecting,
                        onBack = { viewModel.inspectGameHistory(null) },
                        onReplay = {
                            viewModel.inspectGameHistory(null)
                            viewModel.startGame(kind, inspecting)
                        },
                    )
                }
            }
            else -> {
                val config = if (kind == GameKind.THUMBNAIL) state.thumbnailGameConfig else state.outlierGameConfig
                item(key = "header") {
                    PageHeader(
                        title = kind.label,
                        subtitle = kind.description,
                        countBadge = "READ-ONLY",
                    )
                }
                item(key = "modes") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        GameMode.entries.forEach { mode ->
                            ModePresetCard(
                                mode = mode,
                                selected = config.mode == mode,
                                onClick = { viewModel.selectGameMode(kind, mode) },
                            )
                        }
                    }
                }
                item(key = "advanced") {
                    AdvancedControlsCard(
                        config = config,
                        onUpdateTime = { valTime ->
                            viewModel.updateGameCustomConfig(kind, timeLimitSec = valTime, updateTime = true)
                        },
                        onUpdateRounds = { valRounds ->
                            viewModel.updateGameCustomConfig(kind, roundLimit = valRounds, updateRounds = true)
                        },
                        onUpdateLives = { valLives ->
                            viewModel.updateGameCustomConfig(kind, lives = valLives, updateLives = true)
                        },
                    )
                }
                item(key = "start") {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = { viewModel.startGame(kind) },
                            shape = CircleShape,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Start ${kind.label}")
                        }
                        Text(
                            text = "Mode: ${config.mode.label} · Timer: ${config.timeLimitSec?.let { "${it}s" } ?: "Off"} · Rounds: ${config.roundLimit?.toString() ?: "Unlimited"} · Lives: ${config.lives?.toString() ?: "Off"}",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                item(key = "history-header") {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 6.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Game History",
                            style = MaterialTheme.typography.titleMedium,
                            color = MaterialTheme.colorScheme.onBackground,
                        )
                        Text(
                            text = "${history.size}/50 saved",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                if (history.isEmpty()) {
                    item(key = "history-empty") {
                        EmptyStateCard(
                            title = "No completed games yet",
                            body = "Play a round above to review your score and streaks. History from your desktop database loads here read-only.",
                        )
                    }
                } else {
                    items(
                        items = history,
                        key = { it.id },
                    ) { entry ->
                        HistoryRowCard(
                            entry = entry,
                            onInspect = { viewModel.inspectGameHistory(entry) },
                            onReplay = { viewModel.startGame(kind, entry) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ModePresetCard(
    mode: GameMode,
    selected: Boolean,
    onClick: () -> Unit,
) {
    ExpressivePressCard(onClick = onClick) {
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = MaterialTheme.shapes.large,
            color = if (selected) {
                MaterialTheme.colorScheme.surfaceContainerHigh
            } else {
                MaterialTheme.colorScheme.surfaceContainer
            },
            border = BorderStroke(
                width = if (selected) 1.5.dp else 1.dp,
                color = if (selected) {
                    MaterialTheme.colorScheme.primary
                } else {
                    MaterialTheme.colorScheme.outlineVariant
                },
            ),
        ) {
            Column(
                modifier = Modifier.padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = "${mode.label} Mode",
                    style = MaterialTheme.typography.titleMedium,
                    color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                )
                Text(
                    text = mode.description,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AdvancedControlsCard(
    config: GameConfig,
    onUpdateTime: (Int?) -> Unit,
    onUpdateRounds: (Int?) -> Unit,
    onUpdateLives: (Int?) -> Unit,
) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = "Advanced Controls",
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )

            Text("Time per round", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                listOf(null to "Off", 10 to "10s", 15 to "15s", 30 to "30s", 45 to "45s", 60 to "60s").forEach { (v, lbl) ->
                    FilterChip(
                        selected = config.timeLimitSec == v,
                        onClick = { onUpdateTime(v) },
                        label = { Text(lbl) },
                        shape = CircleShape,
                    )
                }
            }

            Text("Rounds", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                listOf(null to "Unlimited", 5 to "5", 10 to "10", 20 to "20", 50 to "50").forEach { (v, lbl) ->
                    FilterChip(
                        selected = config.roundLimit == v,
                        onClick = { onUpdateRounds(v) },
                        label = { Text(lbl) },
                        shape = CircleShape,
                    )
                }
            }

            Text("Lives", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                listOf(null to "Off", 1 to "1", 3 to "3", 5 to "5").forEach { (v, lbl) ->
                    FilterChip(
                        selected = config.lives == v,
                        onClick = { onUpdateLives(v) },
                        label = { Text(lbl) },
                        shape = CircleShape,
                    )
                }
            }
        }
    }
}

@Composable
private fun ActiveGameView(
    state: RadarUiState,
    game: ActiveGameState,
    onSelectOption: (Int) -> Unit,
    onNextRound: () -> Unit,
    onEndGame: () -> Unit,
) {
    val revealed = game.currentChosenIndex != null || game.currentTimedOut
    val roundNum = game.roundsPlayed.size + if (revealed) 0 else 1
    val roundLabel = game.config.roundLimit?.let { "$roundNum/$it" } ?: "$roundNum"
    val promptText = if (game.kind == GameKind.THUMBNAIL) {
        "Which video has higher views?"
    } else {
        "Which ${game.currentChannelTitle} video has the highest outlier score?"
    }

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        // Status strip
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = MaterialTheme.shapes.large,
            color = MaterialTheme.colorScheme.surfaceContainer,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    CompactStat("Score", game.score.toString(), MaterialTheme.colorScheme.primary)
                    CompactStat("Streak", game.currentStreak.toString(), MaterialTheme.colorScheme.onSurface)
                    CompactStat("Round", roundLabel, MaterialTheme.colorScheme.onSurfaceVariant)
                    if (game.livesLeft != null) {
                        CompactStat(
                            "Lives",
                            if (game.livesLeft == 0) "0" else "♥".repeat(game.livesLeft),
                            Color(0xFFF87171),
                        )
                    }
                    if (game.secondsLeft != null) {
                        CompactStat(
                            "Time",
                            "${game.secondsLeft}s",
                            if (game.secondsLeft <= 5) Color(0xFFF87171) else MaterialTheme.colorScheme.primary,
                        )
                    }
                }
                OutlinedButton(
                    onClick = onEndGame,
                    shape = CircleShape,
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                ) {
                    Text("End", style = MaterialTheme.typography.labelMedium)
                }
            }
        }

        Text(
            text = promptText,
            style = MaterialTheme.typography.headlineSmall,
            color = MaterialTheme.colorScheme.onBackground,
        )

        game.currentVideoIds.forEachIndexed { idx, videoId ->
            val video = state.videosById[videoId]
            val isCorrect = idx == game.currentCorrectIndex
            val isChosen = game.currentChosenIndex == idx

            val borderColor = when {
                !revealed -> MaterialTheme.colorScheme.outlineVariant
                isCorrect -> Color(0xFF22C55E)
                isChosen -> Color(0xFFEF4444)
                else -> MaterialTheme.colorScheme.outlineVariant
            }

            ExpressivePressCard(
                onClick = { if (!revealed) onSelectOption(idx) },
            ) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = MaterialTheme.shapes.large,
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    border = BorderStroke(if (revealed && (isCorrect || isChosen)) 2.dp else 1.dp, borderColor),
                ) {
                    Column(modifier = Modifier.fillMaxWidth()) {
                        VideoThumbnailBox(
                            thumbnailUrl = video?.thumbnailUrl.orEmpty(),
                            modifier = Modifier
                                .fillMaxWidth()
                                .aspectRatio(16f / 9f)
                                .clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp)),
                        )
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Text(
                                text = video?.title ?: videoId,
                                style = MaterialTheme.typography.titleMedium,
                                color = MaterialTheme.colorScheme.onSurface,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = video?.channelTitle.orEmpty(),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            if (revealed && video != null) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(top = 6.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(
                                        text = if (game.kind == GameKind.THUMBNAIL) {
                                            "${Formatters.formatCompactCount(video.views)} views"
                                        } else {
                                            String.format(Locale.US, "%.1fx outlier", video.outlierScore)
                                        },
                                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                                        color = if (isCorrect) Color(0xFF22C55E) else MaterialTheme.colorScheme.onSurface,
                                    )
                                    Text(
                                        text = if (game.kind == GameKind.THUMBNAIL) {
                                            String.format(Locale.US, "%.1fx", video.outlierScore)
                                        } else {
                                            "${Formatters.formatCompactCount(video.views)} views"
                                        },
                                        style = MaterialTheme.typography.labelMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        if (revealed) {
            val isCorrect = game.currentChosenIndex == game.currentCorrectIndex
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = when {
                        game.currentTimedOut -> "Time's up!"
                        isCorrect -> "Correct!"
                        else -> "Wrong pick"
                    },
                    style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.Bold),
                    color = if (isCorrect) Color(0xFF22C55E) else Color(0xFFF87171),
                )
                Button(onClick = onNextRound, shape = CircleShape) {
                    Text("Next Round")
                }
            }
        }
    }
}

@Composable
private fun GameSummaryView(
    state: RadarUiState,
    game: ActiveGameState,
    onBack: () -> Unit,
    onPlayAgain: () -> Unit,
) {
    val total = game.roundsPlayed.size
    val acc = if (total == 0) 0 else ((game.correctCount.toDouble() / total) * 100.0).toInt()

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(
            text = "${game.kind.label} — Results",
            style = MaterialTheme.typography.headlineSmall,
            color = MaterialTheme.colorScheme.onBackground,
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            MetricChip("Score", "${game.correctCount}/$total", Modifier.weight(1f))
            MetricChip("Accuracy", "$acc%", Modifier.weight(1f))
            MetricChip("Streak", "${game.bestStreak}", Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onBack, shape = CircleShape, modifier = Modifier.weight(1f)) {
                Text("Back to Setup")
            }
            Button(onClick = onPlayAgain, shape = CircleShape, modifier = Modifier.weight(1f)) {
                Text("Play Again")
            }
        }
        RoundsBreakdown(state = state, kind = game.kind, rounds = game.roundsPlayed)
    }
}

@Composable
private fun HistoryDetailView(
    state: RadarUiState,
    entry: GameHistoryEntry,
    onBack: () -> Unit,
    onReplay: () -> Unit,
) {
    val acc = if (entry.totalRounds == 0) 0 else ((entry.correctCount.toDouble() / entry.totalRounds) * 100.0).toInt()
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(
            text = "${entry.kind.label} · ${entry.config.mode.label}",
            style = MaterialTheme.typography.headlineSmall,
            color = MaterialTheme.colorScheme.onBackground,
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            MetricChip("Score", "${entry.correctCount}/${entry.totalRounds}", Modifier.weight(1f))
            MetricChip("Accuracy", "$acc%", Modifier.weight(1f))
            MetricChip("Streak", "${entry.bestStreak}", Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onBack, shape = CircleShape, modifier = Modifier.weight(1f)) {
                Text("Back")
            }
            Button(onClick = onReplay, shape = CircleShape, modifier = Modifier.weight(1f)) {
                Text("Replay Rounds")
            }
        }
        RoundsBreakdown(state = state, kind = entry.kind, rounds = entry.rounds)
    }
}

@Composable
private fun HistoryRowCard(
    entry: GameHistoryEntry,
    onInspect: () -> Unit,
    onReplay: () -> Unit,
) {
    val acc = if (entry.totalRounds == 0) 0 else ((entry.correctCount.toDouble() / entry.totalRounds) * 100.0).toInt()
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = "${entry.config.mode.label} · ${entry.correctCount}/${entry.totalRounds} ($acc%)",
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                )
                Text(
                    text = "Streak ${entry.bestStreak} · ${Formatters.formatDateShort(entry.playedAt)}",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                OutlinedButton(
                    onClick = onInspect,
                    shape = CircleShape,
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                ) {
                    Text("View", style = MaterialTheme.typography.labelSmall)
                }
                Button(
                    onClick = onReplay,
                    shape = CircleShape,
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                ) {
                    Text("Replay", style = MaterialTheme.typography.labelSmall)
                }
            }
        }
    }
}

@Composable
private fun RoundsBreakdown(
    state: RadarUiState,
    kind: GameKind,
    rounds: List<GameRoundRecord>,
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        rounds.forEach { r ->
            val ok = r.chosenIndex == r.correctIndex
            val winnerId = r.videoIds.getOrNull(r.correctIndex)
            val winner = winnerId?.let { state.videosById[it] }
            val winnerLabel = when {
                winner == null -> "Video not in current DB"
                kind == GameKind.THUMBNAIL -> "${winner.title} (${Formatters.formatCompactCount(winner.views)})"
                else -> "${winner.title} (${String.format(Locale.US, "%.1fx", winner.outlierScore)})"
            }
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = MaterialTheme.shapes.small,
                color = MaterialTheme.colorScheme.surfaceContainer,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Row(
                    modifier = Modifier.padding(10.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "#${r.roundIndex + 1}",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Text(
                        text = when {
                            r.timedOut -> "Timeout"
                            ok -> "Correct"
                            else -> "Wrong"
                        },
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Bold),
                        color = if (ok) Color(0xFF22C55E) else Color(0xFFF87171),
                    )
                    Text(
                        text = winnerLabel,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }
}

@Composable
private fun CompactStat(label: String, value: String, color: Color) {
    Column {
        Text(label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(
            value,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
            color = color,
        )
    }
}
