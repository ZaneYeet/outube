package com.outube.companion.ui.theme

import android.os.Build
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Semantic M3 Expressive emerald palette matched to the desktop OuTube AMOLED aesthetic
val Emerald40 = Color(0xFF006C4C)
val Emerald80 = Color(0xFF34D399)
val Emerald90 = Color(0xFFA7F3D0)
val EmeraldContainerDark = Color(0xFF073B2B)
val EmeraldContainerLight = Color(0xFFD1FAE5)

val AmoledBackground = Color(0xFF070A09)
val AmoledSurface = Color(0xFF0C110F)
val AmoledSurfaceLow = Color(0xFF101614)
val AmoledSurfaceContainer = Color(0xFF141C19)
val AmoledSurfaceHigh = Color(0xFF1B2420)
val AmoledSurfaceHighest = Color(0xFF232E29)

val LightBackground = Color(0xFFF6FBF8)
val LightSurfaceContainer = Color(0xFFEBF3EE)
val LightSurfaceHigh = Color(0xFFE1ECE5)

private val ExpressiveDarkScheme: ColorScheme = darkColorScheme(
    primary = Emerald80,
    onPrimary = Color(0xFF002116),
    primaryContainer = EmeraldContainerDark,
    onPrimaryContainer = Emerald90,
    secondary = Color(0xFF7DD3FC),
    onSecondary = Color(0xFF002436),
    secondaryContainer = Color(0xFF0C2F42),
    onSecondaryContainer = Color(0xFFBAE6FD),
    tertiary = Color(0xFFFBBF24),
    onTertiary = Color(0xFF2E1E00),
    tertiaryContainer = Color(0xFF3F2C06),
    onTertiaryContainer = Color(0xFFFDE68A),
    background = AmoledBackground,
    onBackground = Color(0xFFE6EFEA),
    surface = AmoledSurface,
    onSurface = Color(0xFFE6EFEA),
    surfaceVariant = AmoledSurfaceHigh,
    onSurfaceVariant = Color(0xFFA3B5AC),
    surfaceContainerLowest = Color(0xFF050706),
    surfaceContainerLow = AmoledSurfaceLow,
    surfaceContainer = AmoledSurfaceContainer,
    surfaceContainerHigh = AmoledSurfaceHigh,
    surfaceContainerHighest = AmoledSurfaceHighest,
    outline = Color(0xFF2E3C35),
    outlineVariant = Color(0xFF1F2A25),
    error = Color(0xFFF87171),
    onError = Color(0xFF3B0909),
    errorContainer = Color(0xFF4C1414),
    onErrorContainer = Color(0xFFFECACA),
)

private val ExpressiveLightScheme: ColorScheme = lightColorScheme(
    primary = Emerald40,
    onPrimary = Color.White,
    primaryContainer = EmeraldContainerLight,
    onPrimaryContainer = Color(0xFF002116),
    secondary = Color(0xFF0369A1),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE0F2FE),
    onSecondaryContainer = Color(0xFF082F49),
    tertiary = Color(0xFFB45309),
    onTertiary = Color.White,
    tertiaryContainer = Color(0xFFFEF3C7),
    onTertiaryContainer = Color(0xFF451A03),
    background = LightBackground,
    onBackground = Color(0xFF121C17),
    surface = LightBackground,
    onSurface = Color(0xFF121C17),
    surfaceVariant = LightSurfaceHigh,
    onSurfaceVariant = Color(0xFF405248),
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFF1F7F3),
    surfaceContainer = LightSurfaceContainer,
    surfaceContainerHigh = LightSurfaceHigh,
    surfaceContainerHighest = Color(0xFFD7E4DC),
    outline = Color(0xFF71857B),
    outlineVariant = Color(0xFFC6D5CD),
)

private val ExpressiveTypography = Typography(
    displaySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 30.sp,
        lineHeight = 36.sp,
        letterSpacing = (-0.5).sp,
    ),
    headlineMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 24.sp,
        lineHeight = 30.sp,
        letterSpacing = (-0.3).sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 20.sp,
        lineHeight = 26.sp,
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 18.sp,
        lineHeight = 24.sp,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 15.sp,
        lineHeight = 20.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 13.sp,
        lineHeight = 18.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        lineHeight = 14.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 10.sp,
        lineHeight = 12.sp,
    ),
)

// M3 Expressive shape system: generous rounded cards + crisp pill badges
private val ExpressiveShapes = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(18.dp),
    large = RoundedCornerShape(24.dp),
    extraLarge = RoundedCornerShape(30.dp),
)

@Composable
fun OuTubeCompanionTheme(
    darkTheme: Boolean = true,
    dynamicColor: Boolean = false,
    content: @Composable () -> Unit,
) {
    val colorScheme = when {
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val ctx = LocalContext.current
            if (darkTheme) dynamicDarkColorScheme(ctx) else dynamicLightColorScheme(ctx)
        }
        darkTheme -> ExpressiveDarkScheme
        else -> ExpressiveLightScheme
    }

    MaterialTheme(
        colorScheme = colorScheme,
        typography = ExpressiveTypography,
        shapes = ExpressiveShapes,
        content = content,
    )
}
