package com.outube.companion.ui.screens

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AssistChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.ChannelAvatarInitial
import com.outube.companion.ui.components.ExpressivePressCard
import com.outube.companion.ui.components.MetricChip
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.PageHeader
import java.util.Locale

/**
 * Read-only replacement for the desktop Cleanup & Channels page.
 * Shows language distribution, summary counts, and browsable tracked channels
 * with zero destructive actions (no delete, prune, or vacuum).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ChannelsLibraryScreen(
    state: RadarUiState,
    onChannelClick: (channelId: String, title: String) -> Unit,
    onLanguageClick: (String) -> Unit,
    onPickFromDrive: () -> Unit,
) {
    val snapshot = state.snapshot

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(key = "header") {
            PageHeader(
                title = "Channels & Library",
                subtitle = "Read-only overview of tracked channels, formats, and languages.",
                countBadge = if (snapshot != null) "${snapshot.meta.totalChannels} ch · ${snapshot.meta.totalVideos} vids" else "No DB",
            )
        }

        if (snapshot == null) {
            item(key = "no-db") {
                Spacer(Modifier.height(12.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        item(key = "metrics-row") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                MetricChip(
                    label = "Long-form",
                    value = Formatters.formatCompactCount(snapshot.meta.totalLongForm.toLong()),
                    modifier = Modifier.weight(1f),
                )
                MetricChip(
                    label = "Shorts",
                    value = Formatters.formatCompactCount(snapshot.meta.totalShorts.toLong()),
                    modifier = Modifier.weight(1f),
                )
                MetricChip(
                    label = "Snapshots",
                    value = Formatters.formatCompactCount(snapshot.meta.totalSnapshots.toLong()),
                    modifier = Modifier.weight(1f),
                )
            }
        }

        if (snapshot.meta.languageCounts.isNotEmpty()) {
            item(key = "langs") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "Languages (tap to filter Outliers)",
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.onBackground,
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        snapshot.meta.languageCounts.entries
                            .sortedByDescending { it.value }
                            .forEach { (lang, count) ->
                                AssistChip(
                                    onClick = { onLanguageClick(lang) },
                                    label = { Text("${lang.uppercase(Locale.US)} · $count") },
                                    shape = CircleShape,
                                )
                            }
                    }
                }
            }
        }

        item(key = "ch-heading") {
            Text(
                text = "Tracked Channels",
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onBackground,
            )
        }

        items(
            items = snapshot.channels,
            key = { it.channelId },
        ) { ch ->
            val vidCount = state.videoCountsByChannel[ch.channelId] ?: 0
            val isFav = snapshot.favoriteChannelIds.contains(ch.channelId)
            ExpressivePressCard(onClick = { onChannelClick(ch.channelId, ch.title) }) {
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
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        ChannelAvatarInitial(title = ch.title, sizeDp = 38)
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = if (isFav) "★ ${ch.title}" else ch.title,
                                style = MaterialTheme.typography.titleMedium,
                                color = MaterialTheme.colorScheme.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = buildString {
                                    append("$vidCount videos")
                                    if (ch.subscriberCount != null) {
                                        append(" · ${Formatters.formatCompactCount(ch.subscriberCount)} subs")
                                    }
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Text(
                            text = Formatters.formatCompactCount(ch.medianLongViews.toLong()),
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
            }
        }
    }
}
