package com.outube.companion.ui.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

/**
 * Lightweight built-in Material-style vector icons so we never need to bundle
 * the huge material-icons-extended artifact.
 */
object AppIcons {
    val Menu: ImageVector by lazy {
        vectorIcon("Menu") {
            strokePath(2.0f) {
                moveTo(3f, 6f); lineTo(21f, 6f)
                moveTo(3f, 12f); lineTo(21f, 12f)
                moveTo(3f, 18f); lineTo(21f, 18f)
            }
        }
    }

    val Radar: ImageVector by lazy {
        vectorIcon("Radar") {
            strokePath(1.9f) {
                moveTo(12f, 3f); curveTo(7.03f, 3f, 3f, 7.03f, 3f, 12f)
                curveTo(3f, 16.97f, 7.03f, 21f, 12f, 21f)
                curveTo(16.97f, 21f, 21f, 16.97f, 21f, 12f)
                curveTo(21f, 7.03f, 16.97f, 3f, 12f, 3f); close()
                moveTo(12f, 8f); curveTo(9.79f, 8f, 8f, 9.79f, 8f, 12f)
                curveTo(8f, 14.21f, 9.79f, 16f, 12f, 16f)
                moveTo(12f, 12f); lineTo(18f, 6f)
            }
        }
    }

    val Bookmark: ImageVector by lazy {
        vectorIcon("Bookmark") {
            strokePath(1.9f) {
                moveTo(6f, 4f); lineTo(18f, 4f); lineTo(18f, 20f)
                lineTo(12f, 15.5f); lineTo(6f, 20f); close()
            }
        }
    }

    val TrendingUp: ImageVector by lazy {
        vectorIcon("TrendingUp") {
            strokePath(2.0f) {
                moveTo(3f, 17f); lineTo(9f, 11f); lineTo(13f, 15f); lineTo(21f, 7f)
                moveTo(15f, 7f); lineTo(21f, 7f); lineTo(21f, 13f)
            }
        }
    }

    val WordAnalyzer: ImageVector by lazy {
        vectorIcon("WordAnalyzer") {
            strokePath(1.9f) {
                moveTo(4f, 6f); lineTo(14f, 6f)
                moveTo(4f, 11f); lineTo(10f, 11f)
                moveTo(4f, 16f); lineTo(9f, 16f)
                moveTo(15.5f, 11.5f)
                curveTo(13.57f, 11.5f, 12f, 13.07f, 12f, 15f)
                curveTo(12f, 16.93f, 13.57f, 18.5f, 15.5f, 18.5f)
                curveTo(17.43f, 18.5f, 19f, 16.93f, 19f, 15f)
                curveTo(19f, 13.07f, 17.43f, 11.5f, 15.5f, 11.5f); close()
                moveTo(18.2f, 17.7f); lineTo(21f, 20.5f)
            }
        }
    }

    val Bolt: ImageVector by lazy {
        vectorIcon("Bolt") {
            strokePath(1.9f) {
                moveTo(13f, 2f); lineTo(4f, 14f); lineTo(11f, 14f)
                lineTo(10f, 22f); lineTo(20f, 10f); lineTo(13f, 10f); close()
            }
        }
    }

    val SwapTitles: ImageVector by lazy {
        vectorIcon("SwapTitles") {
            strokePath(1.9f) {
                moveTo(4f, 7f); lineTo(20f, 7f); lineTo(16f, 3f)
                moveTo(20f, 17f); lineTo(4f, 17f); lineTo(8f, 21f)
            }
        }
    }

    val Sparkle: ImageVector by lazy {
        vectorIcon("Sparkle") {
            strokePath(1.9f) {
                moveTo(12f, 3f); lineTo(14.5f, 9.5f); lineTo(21f, 12f)
                lineTo(14.5f, 14.5f); lineTo(12f, 21f); lineTo(9.5f, 14.5f)
                lineTo(3f, 12f); lineTo(9.5f, 9.5f); close()
            }
        }
    }

