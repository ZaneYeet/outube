package com.outube.companion.ui

import android.graphics.RenderEffect
import android.graphics.Shader
import android.os.Build
import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.outube.companion.model.CompanionPage
import com.outube.companion.model.GameKind
import com.outube.companion.state.RadarUiState
import com.outube.companion.state.RadarViewModel
import com.outube.companion.ui.components.AppIcons
import com.outube.companion.ui.screens.AiInsightsScreen
import com.outube.companion.ui.screens.BookmarksScreen
import com.outube.companion.ui.screens.ChangesScreen
import com.outube.companion.ui.screens.ChannelsLibraryScreen
import com.outube.companion.ui.screens.DatabaseSettingsScreen
import com.outube.companion.ui.screens.EarlyBreakoutsScreen
import com.outube.companion.ui.screens.FavoritesScreen
import com.outube.companion.ui.screens.GamesScreen
import com.outube.companion.ui.screens.HomeScreen
import com.outube.companion.ui.screens.MyChannelScreen
import com.outube.companion.ui.screens.OutliersScreen
import com.outube.companion.ui.screens.TrendingFormatsScreen
import com.outube.companion.ui.screens.VideoDetailSheet
import com.outube.companion.ui.screens.WordAnalyzerScreen
import com.outube.companion.ui.theme.LocalReducedMotion
import com.outube.companion.ui.theme.MotionTokens
import kotlinx.coroutines.launch

private val FLOATING_NAV_PAGES = listOf(
    CompanionPage.HOME,
    CompanionPage.OUTLIERS,
    CompanionPage.WORD_ANALYZER,
    CompanionPage.THUMBNAIL_GAME,
    CompanionPage.BOOKMARKS,
)

