package com.outube.companion.ui.screens

import android.os.Build
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.state.RadarUiState
import com.outube.companion.ui.components.AppIcons
import com.outube.companion.ui.components.PageHeader
import java.text.DateFormat
import java.util.Date

@Composable
fun DatabaseSettingsScreen(
    state: RadarUiState,
    onPickFromDrive: () -> Unit,
    onReloadFromDrive: () -> Unit,
    onUnlinkDatabase: () -> Unit,
    onToggleAutoSync: (Boolean) -> Unit,
    onToggleDarkTheme: (Boolean) -> Unit,
    onToggleDynamicColor: (Boolean) -> Unit,
    onToggleReducedMotion: (Boolean) -> Unit,
) {
    val info = state.linkedDbInfo
    val meta = state.snapshot?.meta

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "header") {
            PageHeader(
                title = "Database & Display",
                subtitle = "Link yt_outlier_radar.db in Google Drive via Android's stock file manager.",
                countBadge = if (meta != null) "READ-ONLY" else "Unlinked",
            )
        }

        // Google Drive SAF Link Card
        item(key = "drive-card") {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = MaterialTheme.shapes.large,
                color = MaterialTheme.colorScheme.surfaceContainer,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.28f)),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        text = "Google Drive Database Link",
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    if (info != null) {
                        val syncedLabel = if (info.lastSyncedEpochMs > 0L) {
                            DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT)
                                .format(Date(info.lastSyncedEpochMs))
                        } else {
                            "—"
                        }
                        val checkedLabel = if (state.lastCheckedEpochMs > 0L) {
                            DateFormat.getTimeInstance(DateFormat.SHORT)
                                .format(Date(state.lastCheckedEpochMs))
                        } else {
                            "—"
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            InfoRow("File", info.displayName)
                            InfoRow("Size", Formatters.formatFileSize(info.sizeBytes))
                            InfoRow("Last Updated", syncedLabel)
                            InfoRow("Last Checked", if (state.isSyncingInBackground) "Checking..." else checkedLabel)
                            InfoRow("Access Mode", "SQLite OPEN_READONLY")
                        }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        SwitchRow(
                            title = "Auto-sync on open & resume",
                            subtitle = "Automatically pulls updates from Google Drive when the DB changes",
                            checked = state.autoSyncEnabled,
                            onCheckedChange = onToggleAutoSync,
                        )
                    } else {
                        Text(
                            text = "No database linked yet. Tap below to open Android's stock file manager and pick yt_outlier_radar.db from Google Drive or local storage.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Button(
                            onClick = onPickFromDrive,
                            shape = CircleShape,
                            modifier = Modifier.weight(1f),
                        ) {
                            Icon(AppIcons.FolderOpen, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(if (info == null) "Link Database" else "Change File")
                        }
                        if (info != null) {
                            OutlinedButton(
                                onClick = onReloadFromDrive,
                                shape = CircleShape,
                                modifier = Modifier.weight(1f),
                            ) {
                                Icon(AppIcons.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(6.dp))
                                Text("Reload")
                            }
                        }
                    }
                    if (info != null) {
                        TextButton(onClick = onUnlinkDatabase) {
                            Text("Unlink & clear cached copy", color = MaterialTheme.colorScheme.error)
                        }
                    }
                }
            }
        }

        // Read-only SQLite diagnostics
        if (meta != null) {
            item(key = "db-meta") {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = MaterialTheme.shapes.large,
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = "Database Summary",
                            style = MaterialTheme.typography.titleMedium,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                        InfoRow("Schema Version", "v${meta.schemaVersion}")
                        InfoRow("Journal Mode", meta.journalMode)
                        InfoRow("Channels", "${meta.totalChannels}")
                        InfoRow("Videos", "${meta.totalVideos} (${meta.totalLongForm} long · ${meta.totalShorts} shorts)")
                        InfoRow("High Signal (≥3x)", "${meta.highSignalCount}")
                        InfoRow("Early Breakouts", "${meta.earlyBreakoutsCount}")
                        InfoRow("Snapshots", "${meta.totalSnapshots}")
                        InfoRow("Title Changes", "${meta.totalTitleChanges}")
                        InfoRow("Cached Analyses", "${meta.totalAnalyses}")
                        InfoRow("Indexes Detected", "${meta.indexes.size}")
                    }
                }
            }
        }

        // Display & Motion Preferences
        item(key = "display-prefs") {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = MaterialTheme.shapes.large,
                color = MaterialTheme.colorScheme.surfaceContainer,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = "Display & Motion",
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    SwitchRow(
                        title = "AMOLED Dark Theme",
                        subtitle = "Deep charcoal-emerald surfaces for OLED screens",
                        checked = state.darkTheme,
                        onCheckedChange = onToggleDarkTheme,
                    )
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        SwitchRow(
                            title = "Material You Dynamic Color",
                            subtitle = "Use Android wallpaper accent instead of emerald",
                            checked = state.dynamicColor,
                            onCheckedChange = onToggleDynamicColor,
                        )
                    }
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    SwitchRow(
                        title = "Reduced Motion",
                        subtitle = "Disable spring bounce and collapse transitions",
                        checked = state.reducedMotion,
                        onCheckedChange = onToggleReducedMotion,
                    )
                }
            }
        }

        item(key = "readonly-guarantee") {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = MaterialTheme.shapes.large,
                color = MaterialTheme.colorScheme.surfaceContainerLow,
            ) {
                Text(
                    text = "Strict Read-Only Companion: No API keys, no scraping, no AI requests, no export/import, and zero writes to your Google Drive database.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(14.dp),
                )
            }
        }
    }
}

@Composable
private fun InfoRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurface,
        )
    }
}

@Composable
private fun SwitchRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 6.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