    val Heart: ImageVector by lazy {
        vectorIcon("Heart") {
            strokePath(1.9f) {
                moveTo(12f, 20f); lineTo(4.6f, 12.6f)
                curveTo(2.4f, 10.4f, 2.4f, 6.8f, 4.6f, 4.6f)
                curveTo(6.8f, 2.4f, 10.4f, 2.4f, 12f, 5.2f)
                curveTo(13.6f, 2.4f, 17.2f, 2.4f, 19.4f, 4.6f)
                curveTo(21.6f, 6.8f, 21.6f, 10.4f, 19.4f, 12.6f)
                close()
            }
        }
    }

    val User: ImageVector by lazy {
        vectorIcon("User") {
            strokePath(1.9f) {
                moveTo(12f, 12f); curveTo(14.76f, 12f, 17f, 9.76f, 17f, 7f)
                curveTo(17f, 4.24f, 14.76f, 2f, 12f, 2f)
                curveTo(9.24f, 2f, 7f, 4.24f, 7f, 7f)
                curveTo(7f, 9.76f, 9.24f, 12f, 12f, 12f); close()
                moveTo(4f, 21f); curveTo(4f, 17.13f, 7.58f, 14f, 12f, 14f)
                curveTo(16.42f, 14f, 20f, 17.13f, 20f, 21f)
            }
        }
    }

    val Library: ImageVector by lazy {
        vectorIcon("Library") {
            strokePath(1.9f) {
                moveTo(4f, 5f); lineTo(20f, 5f)
                moveTo(4f, 12f); lineTo(20f, 12f)
                moveTo(4f, 19f); lineTo(14f, 19f)
            }
        }
    }

    val Database: ImageVector by lazy {
        vectorIcon("Database") {
            strokePath(1.9f) {
                moveTo(4f, 6f); curveTo(4f, 4.34f, 7.58f, 3f, 12f, 3f)
                curveTo(16.42f, 3f, 20f, 4.34f, 20f, 6f)
                curveTo(20f, 7.66f, 16.42f, 9f, 12f, 9f)
                curveTo(7.58f, 9f, 4f, 7.66f, 4f, 6f); close()
                moveTo(4f, 6f); lineTo(4f, 18f)
                curveTo(4f, 19.66f, 7.58f, 21f, 12f, 21f)
                curveTo(16.42f, 21f, 20f, 19.66f, 20f, 18f); lineTo(20f, 6f)
                moveTo(4f, 12f); curveTo(4f, 13.66f, 7.58f, 15f, 12f, 15f)
                curveTo(16.42f, 15f, 20f, 13.66f, 20f, 12f)
            }
        }
    }

    val Search: ImageVector by lazy {
        vectorIcon("Search") {
            strokePath(2.0f) {
                moveTo(11f, 4f); curveTo(7.13f, 4f, 4f, 7.13f, 4f, 11f)
                curveTo(4f, 14.87f, 7.13f, 18f, 11f, 18f)
                curveTo(14.87f, 18f, 18f, 14.87f, 18f, 11f)
                curveTo(18f, 7.13f, 14.87f, 4f, 11f, 4f); close()
                moveTo(16.5f, 16.5f); lineTo(21f, 21f)
            }
        }
    }

    val Filter: ImageVector by lazy {
        vectorIcon("Filter") {
            strokePath(1.9f) {
                moveTo(4f, 6f); lineTo(20f, 6f)
                moveTo(7f, 12f); lineTo(17f, 12f)
                moveTo(10f, 18f); lineTo(14f, 18f)
            }
        }
    }

    val Refresh: ImageVector by lazy {
        vectorIcon("Refresh") {
            strokePath(1.9f) {
                moveTo(20f, 12f); curveTo(20f, 16.42f, 16.42f, 20f, 12f, 20f)
                curveTo(7.58f, 20f, 4f, 16.42f, 4f, 12f)
                curveTo(4f, 7.58f, 7.58f, 4f, 12f, 4f)
                curveTo(14.76f, 4f, 17.2f, 5.4f, 18.65f, 7.5f)
                moveTo(20f, 3.5f); lineTo(19f, 8f); lineTo(14.5f, 7f)
            }
        }
    }

    val FolderOpen: ImageVector by lazy {
        vectorIcon("FolderOpen") {
            strokePath(1.9f) {
                moveTo(3f, 7f); lineTo(9f, 7f); lineTo(11f, 9f)
                lineTo(21f, 9f); lineTo(21f, 19f); lineTo(3f, 19f); close()
            }
        }
    }