private fun pageIcon(page: CompanionPage): ImageVector = when (page) {
    CompanionPage.HOME -> AppIcons.Home
    CompanionPage.OUTLIERS -> AppIcons.Radar
    CompanionPage.BOOKMARKS -> AppIcons.Bookmark
    CompanionPage.EARLY_BREAKOUTS -> AppIcons.Bolt
    CompanionPage.THUMBNAIL_GAME -> AppIcons.Eye
    CompanionPage.OUTLIER_GAME -> AppIcons.Gamepad
    CompanionPage.TRENDING_FORMATS -> AppIcons.TrendingUp
    CompanionPage.WORD_ANALYZER -> AppIcons.WordAnalyzer
    CompanionPage.CHANGES -> AppIcons.SwapTitles
    CompanionPage.AI_INSIGHTS -> AppIcons.Sparkle
    CompanionPage.FAVORITES -> AppIcons.Heart
    CompanionPage.MY_CHANNEL -> AppIcons.User
    CompanionPage.CHANNELS_LIBRARY -> AppIcons.Library
    CompanionPage.DATABASE -> AppIcons.Database
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainApp(
    state: RadarUiState,
    viewModel: RadarViewModel,
    onPickDatabaseFromDrive: () -> Unit,
) {
    val drawerState = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val reducedMotion = LocalReducedMotion.current

    LaunchedEffect(state.statusMessage, state.errorMessage) {
        val msg = state.errorMessage ?: state.statusMessage
        if (msg != null) {
            snackbarHostState.showSnackbar(msg)
            viewModel.dismissMessages()
        }
    }

    val groupedPages = remember { CompanionPage.entries.groupBy { it.group } }

    ModalNavigationDrawer(
        drawerState = drawerState,
        drawerContent = {
            ModalDrawerSheet(
                drawerContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                modifier = Modifier.width(300.dp),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp, vertical = 16.dp),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(10.dp)
                                .clip(CircleShape)
                                .background(MaterialTheme.colorScheme.primary),
                        )
                        Column {
                            Text(
                                text = "OuTube Radar",
                                style = MaterialTheme.typography.titleLarge,
                                color = MaterialTheme.colorScheme.onSurface,
                            )
                            Text(
                                text = "Read-Only Companion",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }

                    Spacer(Modifier.height(8.dp))
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    Spacer(Modifier.height(10.dp))

                    groupedPages.forEach { (groupName, pages) ->
                        Text(
                            text = groupName.uppercase(),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
                        )
                        pages.forEach { page ->
                            val badge = when (page) {
                                CompanionPage.OUTLIERS -> state.snapshot?.meta?.totalVideos?.takeIf { it > 0 }?.toString()
                                CompanionPage.BOOKMARKS -> state.bookmarkedVideos.size.takeIf { it > 0 }?.toString()
                                CompanionPage.EARLY_BREAKOUTS -> state.earlyBreakoutVideos.size.takeIf { it > 0 }?.toString()
                                CompanionPage.FAVORITES -> state.favoriteChannels.size.takeIf { it > 0 }?.toString()
                                CompanionPage.CHANGES -> state.snapshot?.meta?.totalTitleChanges?.takeIf { it > 0 }?.toString()
                                else -> null
                            }
                            NavigationDrawerItem(
                                icon = {
                                    Icon(
                                        imageVector = pageIcon(page),
                                        contentDescription = null,
                                        modifier = Modifier.size(20.dp),
                                    )
                                },
                                label = { Text(page.label) },
                                badge = if (badge != null) {
                                    { Text(text = badge, style = MaterialTheme.typography.labelSmall) }
                                } else null,
                                selected = state.activePage == page,
                                onClick = {
                                    viewModel.selectPage(page)
                                    scope.launch { drawerState.close() }
                                },
                                modifier = Modifier.padding(vertical = 2.dp),
                            )
                        }
                        Spacer(Modifier.height(6.dp))
                    }

                    if (state.snapshot != null) {
                        HorizontalDivider(
                            color = MaterialTheme.colorScheme.outlineVariant,
                            modifier = Modifier.padding(vertical = 8.dp),
                        )
                        Surface(
                            shape = MaterialTheme.shapes.medium,
                            color = MaterialTheme.colorScheme.surfaceContainer,
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 6.dp),
                        ) {
                            Column(
                                modifier = Modifier.padding(12.dp),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                Text(
                                    text = state.linkedDbInfo?.displayName ?: "Linked DB",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = MaterialTheme.colorScheme.primary,
                                )
                                Text(
                                    text = "${state.snapshot.meta.totalChannels} ch · ${state.snapshot.meta.totalVideos} vids · ${state.snapshot.meta.journalMode}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }
        },
    ) {
        Scaffold(
            modifier = Modifier.fillMaxSize(),
            containerColor = MaterialTheme.colorScheme.background,
            snackbarHost = {
                SnackbarHost(
                    hostState = snackbarHostState,
                    modifier = Modifier.padding(bottom = 84.dp),
                )
            },
            topBar = {
                Column {
                    TopAppBar(
                        colors = TopAppBarDefaults.topAppBarColors(
                            containerColor = MaterialTheme.colorScheme.surface,
                            titleContentColor = MaterialTheme.colorScheme.onSurface,
                        ),
                        navigationIcon = {
                            IconButton(onClick = { scope.launch { drawerState.open() } }) {
                                Icon(
                                    imageVector = AppIcons.Menu,
                                    contentDescription = "Open navigation menu",
                                )
                            }
                        },
                        title = {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(8.dp)
                                        .clip(CircleShape)
                                        .background(
                                            if (state.snapshot != null) {
                                                MaterialTheme.colorScheme.primary
                                            } else {
                                                MaterialTheme.colorScheme.outline
                                            }
                                        ),
                                )
                                Text(
                                    text = state.activePage.label,
                                    style = MaterialTheme.typography.titleLarge,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        },
                        actions = {
                            if (state.linkedDbInfo != null) {
                                IconButton(
                                    onClick = { viewModel.reloadFromLinkedUri() },
                                    enabled = !state.isLoadingDb,
                                ) {
                                    Icon(
                                        imageVector = AppIcons.Refresh,
                                        contentDescription = "Reload database from Google Drive",
                                    )
                                }
                            }
                            IconButton(
                                onClick = onPickDatabaseFromDrive,
                                enabled = !state.isLoadingDb,
                            ) {
                                Icon(
                                    imageVector = AppIcons.FolderOpen,
                                    contentDescription = "Link database via file manager",
                                )
                            }
                        },
                    )
                    if (state.isLoadingDb || state.isSyncingInBackground) {
                        LinearProgressIndicator(
                            modifier = Modifier.fillMaxWidth(),
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
            },
        ) { innerPadding ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(top = innerPadding.calculateTopPadding()),
            ) {
                Crossfade(
                    targetState = state.activePage,
                    animationSpec = MotionTokens.pageCrossfade(reducedMotion),
                    label = "pageCrossfade",
                ) { page ->
                    when (page) {
                        CompanionPage.HOME -> HomeScreen(
                            state = state,
                            onOpenAllOutliers = { viewModel.selectPage(CompanionPage.OUTLIERS) },
                            onFormatChange = viewModel::setHomeFormatFilter,
                            onShuffleFeed = viewModel::refreshHomeRandomOrder,
                            onVideoClick = viewModel::openVideoDetail,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.OUTLIERS -> OutliersScreen(
                            state = state,
                            onQueryChange = { q -> viewModel.updateFilter { it.copy(query = q) } },
                            onFormatChange = { fmt -> viewModel.updateFilter { it.copy(format = fmt) } },
                            onClearChannelFilter = {
                                viewModel.updateFilter {
                                    it.copy(channelFilterId = null, channelFilterTitle = null)
                                }
                            },
                            onOpenFilters = { viewModel.setShowFiltersSheet(true) },
                            onDismissFilters = { viewModel.setShowFiltersSheet(false) },
                            onUpdateFilter = viewModel::updateFilter,
                            onResetFilters = viewModel::resetFilters,
                            onVideoClick = viewModel::openVideoDetail,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.BOOKMARKS -> BookmarksScreen(
                            state = state,
                            onVideoClick = viewModel::openVideoDetail,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.THUMBNAIL_GAME -> GamesScreen(
                            state = state,
                            kind = GameKind.THUMBNAIL,
                            viewModel = viewModel,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.OUTLIER_GAME -> GamesScreen(
                            state = state,
                            kind = GameKind.OUTLIER,
                            viewModel = viewModel,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.TRENDING_FORMATS -> TrendingFormatsScreen(
                            state = state,
                            onVideoClick = viewModel::openVideoDetail,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.WORD_ANALYZER -> WordAnalyzerScreen(
                            state = state,
                            onInputChange = viewModel::setWordAnalyzerInput,
                            onAnalyze = viewModel::runWordAnalysis,
                            onAddToComparison = viewModel::addWordToComparison,
                            onRemoveComparison = viewModel::removeWordFromComparison,
                            onClearComparisons = viewModel::clearWordComparisons,
                            onVideoClick = viewModel::openVideoDetail,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.EARLY_BREAKOUTS -> EarlyBreakoutsScreen(
                            state = state,
                            onVideoClick = viewModel::openVideoDetail,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.CHANGES -> ChangesScreen(
                            state = state,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.AI_INSIGHTS -> AiInsightsScreen(
                            state = state,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.FAVORITES -> FavoritesScreen(
                            state = state,
                            onChannelClick = viewModel::viewChannelInOutliers,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.MY_CHANNEL -> MyChannelScreen(
                            state = state,
                            onVideoClick = viewModel::openVideoDetail,
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.CHANNELS_LIBRARY -> ChannelsLibraryScreen(
                            state = state,
                            onChannelClick = viewModel::viewChannelInOutliers,
                            onLanguageClick = { lang ->
                                viewModel.updateFilter { it.copy(languageFilter = lang) }
                                viewModel.selectPage(CompanionPage.OUTLIERS)
                            },
                            onPickFromDrive = onPickDatabaseFromDrive,
                        )
                        CompanionPage.DATABASE -> DatabaseSettingsScreen(
                            state = state,
                            onPickFromDrive = onPickDatabaseFromDrive,
                            onReloadFromDrive = viewModel::reloadFromLinkedUri,
                            onUnlinkDatabase = viewModel::unlinkDatabase,
                            onToggleAutoSync = viewModel::toggleAutoSync,
                            onToggleDarkTheme = viewModel::toggleDarkTheme,
                            onToggleDynamicColor = viewModel::toggleDynamicColor,
                            onToggleReducedMotion = viewModel::toggleReducedMotion,
                        )
                    }
                }

                // Floating frosted/blurred glass pill navigation bar
                FloatingBlurredNavBar(
                    activePage = state.activePage,
                    onSelectPage = viewModel::selectPage,
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                )
            }
        }
    }

    val selectedVideo = state.selectedVideo
    if (selectedVideo != null) {
        VideoDetailSheet(
            video = selectedVideo,
            channel = state.channelsById[selectedVideo.channelId],
            snapshots = state.selectedVideoSnapshots,
            analyses = state.selectedVideoAnalyses,
            isBookmarked = state.snapshot?.savedVideoIds?.contains(selectedVideo.videoId) == true,
            onViewChannelVideos = viewModel::viewChannelInOutliers,
            onDismiss = viewModel::closeVideoDetail,
        )
    }
}

/**
 * Floating translucent frosted-glass pill bottom navigation bar.
 *
 * Uses a separate blurred backdrop layer (RenderEffect blur on Android 12+ / API 31+)
 * underneath crisp icons & labels so content stays sharp while the floating pill
 * delivers an expressive frosted glass surface.
 */
@Composable
private fun FloatingBlurredNavBar(
    activePage: CompanionPage,
    onSelectPage: (CompanionPage) -> Unit,
    modifier: Modifier = Modifier,
) {
    val reducedMotion = LocalReducedMotion.current
    val haptic = LocalHapticFeedback.current
    val pillShape = RoundedCornerShape(32.dp)
    val baseSurface = MaterialTheme.colorScheme.surfaceContainerHigh
    val primary = MaterialTheme.colorScheme.primary
    val rimColor = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.14f)

    Box(
        modifier = modifier
            .fillMaxWidth()
            .shadow(elevation = 16.dp, shape = pillShape, clip = false)
            .clip(pillShape),
    ) {
        // Blurred frosted glass backdrop layer (kept separate from sharp foreground icons)
        Box(
            modifier = Modifier
                .matchParentSize()
                .graphicsLayer {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        renderEffect = RenderEffect
                            .createBlurEffect(26f, 26f, Shader.TileMode.CLAMP)
                            .asComposeRenderEffect()
                    }
                }
                .background(
                    Brush.verticalGradient(
                        colors = listOf(
                            baseSurface.copy(alpha = 0.72f),
                            baseSurface.copy(alpha = 0.58f),
                        )
                    )
                ),
        )

        // Subtle glass specular border & crisp interactive icons
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = pillShape,
            color = Color.Transparent,
            border = BorderStroke(1.dp, rimColor),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                FLOATING_NAV_PAGES.forEach { page ->
                    val selected = activePage == page ||
                        (page == CompanionPage.THUMBNAIL_GAME && activePage == CompanionPage.OUTLIER_GAME)
                    val tint by animateColorAsState(
                        targetValue = if (selected) primary else MaterialTheme.colorScheme.onSurfaceVariant,
                        animationSpec = MotionTokens.fastEffects(reducedMotion),
                        label = "navTint",
                    )
                    val indicatorBg by animateColorAsState(
                        targetValue = if (selected) primary.copy(alpha = 0.18f) else Color.Transparent,
                        animationSpec = MotionTokens.fastEffects(reducedMotion),
                        label = "navIndicatorBg",
                    )

                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clip(CircleShape)
                            .background(indicatorBg)
                            .clickable(
                                interactionSource = remember { MutableInteractionSource() },
                                indication = null,
                                onClick = {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    onSelectPage(page)
                                },
                            )
                            .padding(vertical = 8.dp, horizontal = 4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Icon(
                            imageVector = pageIcon(page),
                            contentDescription = page.label,
                            tint = tint,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            text = page.shortLabel,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontSize = 9.5.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                            ),
                            color = tint,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}
