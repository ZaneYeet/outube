package com.outube.companion.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.outube.companion.data.Formatters
import com.outube.companion.model.VideoRecord
import com.outube.companion.model.WordAnalysisReport
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.AppIcons
import com.outube.companion.ui.components.EmptyStateCard
import com.outube.companion.ui.components.ExpressivePressCard
import com.outube.companion.ui.components.NoDatabaseLinkedCard
import com.outube.companion.ui.components.OutlierScorePill
import com.outube.companion.ui.components.PageHeader
import com.outube.companion.ui.components.VideoThumbnailBox
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToLong

private val COMPARE_COLORS = listOf(
    Color(0xFFF97316), // orange
    Color(0xFF38BDF8), // sky
    Color(0xFF22C55E), // green
    Color(0xFFA855F7), // purple
    Color(0xFFF43F5E), // rose
    Color(0xFFEAB308), // amber
    Color(0xFF14B8A6), // teal
    Color(0xFF6366F1), // indigo
)

private fun compareColor(idx: Int): Color = COMPARE_COLORS[idx % COMPARE_COLORS.size]

@Composable
private fun verdictFor(report: WordAnalysisReport): Pair<String, Color> = when {
    report.matchCount == 0 -> "No matches" to MaterialTheme.colorScheme.onSurfaceVariant
    report.avgOutlierScore >= 3.0 -> "Strong Outlier" to Color(0xFF22C55E)
    report.avgOutlierScore >= 1.5 -> "Above Baseline" to MaterialTheme.colorScheme.primary
    report.avgOutlierScore >= 1.0 -> "Near Baseline" to MaterialTheme.colorScheme.onSurface
    else -> "Below Baseline" to Color(0xFFF87171)
}

