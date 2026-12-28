package com.outube.companion.ui.theme

import android.content.Context
import android.provider.Settings
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalContext

/**
 * Material 3 Expressive spring physics tokens.
 *
 * Follows /material-design-3-motion, /choreograph, and /animation-performance:
 * - Spatial springs allow subtle lively bounce for touch feedback & hero state shifts.
 * - Effects springs (opacity / color) stay critically damped (no overshoot).
 * - Automatically collapses motion when Android's animator scale is 0 or the user
 *   enables Reduced Motion in Database & Display.
 */
object MotionTokens {
    val EmphasizedDecelerate = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1.0f)
    val StandardEasing = CubicBezierEasing(0.2f, 0.0f, 0.0f, 1.0f)

    fun <T> fastSpatial(reduced: Boolean): FiniteAnimationSpec<T> =
        if (reduced) snap() else spring(dampingRatio = 0.72f, stiffness = Spring.StiffnessMedium)

    fun <T> expressivePress(reduced: Boolean): FiniteAnimationSpec<T> =
        if (reduced) snap() else spring(dampingRatio = 0.62f, stiffness = Spring.StiffnessMediumLow)

    fun <T> slowSpatial(reduced: Boolean): FiniteAnimationSpec<T> =
        if (reduced) snap() else spring(dampingRatio = 0.80f, stiffness = Spring.StiffnessLow)

    fun <T> fastEffects(reduced: Boolean): FiniteAnimationSpec<T> =
        if (reduced) tween(durationMillis = 80) else tween(durationMillis = 180, easing = StandardEasing)

    fun <T> pageCrossfade(reduced: Boolean): FiniteAnimationSpec<T> =
        if (reduced) snap() else tween(durationMillis = 200, easing = StandardEasing)
}

val LocalReducedMotion = staticCompositionLocalOf { false }

fun isSystemReducedMotion(context: Context): Boolean = try {
    Settings.Global.getFloat(
        context.contentResolver,
        Settings.Global.ANIMATOR_DURATION_SCALE,
        1f,
    ) == 0f
} catch (_: Exception) {
    false
}

@Composable
fun ProvideMotionPreferences(userReducedMotion: Boolean, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val effective = remember(userReducedMotion) {
        userReducedMotion || isSystemReducedMotion(context)
    }
    CompositionLocalProvider(LocalReducedMotion provides effective, content = content)
}