    val Close: ImageVector by lazy {
        vectorIcon("Close") {
            strokePath(2.0f) {
                moveTo(6f, 6f); lineTo(18f, 18f)
                moveTo(18f, 6f); lineTo(6f, 18f)
            }
        }
    }

    val OpenExternal: ImageVector by lazy {
        vectorIcon("OpenExternal") {
            strokePath(1.9f) {
                moveTo(14f, 4f); lineTo(20f, 4f); lineTo(20f, 10f)
                moveTo(10f, 14f); lineTo(20f, 4f)
                moveTo(19f, 14f); lineTo(19f, 20f); lineTo(4f, 20f)
                lineTo(4f, 5f); lineTo(10f, 5f)
            }
        }
    }

    val Play: ImageVector by lazy {
        vectorIcon("Play") {
            path(fill = SolidColor(Color.Black)) {
                moveTo(8f, 5f); lineTo(19f, 12f); lineTo(8f, 19f); close()
            }
        }
    }

    val Home: ImageVector by lazy {
        vectorIcon("Home") {
            strokePath(1.9f) {
                moveTo(3f, 11f); lineTo(12f, 3f); lineTo(21f, 11f)
                moveTo(5f, 9.5f); lineTo(5f, 20f); lineTo(19f, 20f); lineTo(19f, 9.5f)
                moveTo(9.5f, 20f); lineTo(9.5f, 14f); lineTo(14.5f, 14f); lineTo(14.5f, 20f)
            }
        }
    }

    val Gamepad: ImageVector by lazy {
        vectorIcon("Gamepad") {
            strokePath(1.9f) {
                moveTo(6f, 8f); lineTo(18f, 8f)
                curveTo(20.2f, 8f, 21.5f, 10f, 21f, 12.2f)
                lineTo(20f, 16.5f); curveTo(19.6f, 18f, 18f, 18.5f, 16.8f, 17.5f)
                lineTo(14.5f, 15.5f); lineTo(9.5f, 15.5f); lineTo(7.2f, 17.5f)
                curveTo(6f, 18.5f, 4.4f, 18f, 4f, 16.5f); lineTo(3f, 12.2f)
                curveTo(2.5f, 10f, 3.8f, 8f, 6f, 8f); close()
                moveTo(8f, 11f); lineTo(8f, 13.5f)
                moveTo(6.75f, 12.25f); lineTo(9.25f, 12.25f)
                moveTo(15.5f, 11.5f); lineTo(15.6f, 11.5f)
                moveTo(17.5f, 13f); lineTo(17.6f, 13f)
            }
        }
    }

    val Eye: ImageVector by lazy {
        vectorIcon("Eye") {
            strokePath(1.9f) {
                moveTo(2f, 12f); curveTo(4.5f, 7.5f, 8f, 5.5f, 12f, 5.5f)
                curveTo(16f, 5.5f, 19.5f, 7.5f, 22f, 12f)
                curveTo(19.5f, 16.5f, 16f, 18.5f, 12f, 18.5f)
                curveTo(8f, 18.5f, 4.5f, 16.5f, 2f, 12f); close()
                moveTo(12f, 9.5f); curveTo(13.4f, 9.5f, 14.5f, 10.6f, 14.5f, 12f)
                curveTo(14.5f, 13.4f, 13.4f, 14.5f, 12f, 14.5f)
                curveTo(10.6f, 14.5f, 9.5f, 13.4f, 9.5f, 12f)
                curveTo(9.5f, 10.6f, 10.6f, 9.5f, 12f, 9.5f); close()
            }
        }
    }

    private fun vectorIcon(name: String, block: ImageVector.Builder.() -> Unit): ImageVector =
        ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply(block).build()

    private fun ImageVector.Builder.strokePath(
        width: Float,
        block: androidx.compose.ui.graphics.vector.PathBuilder.() -> Unit,
    ) {
        path(
            stroke = SolidColor(Color.Black),
            strokeLineWidth = width,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
            pathBuilder = block,
        )
    }
}
