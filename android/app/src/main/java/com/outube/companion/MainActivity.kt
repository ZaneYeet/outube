package com.outube.companion

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.outube.companion.state.RadarViewModel
import com.outube.companion.ui.MainApp
import com.outube.companion.ui.theme.OuTubeCompanionTheme
import com.outube.companion.ui.theme.ProvideMotionPreferences
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {

    private val viewModel: RadarViewModel by viewModels()

    /**
     * Opens Android's stock file manager (Storage Access Framework) where the user
     * can pick yt_outlier_radar.db directly from Google Drive or local storage.
     * Takes a persistable READ-ONLY URI grant so Reload works across restarts.
     */
    private val openDatabaseLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            try {
                contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION,
                )
            } catch (_: SecurityException) {
                // Some providers grant temporary read access only; copy still succeeds.
            }
            viewModel.linkDatabaseUri(uri)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (true) {
                    delay(60_000L)
                    viewModel.onPeriodicSyncTick()
                }
            }
        }

        setContent {
            val state by viewModel.uiState.collectAsState()
            ProvideMotionPreferences(userReducedMotion = state.reducedMotion) {
                OuTubeCompanionTheme(
                    darkTheme = state.darkTheme,
                    dynamicColor = state.dynamicColor,
                ) {
                    MainApp(
                        state = state,
                        viewModel = viewModel,
                        onPickDatabaseFromDrive = {
                            // Use */* so Google Drive reliably displays .db SQLite files.
                            openDatabaseLauncher.launch(arrayOf("*/*"))
                        },
                    )
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        viewModel.onAppResumed()
    }
}
