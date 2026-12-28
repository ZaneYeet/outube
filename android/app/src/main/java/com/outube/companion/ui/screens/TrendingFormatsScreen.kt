package com.outube.companion.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.model.FormatCluster
import com.outube.companion.model.VideoRecord
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.ExpressivePressCard
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.OutlierScorePill
import com.outube.companion.ui.components.PageHeader
import com.outube.companion.ui.components.VideoThumbnailBox
import java.util.Locale

@Composable
fun TrendingFormatsScreen(
    state: RadarUiState,
    onVideoClick: (VideoRecord) -> Unit,
    onPickFromDrive: () -> Unit,
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "header") {
            PageHeader(
                title = "Trending Formats",
                subtitle = "Local title pattern clusters and saved format collections from your DB.",
                countBadge = if (state.snapshot != null) {
                    "${state.localFormatClusters.size} local · ${state.importedFormatClusters.size} saved"
                } else {
                    "No DB"
                },
            )
        }

        if (state.snapshot == null) {
            item(key = "no-db") {
                Spacer(Modifier.height(12.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        if (state.importedFormatClusters.isEmpty() && state.localFormatClusters.isEmpty()) {
            item(key = "empty") {
                EmptyStateCard(
                    title = "No recurring formats detected yet",
                    body = "Once your desktop database contains more outlier videos, repeating title formats will automatically cluster here.",
                )
            }
            return@LazyColumn
        }

        if (state.importedFormatClusters.isNotEmpty()) {
            item(key = "section-saved") {
                Text(
                    text = "Saved Format Collections (from DB)",
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
            }
            items(
                items = state.importedFormatClusters,
                key = { "db-${it.label}" },
            ) { cluster ->
                FormatClusterCard(cluster = cluster, onVideoClick = onVideoClick)
            }
        }

        if (state.localFormatClusters.isNotEmpty()) {
            item(key = "section-local") {
                Text(
                    text = "Local Pattern Clusters (zero AI)",
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.onBackground,
                )
            }
            items(
                items = state.localFormatClusters,
                key = { "local-${it.label}" },
            ) { cluster ->
                FormatClusterCard(cluster = cluster, onVideoClick = onVideoClick)
            }
        }
    }
}

@Composable
private fun FormatClusterCard(
    cluster: FormatCluster,
    onVideoClick: (VideoRecord) -> Unit,
) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = BorderStroke(
            width = 1.dp,
            color = if (cluster.isFromDb) {
                MaterialTheme.colorScheme.primary.copy(alpha = 0.35f)
            } else {
                MaterialTheme.colorScheme.outlineVariant
            },
        ),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Column(
                modifier = Modifier.padding(horizontal = 14.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = cluster.label,
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.weight(1f),
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.width(8.dp))
                    Surface(
                        shape = CircleShape,
                        color = MaterialTheme.colorScheme.primaryContainer,
                        contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                    ) {
                        Text(
                            text = String.format(
                                Locale.US,
                                "%.1fx avg",
                                cluster.avgOutlierScore,
                            ),
                            style = MaterialTheme.typography.labelSmall,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                        )
                    }
                }
                Text(
                    text = "${cluster.matchCount} videos · ${Formatters.formatCompactCount(cluster.totalViews)} total views",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (cluster.description.isNotBlank()) {
                    Text(
                        text = cluster.description,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            if (cluster.sampleVideos.isNotEmpty()) {
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 14.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(
                        items = cluster.sampleVideos,
                        key = { "${cluster.label}-${it.videoId}" },
                    ) { video ->
                        ExpressivePressCard(onClick = { onVideoClick(video) }) {
                            Column(
                                modifier = Modifier.width(196.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .aspectRatio(16f / 9f)
                                        .clip(RoundedCornerShape(14.dp)),
                                ) {
                                    VideoThumbnailBox(
                                        thumbnailUrl = video.thumbnailUrl,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                    OutlierScorePill(
                                        score = video.outlierScore,
                                        modifier = Modifier
                                            .align(Alignment.TopStart)
                                            .padding(6.dp),
                                    )
                                }
                                Text(
                                    text = video.title,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurface,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = video.channelTitle,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
