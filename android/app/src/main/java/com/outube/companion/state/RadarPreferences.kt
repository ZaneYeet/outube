package com.outube.companion.state

import android.content.Context
import com.outube.companion.model.LinkedDbInfo

class RadarPreferences(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun getLinkedDbInfo(): LinkedDbInfo? {
        val uri = prefs.getString(KEY_URI, null)?.takeIf { it.isNotBlank() } ?: return null
        return LinkedDbInfo(
            uriString = uri,
            displayName = prefs.getString(KEY_NAME, "yt_outlier_radar.db") ?: "yt_outlier_radar.db",
            sizeBytes = prefs.getLong(KEY_SIZE, 0L),
            lastSyncedEpochMs = prefs.getLong(KEY_SYNCED_AT, 0L),
            remoteLastModifiedEpochMs = prefs.getLong(KEY_REMOTE_MODIFIED_AT, 0L),
            contentSha256 = prefs.getString(KEY_CONTENT_SHA256, "") ?: "",
        )
    }

    fun saveLinkedDbInfo(info: LinkedDbInfo) {
        prefs.edit()
            .putString(KEY_URI, info.uriString)
            .putString(KEY_NAME, info.displayName)
            .putLong(KEY_SIZE, info.sizeBytes)
            .putLong(KEY_SYNCED_AT, info.lastSyncedEpochMs)
            .putLong(KEY_REMOTE_MODIFIED_AT, info.remoteLastModifiedEpochMs)
            .putString(KEY_CONTENT_SHA256, info.contentSha256)
            .apply()
    }

    fun clearLinkedDbInfo() {
        prefs.edit()
            .remove(KEY_URI)
            .remove(KEY_NAME)
            .remove(KEY_SIZE)
            .remove(KEY_SYNCED_AT)
            .remove(KEY_REMOTE_MODIFIED_AT)
            .remove(KEY_CONTENT_SHA256)
            .apply()
    }

    fun isAutoSyncEnabled(): Boolean = prefs.getBoolean(KEY_AUTO_SYNC, true)

    fun setAutoSyncEnabled(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_AUTO_SYNC, enabled).apply()
    }

    fun isDarkTheme(): Boolean = prefs.getBoolean(KEY_DARK_THEME, true)

    fun setDarkTheme(dark: Boolean) {
        prefs.edit().putBoolean(KEY_DARK_THEME, dark).apply()
    }

    fun isDynamicColor(): Boolean = prefs.getBoolean(KEY_DYNAMIC_COLOR, false)

    fun setDynamicColor(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_DYNAMIC_COLOR, enabled).apply()
    }

    fun isReducedMotion(): Boolean = prefs.getBoolean(KEY_REDUCED_MOTION, false)

    fun setReducedMotion(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_REDUCED_MOTION, enabled).apply()
    }

    companion object {
        private const val PREFS_NAME = "outube_companion_prefs"
        private const val KEY_URI = "linked_db_uri"
        private const val KEY_NAME = "linked_db_name"
        private const val KEY_SIZE = "linked_db_size"
        private const val KEY_SYNCED_AT = "linked_db_synced_at"
        private const val KEY_REMOTE_MODIFIED_AT = "linked_db_remote_modified_at"
        private const val KEY_CONTENT_SHA256 = "linked_db_content_sha256"
        private const val KEY_AUTO_SYNC = "auto_sync_enabled"
        private const val KEY_DARK_THEME = "dark_theme"
        private const val KEY_DYNAMIC_COLOR = "dynamic_color"
        private const val KEY_REDUCED_MOTION = "reduced_motion"
    }
}
