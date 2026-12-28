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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.RangeSlider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlin.math.ln
import kotlin.math.exp
import kotlin.math.roundToInt
import com.outube.companion.model.AgeFilter
import com.outube.companion.model.DurationFilter
import com.outube.companion.model.FeedFilter
import com.outube.companion.model.FormatFilter
import com.outube.companion.model.SortField
import com.outube.companion.model.VideoRecord
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.AppIcons
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.PageHeader
import com.outube.companion.ui.components.VideoCard
import java.util.Locale

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun OutliersScreen(
    state: RadarUiState,
    onQueryChange: (String) -> Unit,
    onFormatChange: (FormatFilter) -> Unit,
    onClearChannelFilter: () -> Unit,
    onOpenFilters: () -> Unit,
    onDismissFilters: () -> Unit,
    onUpdateFilter: ((FeedFilter) -> FeedFilter) -> Unit,
    onResetFilters: () -> Unit,
    onVideoClick: (VideoRecord) -> Unit,
    onPickFromDrive: () -> Unit,
) {
    val snapshot = state.snapshot
    val highSignalCount = remember(state.filteredVideos) {
        state.filteredVideos.count { it.outlierScore >= 3.0 }
    }
    val savedIds = snapshot?.savedVideoIds ?: emptySet()

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "header") {
            PageHeader(
                title = state.filter.channelFilterTitle ?: "Outliers",
                subtitle = "Discover videos outperforming their channel median",
                countBadge = if (snapshot != null) {
                    "${state.filteredVideos.size} · $highSignalCount ≥3x"
                } else {
                    "No DB"
                },
            )
        }

        if (snapshot == null) {
            item(key = "no-db") {
                Spacer(Modifier.height(12.dp))
                NoDatabaseLinkedCard(onPickFromDrive = onPickFromDrive)
            }
            return@LazyColumn
        }

        item(key = "search-row") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = state.filter.query,
                    onValueChange = onQueryChange,
                    modifier = Modifier.weight(1f),
                    placeholder = { Text("Search titles or channels…") },
                    singleLine = true,
                    shape = CircleShape,
                    leadingIcon = {
                        Icon(
                            imageVector = AppIcons.Search,
                            contentDescription = null,
                            modifier = Modifier.size(18.dp),
                        )
                    },
                    trailingIcon = {
                        if (state.filter.query.isNotEmpty()) {
                            IconButton(onClick = { onQueryChange("") }) {
                                Icon(
                                    imageVector = AppIcons.Close,
                                    contentDescription = "Clear search",
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }
                    },
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                        unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                        focusedBorderColor = MaterialTheme.colorScheme.primary,
                        unfocusedBorderColor = MaterialTheme.colorScheme.outlineVariant,
                    ),
                )
                OutlinedButton(
                    onClick = onOpenFilters,
                    shape = CircleShape,
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 12.dp),
                ) {
                    Icon(
                        imageVector = AppIcons.Filter,
                        contentDescription = "Filters",
                        modifier = Modifier.size(16.dp),
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(if (state.filter.hasActiveFilters()) "Filters*" else "Filters")
                }
            }
        }

        item(key = "quick-chips") {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                FormatFilter.entries.forEach { fmt ->
                    FilterChip(
                        selected = state.filter.format == fmt,
                        onClick = { onFormatChange(fmt) },
                        label = { Text(fmt.label) },
                        shape = CircleShape,
                    )
                }
                if (state.filter.channelFilterId != null) {
                    InputChip(
                        selected = true,
                        onClick = onClearChannelFilter,
                        label = { Text("${state.filter.channelFilterTitle ?: "Channel"} ×") },
                        shape = CircleShape,
                    )
                }
                if (state.filter.languageFilter != null) {
                    InputChip(
                        selected = true,
                        onClick = { onUpdateFilter { it.copy(languageFilter = null) } },
                        label = { Text("${state.filter.languageFilter.uppercase(Locale.US)} ×") },
                        shape = CircleShape,
                    )
                }
            }
        }

        if (state.filteredVideos.isEmpty()) {
            item(key = "empty") {
                EmptyStateCard(
                    title = "No matching outliers",
                    body = "Try clearing your search query or loosening the active filters.",
                    actionLabel = "Reset Filters",
                    onAction = onResetFilters,
                )
            }
        } else {
            items(
                items = state.filteredVideos,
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

    if (state.showFiltersSheet && snapshot != null) {
        FiltersBottomSheet(
            filter = state.filter,
            maxDatasetOutlierScore = state.maxDatasetOutlierScore,
            availableLanguages = snapshot.meta.languageCounts.keys.sorted(),
            onDismiss = onDismissFilters,
            onUpdateFilter = onUpdateFilter,
            onReset = onResetFilters,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun FiltersBottomSheet(
    filter: FeedFilter,
    maxDatasetOutlierScore: Double,
    availableLanguages: List<String>,
    onDismiss: () -> Unit,
    onUpdateFilter: ((FeedFilter) -> FeedFilter) -> Unit,
    onReset: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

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
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Filters & Sort",
                    style = MaterialTheme.typography.titleLarge,
                    color = MaterialTheme.colorScheme.onSurface,
                )
                TextButton(onClick = onReset) {
                    Text("Reset all")
                }
            }

            // Sort field + direction
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Sort by", style = MaterialTheme.typography.labelLarge)
                    TextButton(onClick = { onUpdateFilter { it.copy(sortAsc = !it.sortAsc) } }) {
                        Text(if (filter.sortAsc) "Ascending ↑" else "Descending ↓")
                    }
                }
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    SortField.entries.forEach { field ->
                        FilterChip(
                            selected = filter.sort == field,
                            onClick = { onUpdateFilter { it.copy(sort = field) } },
                            label = { Text(field.label) },
                            shape = CircleShape,
                        )
                    }
                }
            }

            // Outlier score range — log-scaled & UNCAPPED above 500x!
            val sliderCeiling = maxDatasetOutlierScore.coerceAtLeast(1000.0)
            val logMax = ln(sliderCeiling)
            val minNorm = (ln(filter.minOutlierScore.coerceIn(1.0, sliderCeiling)) / logMax).toFloat().coerceIn(0f, 1f)
            val maxNorm = if (filter.maxOutlierScore == null) {
                1f
            } else {
                (ln(filter.maxOutlierScore.coerceIn(1.0, sliderCeiling)) / logMax).toFloat().coerceIn(minNorm, 1f)
            }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text("Outlier Score", style = MaterialTheme.typography.labelLarge)
                    Text(
                        text = buildString {
                            append(formatOutlierVal(filter.minOutlierScore))
                            append(" – ")
                            if (filter.maxOutlierScore == null) {
                                append("No limit (∞)")
                            } else {
                                append(formatOutlierVal(filter.maxOutlierScore))
                            }
                        },
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
                RangeSlider(
                    value = minNorm..maxNorm,
                    onValueChange = { range ->
                        val nextMin = if (range.start <= 0.01f) {
                            1.0
                        } else {
                            roundOutlierNice(exp(range.start.toDouble() * logMax))
                        }
                        val nextMax = if (range.endInclusive >= 0.99f) {
                            null // Uncapped: shows ALL outliers beyond 500x!
                        } else {
                            roundOutlierNice(exp(range.endInclusive.toDouble() * logMax)).coerceAtLeast(nextMin)
                        }
                        onUpdateFilter {
                            it.copy(
                                minOutlierScore = nextMin,
                                maxOutlierScore = nextMax,
                            )
                        }
                    },
                    valueRange = 0f..1f,
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    listOf(
                        1.0 to "All (1x+)",
                        3.0 to "3x+",
                        10.0 to "10x+",
                        50.0 to "50x+",
                        100.0 to "100x+",
                        500.0 to "500x+",
                        1000.0 to "1000x+",
                    ).forEach { (preset, label) ->
                        FilterChip(
                            selected = filter.minOutlierScore == preset && filter.maxOutlierScore == null,
                            onClick = {
                                onUpdateFilter { it.copy(minOutlierScore = preset, maxOutlierScore = null) }
                            },
                            label = { Text(label) },
                            shape = CircleShape,
                        )
                    }
                }
            }

            // Upload Age
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Upload Age", style = MaterialTheme.typography.labelLarge)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    AgeFilter.entries.forEach { age ->
                        FilterChip(
                            selected = filter.age == age,
                            onClick = { onUpdateFilter { it.copy(age = age) } },
                            label = { Text(age.label) },
                            shape = CircleShape,
                        )
                    }
                }
            }

            // Duration buckets
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Duration", style = MaterialTheme.typography.labelLarge)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    DurationFilter.entries.forEach { dur ->
                        FilterChip(
                            selected = filter.duration == dur,
                            onClick = { onUpdateFilter { it.copy(duration = dur) } },
                            label = { Text(dur.label) },
                            shape = CircleShape,
                        )
                    }
                }
            }

            // Language filter
            if (availableLanguages.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Language", style = MaterialTheme.typography.labelLarge)
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        FilterChip(
                            selected = filter.languageFilter == null,
                            onClick = { onUpdateFilter { it.copy(languageFilter = null) } },
                            label = { Text("All") },
                            shape = CircleShape,
                        )
                        availableLanguages.forEach { lang ->
                            FilterChip(
                                selected = filter.languageFilter == lang,
                                onClick = { onUpdateFilter { it.copy(languageFilter = lang) } },
                                label = { Text(lang.uppercase(Locale.US)) },
                                shape = CircleShape,
                            )
                        }
                    }
                }
            }

            Button(
                onClick = onDismiss,
                modifier = Modifier.fillMaxWidth(),
                shape = CircleShape,
            ) {
                Text("Apply Filters")
            }
        }
    }
}

private fun roundOutlierNice(value: Double): Double = when {
    value < 10.0 -> (value * 2.0).roundToInt() / 2.0
    value < 100.0 -> value.roundToInt().toDouble()
    else -> ((value / 10.0).roundToInt() * 10).toDouble()
}

private fun formatOutlierVal(value: Double): String =
    if (value >= 100.0 || value % 1.0 == 0.0) {
        String.format(Locale.US, "%.0fx", value)
    } else {
        String.format(Locale.US, "%.1fx", value)
    }