@Composable
fun WordAnalyzerScreen(
    state: RadarUiState,
    onInputChange: (String) -> Unit,
    onAnalyze: () -> Unit,
    onAddToComparison: () -> Unit,
    onRemoveComparison: (Int) -> Unit,
    onClearComparisons: () -> Unit,
    onVideoClick: (VideoRecord) -> Unit,
    onPickFromDrive: () -> Unit,
) {
    val query = state.wordAnalyzerQuery.trim()
    val report = state.wordAnalyzerReport
    val hasQuery = query.isNotEmpty()
    val (verdict, verdictColor) = verdictFor(report)

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "header") {
            PageHeader(
                title = "Word Analyzer",
                subtitle = "Test any word locally against your database — and compare unlimited words side by side.",
                countBadge = if (state.snapshot != null) {
                    if (state.wordComparisons.isNotEmpty()) "${state.wordComparisons.size} compared" else "Exact"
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

        // Note banner matching desktop
        item(key = "note-banner") {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(14.dp),
                color = MaterialTheme.colorScheme.primary.copy(alpha = 0.10f),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.30f)),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.Top,
                ) {
                    Text(
                        text = "Note:",
                        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                        color = MaterialTheme.colorScheme.primary,
                    )
                    Text(
                        text = "Keep queries simple (1–4 words). Always uses exact whole-word matching on titles only (no fuzzy search). Supports -exclude, \"exact phrase\", and OR.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }

        // Input + Actions
        item(key = "input-bar") {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = state.wordAnalyzerInput,
                    onValueChange = onInputChange,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    shape = RoundedCornerShape(16.dp),
                    placeholder = { Text("e.g. secret, 100 days, challenge OR survival -shorts") },
                    leadingIcon = {
                        Icon(
                            imageVector = AppIcons.Search,
                            contentDescription = null,
                            modifier = Modifier.size(18.dp),
                        )
                    },
                    trailingIcon = {
                        if (state.wordAnalyzerInput.isNotEmpty()) {
                            IconButton(onClick = { onInputChange("") }) {
                                Icon(
                                    imageVector = AppIcons.Close,
                                    contentDescription = "Clear query",
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = { onAnalyze() }),
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(
                        onClick = onAnalyze,
                        shape = CircleShape,
                        modifier = Modifier.weight(1f),
                    ) {
                        Text("Analyze")
                    }
                    OutlinedButton(
                        onClick = onAddToComparison,
                        shape = CircleShape,
                        modifier = Modifier.weight(1.3f),
                    ) {
                        Text("+ Add to Comparison", maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }

        // Unlimited Word Comparison section
        if (state.wordComparisons.isNotEmpty()) {
            item(key = "comparison-section") {
                WordComparisonSection(
                    items = state.wordComparisons,
                    onRemove = onRemoveComparison,
                    onClearAll = onClearComparisons,
                )
            }
        }

        // Single-word results
        if (!hasQuery) {
            item(key = "empty-prompt") {
                EmptyStateCard(
                    title = "Test a word or short phrase",
                    body = "Enter a word like \"secret\", \"100 days\", or \"challenge\", tap Analyze, or tap \"+ Add to Comparison\" to chart unlimited words side by side.",
                )
            }
        } else if (report.matchCount == 0) {
            item(key = "no-matches") {
                EmptyStateCard(
                    title = "No matching videos",
                    body = "No video titles matched \"$query\" with exact whole-word matching. Try fewer words or check spelling.",
                )
            }
        } else {
            item(key = "metrics-grid") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AnalyzerMetricCard(
                            label = "Avg Outlier",
                            value = String.format(Locale.US, "%.2fx", report.avgOutlierScore),
                            valueColor = verdictColor,
                            modifier = Modifier.weight(1f),
                        )
                        AnalyzerMetricCard(
                            label = "Median Outlier",
                            value = String.format(Locale.US, "%.2fx", report.medianOutlierScore),
                            valueColor = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.weight(1f),
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AnalyzerMetricCard(
                            label = "Hit Rate (≥ 3.0x)",
                            value = String.format(Locale.US, "%.0f%%", report.highSignalPct),
                            valueColor = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.weight(1f),
                        )
                        AnalyzerMetricCard(
                            label = "Matching Videos",
                            value = report.matchCount.toString(),
                            valueColor = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.weight(1f),
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AnalyzerMetricCard(
                            label = "Total Views",
                            value = Formatters.formatCompactCount(report.totalViews),
                            valueColor = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.weight(1f),
                        )
                        AnalyzerMetricCard(
                            label = "Signal Verdict",
                            value = verdict,
                            valueColor = verdictColor,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }

            item(key = "top-videos-header") {
                Text(
                    text = "Top Matching Videos (showing ${report.topVideos.size} of ${report.matchCount})",
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = MaterialTheme.colorScheme.onBackground,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }

            items(
                items = report.topVideos,
                key = { "wa-${it.videoId}" },
            ) { video ->
                WordAnalyzerVideoRow(video = video, onClick = { onVideoClick(video) })
            }
        }
    }
}

@Composable
private fun AnalyzerMetricCard(
    label: String,
    value: String,
    valueColor: Color,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(14.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = value,
                style = MaterialTheme.typography.titleMedium.copy(
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                ),
                color = valueColor,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun WordAnalyzerVideoRow(
    video: VideoRecord,
    onClick: () -> Unit,
) {
    ExpressivePressCard(onClick = onClick) {
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(14.dp),
            color = MaterialTheme.colorScheme.surfaceContainer,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(10.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .width(108.dp)
                        .aspectRatio(16f / 9f)
                        .clip(RoundedCornerShape(10.dp)),
                ) {
                    VideoThumbnailBox(
                        thumbnailUrl = video.thumbnailUrl,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(3.dp),
                ) {
                    Text(
                        text = video.title,
                        style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.Medium),
                        color = MaterialTheme.colorScheme.onSurface,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "${video.channelTitle} · ${Formatters.formatCompactCount(video.views)} views",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                OutlierScorePill(score = video.outlierScore)
            }
        }
    }
}

private data class ChartBarRow(
    val rank: Int,
    val label: String,
    val ratio: Float,
    val readout: String,
    val delta: String?,
    val color: Color,
)

private fun buildSortedBars(
    entries: List<Triple<Double, String, Pair<Float, Pair<String, Color>>>>,
    fmtDelta: (Double) -> String,
): List<ChartBarRow> {
    val sorted = entries.sortedByDescending { it.first }
    val top = sorted.firstOrNull()?.first ?: 0.0
    return sorted.mapIndexed { index, (value, label, rest) ->
        val (ratio, readoutAndColor) = rest
        val delta = if (index == 0) {
            null
        } else {
            val diff = value - top
            if (abs(diff) > 1e-6) fmtDelta(diff) else "tied"
        }
        ChartBarRow(
            rank = index + 1,
            label = label,
            ratio = ratio.coerceIn(0f, 1f),
            readout = readoutAndColor.first,
            delta = delta,
            color = readoutAndColor.second,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun WordComparisonSection(
    items: List<WordAnalysisReport>,
    onRemove: (Int) -> Unit,
    onClearAll: () -> Unit,
) {
    // Rank overall winners: avg desc -> median desc -> hit rate desc -> views desc -> count desc
    val ranked = items.mapIndexed { origIdx, report -> origIdx to report }
        .sortedWith(
            compareByDescending<Pair<Int, WordAnalysisReport>> { it.second.avgOutlierScore }
                .thenByDescending { it.second.medianOutlierScore }
                .thenByDescending { it.second.highSignalPct }
                .thenByDescending { it.second.totalViews }
                .thenByDescending { it.second.matchCount }
        )

    val maxAvg = items.maxOfOrNull { it.avgOutlierScore }?.coerceAtLeast(0.01) ?: 0.01
    val maxMedian = items.maxOfOrNull { it.medianOutlierScore }?.coerceAtLeast(0.01) ?: 0.01
    val maxHit = items.maxOfOrNull { it.highSignalPct } ?: 0.0
    val maxMatches = items.maxOfOrNull { it.matchCount }?.coerceAtLeast(1) ?: 1
    val maxViews = items.maxOfOrNull { it.totalViews }?.coerceAtLeast(1L) ?: 1L

    val fmtMultDelta: (Double) -> String = { d -> String.format(Locale.US, "%+.2fx", d) }
    val fmtPctDelta: (Double) -> String = { d -> String.format(Locale.US, "%+.1f%%", d) }
    val fmtCountDelta: (Double) -> String = { d -> String.format(Locale.US, "%+.0f", d) }
    val fmtViewsDelta: (Double) -> String = { d ->
        if (d < 0.0) "-${Formatters.formatCompactCount((-d).roundToLong())}"
        else "+${Formatters.formatCompactCount(d.roundToLong())}"
    }

    val avgBars = buildSortedBars(
        items.mapIndexed { i, r ->
            Triple(
                r.avgOutlierScore,
                r.query,
                (r.avgOutlierScore / maxAvg).toFloat() to (String.format(Locale.US, "%.2fx", r.avgOutlierScore) to compareColor(i))
            )
        },
        fmtMultDelta,
    )
    val medianBars = buildSortedBars(
        items.mapIndexed { i, r ->
            Triple(
                r.medianOutlierScore,
                r.query,
                (r.medianOutlierScore / maxMedian).toFloat() to (String.format(Locale.US, "%.2fx", r.medianOutlierScore) to compareColor(i))
            )
        },
        fmtMultDelta,
    )
    val hitBars = buildSortedBars(
        items.mapIndexed { i, r ->
            Triple(
                r.highSignalPct,
                r.query,
                (if (maxHit > 0.0) (r.highSignalPct / 100.0).toFloat() else 0f) to (String.format(Locale.US, "%.1f%%", r.highSignalPct) to compareColor(i))
            )
        },
        fmtPctDelta,
    )
    val matchBars = buildSortedBars(
        items.mapIndexed { i, r ->
            Triple(
                r.matchCount.toDouble(),
                r.query,
                (r.matchCount.toFloat() / maxMatches.toFloat()) to (r.matchCount.toString() to compareColor(i))
            )
        },
        fmtCountDelta,
    )
    val viewBars = buildSortedBars(
        items.mapIndexed { i, r ->
            Triple(
                r.totalViews.toDouble(),
                r.query,
                (r.totalViews.toFloat() / maxViews.toFloat()) to (Formatters.formatCompactCount(r.totalViews) to compareColor(i))
            )
        },
        fmtViewsDelta,
    )

    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.35f)),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // Header + Clear All
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Word Comparison (${items.size} words)",
                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    Text(
                        text = "Ranked by winner · unlimited words",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                OutlinedButton(
                    onClick = onClearAll,
                    shape = CircleShape,
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                ) {
                    Text("Clear All", style = MaterialTheme.typography.labelSmall)
                }
            }

            // Ranked chips with remove button
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                ranked.forEachIndexed { rank, (origIdx, report) ->
                    val color = compareColor(origIdx)
                    val isWinner = rank == 0 && ranked.size > 1
                    Surface(
                        shape = CircleShape,
                        color = MaterialTheme.colorScheme.surfaceContainerHigh,
                        border = BorderStroke(1.dp, if (isWinner) MaterialTheme.colorScheme.primary else color),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "#${rank + 1}",
                                style = MaterialTheme.typography.labelSmall.copy(
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold,
                                ),
                                color = if (isWinner) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Box(
                                modifier = Modifier
                                    .size(8.dp)
                                    .clip(CircleShape)
                                    .background(color),
                            )
                            Text(
                                text = report.query,
                                style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
                                color = MaterialTheme.colorScheme.onSurface,
                            )
                            Text(
                                text = "×",
                                style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.clickable { onRemove(origIdx) },
                            )
                        }
                    }
                }
            }

            // 5 independently sorted bar chart cards
            BarChartCard(title = "Average Outlier Score", bars = avgBars)
            BarChartCard(title = "Median Outlier Score", bars = medianBars)
            BarChartCard(title = "Hit Rate (% ≥ 3.0x)", bars = hitBars)
            BarChartCard(title = "Matching Videos", bars = matchBars)
            BarChartCard(title = "Total Views", bars = viewBars)

            // Compact summary leaderboard
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                ranked.forEachIndexed { rank, (origIdx, r) ->
                    val color = compareColor(origIdx)
                    val (vLabel, vColor) = verdictFor(r)
                    val isWinner = rank == 0 && ranked.size > 1
                    Surface(
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(10.dp),
                        color = MaterialTheme.colorScheme.surfaceContainerHigh,
                        border = BorderStroke(
                            1.dp,
                            if (isWinner) MaterialTheme.colorScheme.primary.copy(alpha = 0.45f)
                            else MaterialTheme.colorScheme.outlineVariant,
                        ),
                    ) {
                        Column(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                            verticalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            Row(
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "#${rank + 1}",
                                    style = MaterialTheme.typography.labelSmall.copy(
                                        fontFamily = FontFamily.Monospace,
                                        fontWeight = FontWeight.Bold,
                                    ),
                                    color = if (isWinner) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                Box(
                                    modifier = Modifier
                                        .size(8.dp)
                                        .clip(CircleShape)
                                        .background(color),
                                )
                                Text(
                                    text = r.query,
                                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                                    color = MaterialTheme.colorScheme.onSurface,
                                    modifier = Modifier.weight(1f),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (isWinner) {
                                    Surface(
                                        shape = CircleShape,
                                        color = MaterialTheme.colorScheme.primary.copy(alpha = 0.18f),
                                    ) {
                                        Text(
                                            text = "WINNER",
                                            style = MaterialTheme.typography.labelSmall.copy(
                                                fontSize = 9.sp,
                                                fontWeight = FontWeight.Bold,
                                            ),
                                            color = MaterialTheme.colorScheme.primary,
                                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                                        )
                                    }
                                }
                                Text(
                                    text = vLabel,
                                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                                    color = vColor,
                                )
                            }
                            Text(
                                text = String.format(
                                    Locale.US,
                                    "Avg %.2fx · Med %.2fx · Hit %.1f%% · %d vids · %s views",
                                    r.avgOutlierScore,
                                    r.medianOutlierScore,
                                    r.highSignalPct,
                                    r.matchCount,
                                    Formatters.formatCompactCount(r.totalViews),
                                ),
                                style = MaterialTheme.typography.labelSmall.copy(
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 10.5.sp,
                                ),
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun BarChartCard(
    title: String,
    bars: List<ChartBarRow>,
) {
    val showRank = bars.size > 1
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(14.dp),
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                    color = MaterialTheme.colorScheme.onSurface,
                )
                if (showRank) {
                    Text(
                        text = "winner first",
                        style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            bars.forEach { bar ->
                val isTop = showRank && bar.rank == 1
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            modifier = Modifier.weight(1f),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (showRank) {
                                Text(
                                    text = "#${bar.rank}",
                                    style = MaterialTheme.typography.labelSmall.copy(
                                        fontSize = 10.sp,
                                        fontFamily = FontFamily.Monospace,
                                        fontWeight = FontWeight.Bold,
                                    ),
                                    color = if (isTop) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            Text(
                                text = bar.label,
                                style = MaterialTheme.typography.labelSmall.copy(
                                    fontWeight = if (isTop) FontWeight.SemiBold else FontWeight.Normal,
                                ),
                                color = if (isTop) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Spacer(Modifier.width(8.dp))
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = bar.readout,
                                style = MaterialTheme.typography.labelSmall.copy(
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = if (isTop) FontWeight.Bold else FontWeight.Medium,
                                ),
                                color = if (isTop) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                            )
                            if (bar.delta != null) {
                                Text(
                                    text = bar.delta,
                                    style = MaterialTheme.typography.labelSmall.copy(
                                        fontSize = 10.sp,
                                        fontFamily = FontFamily.Monospace,
                                    ),
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }

                    // Horizontal progress bar
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(8.dp)
                            .clip(CircleShape)
                            .background(MaterialTheme.colorScheme.surfaceContainerHighest),
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth(bar.ratio.coerceIn(0f, 1f))
                                .height(8.dp)
                                .clip(CircleShape)
                                .background(bar.color),
                        )
                    }
                }
            }
        }
    }
}
