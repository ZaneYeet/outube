package com.outube.companion.ui.screens

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.data.UrlSecurity
import com.outube.companion.model.AiAnalysisRecord
import com.outube.companion.model.ChannelRecord
import com.outube.companion.model.VideoRecord
import com.outube.companion.model.VideoSnapshotPoint
import com.outube.companion.ui.components.AppIcons
import com.outube.companion.ui.components.GrowthCurveChart
import com.outube.companion.ui.components.MetricChip
import com.outube.companion.ui.components.OutlierScorePill
import com.outube.companion.ui.components.VideoThumbnailBox
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun VideoDetailSheet(
    video: VideoRecord,
    channel: ChannelRecord?,
    snapshots: List<VideoSnapshotPoint>,
    analyses: List<AiAnalysisRecord>,
    isBookmarked: Boolean,
    onViewChannelVideos: (channelId: String, title: String) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val engagementText = video.engagementRate?.let {
        String.format(Locale.US, "%.2f%%", it * 100.0)
    } ?: "—"

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surfaceContainer,
        shape = MaterialTheme.shapes.extraLarge,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 30.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(16f / 9f)
                    .clip(RoundedCornerShape(18.dp)),
            ) {
                VideoThumbnailBox(
                    thumbnailUrl = video.thumbnailUrl,
                    modifier = Modifier.fillMaxSize(),
                )
                OutlierScorePill(
                    score = video.outlierScore,
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .padding(10.dp),
                )
            }

            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    text = video.title,
                    style = MaterialTheme.typography.titleLarge,
                    color = MaterialTheme.colorScheme.onSurface,
                )
                Text(
                    text = buildString {
                        append(video.channelTitle)
                        if (isBookmarked) append(" · ★ Bookmarked")
                        append(" · ${video.language.uppercase(Locale.US)}")
                        if (video.isShort) append(" · Short")
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = {
                        val safeUrl = UrlSecurity.sanitizeYouTubeWatchUrl(video.url, video.videoId)
                        if (safeUrl != null) {
                            try {
                                val intent = Intent(Intent.ACTION_VIEW, Uri.parse(safeUrl)).apply {
                                    addCategory(Intent.CATEGORY_BROWSABLE)
                                }
                                context.startActivity(intent)
                            } catch (_: Exception) {}
                        }
                    },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(AppIcons.OpenExternal, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Open on YouTube")
                }
                OutlinedButton(
                    onClick = {
                        onDismiss()
                        onViewChannelVideos(video.channelId, video.channelTitle)
                    },
                    shape = CircleShape,
                ) {
                    Text("Channel")
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                MetricChip(
                    label = "Views",
                    value = Formatters.formatCompactCount(video.views),
                    modifier = Modifier.weight(1f),
                )
                MetricChip(
                    label = "VPH",
                    value = Formatters.formatVph(video.vph),
                    modifier = Modifier.weight(1f),
                )
                MetricChip(
                    label = "Engage",
                    value = engagementText,
                    modifier = Modifier.weight(1f),
                )
            }

            if (channel != null) {
                val baseline = if (video.isShort) channel.medianShortViews else channel.medianLongViews
                Text(
                    text = "Channel ${if (video.isShort) "Short" else "Long-form"} baseline: ${Formatters.formatCompactCount(baseline.toLong())} views · Duration: ${Formatters.formatDuration(video.durationSec)} · Published: ${Formatters.formatDateShort(video.publishedAt)}",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }

            GrowthCurveChart(
                snapshots = snapshots,
                currentViews = video.views,
            )

            if (video.tags.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("Tags", style = MaterialTheme.typography.labelLarge)
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        video.tags.take(12).forEach { tag ->
                            AssistChip(
                                onClick = {},
                                label = { Text(tag, style = MaterialTheme.typography.labelSmall) },
                                shape = CircleShape,
                            )
                        }
                    }
                }
            }

            if (analyses.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "Cached Insights (Read-Only)",
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.primary,
                    )
                    analyses.forEach { a ->
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = MaterialTheme.shapes.medium,
                            color = MaterialTheme.colorScheme.surfaceContainerLow,
                        ) {
                            Column(
                                modifier = Modifier.padding(12.dp),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(
                                    text = "${a.displayType} · ${a.model}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.primary,
                                )
                                Text(
                                    text = a.outputMd,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurface,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
