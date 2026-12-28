package com.outube.companion.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import com.outube.companion.data.Formatters
import com.outube.companion.model.VideoSnapshotPoint

/**
 * Static, crisp functional line chart for view growth snapshots.
 * Deliberately does not animate data curves (per /find-animation-opportunities:
 * functional data the user is trying to read stays still).
 */
@Composable
fun GrowthCurveChart(
    snapshots: List<VideoSnapshotPoint>,
    currentViews: Long,
    modifier: Modifier = Modifier,
) {
    val values = if (snapshots.size >= 2) {
        snapshots.map { it.views.toFloat() }
    } else {
        listOf(0f, currentViews.toFloat().coerceAtLeast(1f))
    }
    val caption = if (snapshots.size >= 2) {
        "${snapshots.size} snapshots"
    } else {
        "Published -> Now"
    }
    val minVal = values.minOrNull() ?: 0f
    val maxVal = (values.maxOrNull() ?: 1f).coerceAtLeast(minVal + 1f)
    val lineColor = MaterialTheme.colorScheme.primary
    val gridColor = MaterialTheme.colorScheme.outlineVariant

    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.surfaceContainerLow,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "View Growth Curve",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurface,
                )
                Text(
                    text = caption,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(140.dp),
            ) {
                val padX = 8.dp.toPx()
                val padY = 10.dp.toPx()
                val w = (size.width - padX * 2f).coerceAtLeast(1f)
                val h = (size.height - padY * 2f).coerceAtLeast(1f)

                // Subtle horizontal guide lines
                for (i in 0..2) {
                    val y = padY + (h / 2f) * i
                    drawLine(
                        color = gridColor.copy(alpha = 0.6f),
                        start = Offset(padX, y),
                        end = Offset(padX + w, y),
                        strokeWidth = 1.dp.toPx(),
                    )
                }

                val stepX = if (values.size > 1) w / (values.size - 1) else w
                val points = values.mapIndexed { idx, v ->
                    val norm = ((v - minVal) / (maxVal - minVal)).coerceIn(0f, 1f)
                    Offset(
                        x = padX + idx * stepX,
                        y = padY + h * (1f - norm),
                    )
                }

                val linePath = Path().apply {
                    points.forEachIndexed { idx, p ->
                        if (idx == 0) moveTo(p.x, p.y) else lineTo(p.x, p.y)
                    }
                }
                val fillPath = Path().apply {
                    addPath(linePath)
                    lineTo(points.last().x, padY + h)
                    lineTo(points.first().x, padY + h)
                    close()
                }
                drawPath(
                    path = fillPath,
                    brush = Brush.verticalGradient(
                        colors = listOf(lineColor.copy(alpha = 0.25f), lineColor.copy(alpha = 0.0f)),
                        startY = padY,
                        endY = padY + h,
                    ),
                )
                drawPath(
                    path = linePath,
                    color = lineColor,
                    style = Stroke(
                        width = 2.5.dp.toPx(),
                        cap = StrokeCap.Round,
                        join = StrokeJoin.Round,
                    ),
                )
                points.forEach { p ->
                    drawCircle(color = lineColor, radius = 3.5.dp.toPx(), center = p)
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = Formatters.formatCompactCount(minVal.toLong()),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    text = Formatters.formatCompactCount(maxVal.toLong()),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.primary,
                )
            }
        }
    }
}
