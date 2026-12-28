package com.outube.companion.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.outube.companion.model.VideoRecord
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.PageHeader
import com.outube.companion.ui.components.VideoCard

@Composable
fun BookmarksScreen(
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
                title = "Bookmarks",
                subtitle = "Outliers saved for later study in your desktop database (read-only).",
                countBadge = if (state.snapshot != null) "${state.bookmarkedVideos.size} saved" else "No DB",
            )
        }

        if (state.snapshot == null) {
            item(key = "no-db") {
                Spacer(Modifier.height(12.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        if (state.bookmarkedVideos.isEmpty()) {
            item(key = "empty") {
                EmptyStateCard(
                    title = "No bookmarked videos",
                    body = "Star videos in the desktop OuTube app, let Google Drive sync, then tap Reload in Database & Display.",
                )
            }
        } else {
            items(
                items = state.bookmarkedVideos,
                key = { it.videoId },
                contentType = { "video_card" },
            ) { video ->
                VideoCard(
                    video = video,
                    channel = state.channelsById[video.channelId],
                    isBookmarked = true,
                    onClick = { onVideoClick(video) },
                )
            }
        }
    }
}
