package com.outube.companion.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.model.VideoRecord
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.ChannelAvatarInitial
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.MetricChip
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.PageHeader
import com.outube.companion.ui.components.VideoCard

@Composable
fun MyChannelScreen(
    state: RadarUiState,
    onVideoClick: (VideoRecord) -> Unit,
    onPickFromDrive: () -> Unit,
) {
    val myCh = state.myChannel
    val savedIds = state.snapshot?.savedVideoIds ?: emptySet()

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "header") {
            PageHeader(
                title = "My Channel",
                subtitle = "Your channel baselines and outlier performance (read-only).",
                countBadge = if (myCh != null) "${state.myChannelVideos.size} videos" else "Not set",
            )
        }

        if (state.snapshot == null) {
            item(key = "no-db") {
                Spacer(Modifier.height(12.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        if (myCh == null) {
            item(key = "empty") {
                EmptyStateCard(
                    title = "No personal channel connected",
                    body = "Set your channel inside the desktop app's My Channel page, then reload your Google Drive database.",
                )
            }
            return@LazyColumn
        }

        item(key = "summary") {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = MaterialTheme.shapes.large,
                color = MaterialTheme.colorScheme.surfaceContainer,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.28f)),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        ChannelAvatarInitial(title = myCh.title, sizeDp = 48)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = myCh.title,
                                style = MaterialTheme.typography.titleLarge,
                                color = MaterialTheme.colorScheme.onSurface,
                            )
                            Text(
                                text = buildString {
                                    if (myCh.handle.isNotBlank()) append(myCh.handle)
                                    if (myCh.subscriberCount != null) {
                                        if (isNotEmpty()) append(" · ")
                                        append("${Formatters.formatCompactCount(myCh.subscriberCount)} subs")
                                    }
                                },
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        MetricChip(
                            label = "Long Median",
                            value = Formatters.formatCompactCount(myCh.medianLongViews.toLong()),
                            modifier = Modifier.weight(1f),
                        )
                        MetricChip(
                            label = "Short Median",
                            value = Formatters.formatCompactCount(myCh.medianShortViews.toLong()),
                            modifier = Modifier.weight(1f),
                        )
                        MetricChip(
                            label = "Early VPH",
                            value = Formatters.formatVph(myCh.earlyVphMedian),
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
        }

        items(
            items = state.myChannelVideos,
            key = { it.videoId },
        ) { video ->
            VideoCard(
                video = video,
                channel = myCh,
                isBookmarked = savedIds.contains(video.videoId),
                onClick = { onVideoClick(video) },
            )
        }
    }
}
