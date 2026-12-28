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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.PageHeader
import com.outube.companion.ui.components.VideoThumbnailBox

@Composable
fun ChangesScreen(
    state: RadarUiState,
    onPickFromDrive: () -> Unit,
) {
    val changes = state.snapshot?.titleChanges ?: emptyList()

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(key = "header") {
            PageHeader(
                title = "Title & Thumbnail Changes",
                subtitle = "Before -> After title edits automatically captured across desktop syncs.",
                countBadge = if (state.snapshot != null) "${changes.size} logged" else "No DB",
            )
        }

        if (state.snapshot == null) {
            item(key = "no-db") {
                Spacer(Modifier.height(12.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        if (changes.isEmpty()) {
            item(key = "empty") {
                EmptyStateCard(
                    title = "No title changes recorded yet",
                    body = "Whenever a tracked creator changes a video title between syncs, the Before -> After card appears here.",
                )
            }
        } else {
            items(
                items = changes,
                key = { it.id },
            ) { tc ->
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = MaterialTheme.shapes.large,
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            VideoThumbnailBox(
                                thumbnailUrl = tc.thumbnailUrl,
                                modifier = Modifier
                                    .width(104.dp)
                                    .height(58.dp)
                                    .clip(RoundedCornerShape(10.dp)),
                            )
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(3.dp),
                            ) {
                                Text(
                                    text = tc.channelTitle.ifBlank { "Channel" },
                                    style = MaterialTheme.typography.titleMedium,
                                    color = MaterialTheme.colorScheme.onSurface,
                                )
                                Text(
                                    text = "${Formatters.formatCompactCount(tc.viewsAtChange)} views · ${Formatters.formatDateShort(tc.changedAt)}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = MaterialTheme.colorScheme.surfaceContainerLow,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Column(
                                modifier = Modifier.padding(10.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    text = "Before: ${tc.oldTitle}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                Text(
                                    text = "After: ${tc.newTitle}",
                                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                                    color = MaterialTheme.colorScheme.primary,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
