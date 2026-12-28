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
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.model.VideoRecord
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.ExpressivePressCard
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.OutlierScorePill
import com.outube.companion.ui.components.PageHeader

@Composable
fun EarlyBreakoutsScreen(
    state: RadarUiState,
    onVideoClick: (VideoRecord) -> Unit,
    onPickFromDrive: () -> Unit,
) {
    val nowMs = remember { System.currentTimeMillis() }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(key = "header") {
            PageHeader(
                title = "Early Breakouts",
                subtitle = "Recent uploads (< 72h) outpacing typical early velocity by ≥ 1.5x.",
                countBadge = if (state.snapshot != null) "${state.earlyBreakoutVideos.size} breakouts" else "No DB",
            )
        }

        if (state.snapshot == null) {
            item(key = "no-db") {
                Spacer(Modifier.height(12.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        if (state.earlyBreakoutVideos.isEmpty()) {
            item(key = "empty") {
                EmptyStateCard(
                    title = "No early breakouts flagged",
                    body = "Sync recent uploads on the desktop app and reload your linked Google Drive database.",
                )
            }
        } else {
            items(
                items = state.earlyBreakoutVideos,
                key = { it.videoId },
            ) { video ->
                ExpressivePressCard(onClick = { onVideoClick(video) }) {
                    Surface(
                        modifier = Modifier.fillMaxWidth(),
                        shape = MaterialTheme.shapes.large,
                        color = MaterialTheme.colorScheme.surfaceContainer,
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.tertiary.copy(alpha = 0.28f)),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(14.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(
                                    text = video.title,
                                    style = MaterialTheme.typography.titleMedium,
                                    color = MaterialTheme.colorScheme.onSurface,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = "${video.channelTitle} · ${Formatters.formatAge(video.publishedAt, nowMs)} ago · ${Formatters.formatCompactCount(video.views)} views",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Column(
                                horizontalAlignment = Alignment.End,
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                OutlierScorePill(score = video.outlierScore)
                                Text(
                                    text = Formatters.formatVph(video.vph),
                                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                                    color = MaterialTheme.colorScheme.tertiary,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
