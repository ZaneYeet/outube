package com.outube.companion.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.model.FormatFilter
import com.outube.companion.model.VideoRecord
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.AppIcons
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.VideoCard

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun HomeScreen(
    state: RadarUiState,
    onOpenAllOutliers: () -> Unit,
    onFormatChange: (FormatFilter) -> Unit,
    onShuffleFeed: () -> Unit,
    onVideoClick: (VideoRecord) -> Unit,
    onPickFromDrive: () -> Unit,
) {
    val snapshot = state.snapshot
    val savedIds = snapshot?.savedVideoIds ?: emptySet()
    val rotationHours = snapshot?.homeRotationHours ?: 24

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "hero") {
            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = buildAnnotatedString {
                        append("Research Your Next ")
                        withStyle(SpanStyle(color = MaterialTheme.colorScheme.primary)) {
                            append("Outlier")
                        }
                    },
                    style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.Bold),
                    color = MaterialTheme.colorScheme.onBackground,
                    textAlign = TextAlign.Center,
                )

                if (snapshot != null) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Button(
                            onClick = onOpenAllOutliers,
                            shape = CircleShape,
                            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
                        ) {
                            Icon(
                                imageVector = AppIcons.Radar,
                                contentDescription = null,
                                modifier = Modifier.size(16.dp),
                            )
                            Spacer(Modifier.width(6.dp))
                            Text("All Outliers")
                        }

                        FormatFilter.entries.forEach { fmt ->
                            FilterChip(
                                selected = state.homeFormatFilter == fmt,
                                onClick = { onFormatChange(fmt) },
                                label = { Text(fmt.label) },
                                shape = CircleShape,
                            )
                        }

                        OutlinedButton(
                            onClick = onShuffleFeed,
                            shape = CircleShape,
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp),
                        ) {
                            Icon(
                                imageVector = AppIcons.Refresh,
                                contentDescription = "Shuffle feed",
                                modifier = Modifier.size(16.dp),
                            )
                            Spacer(Modifier.width(6.dp))
                            Text("Refresh")
                        }
                    }

                    Text(
                        text = "${Formatters.formatCompactCount(state.homeVideos.size.toLong())} randomized outliers · auto-rotates every ${rotationHours}h",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                    )
                }
            }
        }

        if (snapshot == null) {
            item(key = "no-db") {
                Spacer(Modifier.height(8.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        if (state.homeVideos.isEmpty()) {
            item(key = "empty") {
                EmptyStateCard(
                    title = "No videos for this format filter",
                    body = "Switch back to All or open All Outliers to inspect the full database.",
                    actionLabel = "Open All Outliers",
                    onAction = onOpenAllOutliers,
                )
            }
        } else {
            items(
                items = state.homeVideos,
                key = { it.videoId },
                contentType = { "video_card" },
            ) { video ->
                VideoCard(
                    video = video,
                    channel = state.channelsById[video.channelId],
                    isBookmarked = savedIds.contains(video.videoId),
                    onClick = { onVideoClick(video) },
                )
            }
        }
    }
}
