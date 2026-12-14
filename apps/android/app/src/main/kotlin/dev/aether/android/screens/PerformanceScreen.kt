package dev.aether.android.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.bridge.PerfSnapshot
import dev.aether.android.bridge.SessionState
import dev.aether.android.bridge.ThermalState
import dev.aether.android.ui.components.SectionCard
import dev.aether.android.ui.components.StatChip
import dev.aether.android.ui.components.StatusPill
import dev.aether.android.ui.components.formatKbAsMb
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.math.ceil
import kotlin.math.max

/**
 * Live performance monitor. Data source: the repository's perf ticker (500 ms
 * samples from aether_perf_snapshot_json) plus any FRAME events the engine
 * pushes. The FPS chart keeps a ring buffer of the last 120 samples, drawn as
 * a plain Canvas polyline — no charting dependency, no animation fluff.
 */
@Composable
fun PerformanceScreen(onBack: () -> Unit) {
    val state by AetherRepository.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()

    val fpsHistory = remember { mutableStateListOf<Double>() }
    LaunchedEffect(state.perf) {
        state.perf?.let { perf ->
            fpsHistory.add(perf.fps)
            while (fpsHistory.size > 120) {
                fpsHistory.removeAt(0)
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState()),
    ) {
        // ---- Header ------------------------------------------------------
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 20.dp, top = 20.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    Icons.AutoMirrored.Outlined.ArrowBack,
                    contentDescription = stringResource(R.string.action_back),
                )
            }
            Text(
                stringResource(R.string.perf_title),
                style = MaterialTheme.typography.titleLarge,
            )
        }

        Column(
            modifier = Modifier.padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // ---- Session status + overlay toggle ----------------------------
            SectionCard(title = stringResource(R.string.perf_session_title)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    StatusPill(
                        text = sessionLabel(state.session),
                        tone = when (state.session) {
                            is SessionState.Running -> dev.aether.android.ui.components.PillTone.Ok
                            is SessionState.Starting, is SessionState.Paused ->
                                dev.aether.android.ui.components.PillTone.Warn
                            is SessionState.Failed -> dev.aether.android.ui.components.PillTone.Error
                            SessionState.Idle -> dev.aether.android.ui.components.PillTone.Info
                        },
                    )
                    Spacer(Modifier.weight(1f))
                    Text(
                        stringResource(R.string.settings_perf_overlay),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Switch(
                        checked = state.settings?.diagnostics?.performanceOverlay ?: false,
                        onCheckedChange = { checked ->
                            val settings = state.settings
                            if (settings != null) {
                                scope.launch {
                                    AetherRepository.saveSettings(
                                        settings.copy(
                                            diagnostics = settings.diagnostics.copy(
                                                performanceOverlay = checked,
                                            ),
                                        ),
                                    )
                                }
                            }
                        },
                    )
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    stringResource(R.string.perf_overlay_note),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }

            // ---- FPS chart ---------------------------------------------------
            SectionCard(
                title = stringResource(R.string.perf_chart_title),
                subtitle = stringResource(R.string.perf_chart_caption),
            ) {
                if (fpsHistory.isEmpty()) {
                    Text(
                        stringResource(R.string.perf_idle_body),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    val lineColor = MaterialTheme.colorScheme.primary
                    val gridColor = MaterialTheme.colorScheme.outlineVariant
                    Canvas(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(160.dp),
                    ) {
                        drawFpsChart(fpsHistory, maxOf(60.0, ceil(fpsHistory.maxOrNull() ?: 60.0)), lineColor, gridColor)
                    }
                }
            }

            // ---- Snapshot stats -----------------------------------------------
            SectionCard(title = stringResource(R.string.perf_section_live)) {
                val perf: PerfSnapshot? = state.perf
                if (perf == null) {
                    Text(
                        stringResource(R.string.perf_idle_body),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        StatChip(
                            label = stringResource(R.string.perf_fps),
                            value = String.format(Locale.US, "%.0f", perf.fps),
                            modifier = Modifier.weight(1f),
                        )
                        StatChip(
                            label = stringResource(R.string.perf_one_percent_low),
                            value = String.format(Locale.US, "%.0f", perf.onePercentLowFps),
                            modifier = Modifier.weight(1f),
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        StatChip(
                            label = stringResource(R.string.perf_frame_avg),
                            value = stringResource(R.string.perf_ms_fmt, perf.frameTimeMsAvg),
                            modifier = Modifier.weight(1f),
                        )
                        StatChip(
                            label = stringResource(R.string.perf_frame_max),
                            value = stringResource(R.string.perf_ms_fmt, perf.frameTimeMsMax),
                            modifier = Modifier.weight(1f),
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        StatChip(
                            label = stringResource(R.string.perf_rss),
                            value = formatKbAsMb(perf.rssKb),
                            modifier = Modifier.weight(1f),
                        )
                        StatChip(
                            label = stringResource(R.string.perf_render_distance),
                            value = stringResource(R.string.perf_chunks_fmt, perf.renderDistance),
                            modifier = Modifier.weight(1f),
                        )
                        StatChip(
                            label = stringResource(R.string.perf_thermal),
                            value = thermalLabel(perf.thermalState),
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

@Composable
private fun sessionLabel(session: SessionState): String = when (session) {
    SessionState.Idle -> stringResource(R.string.session_state_idle)
    is SessionState.Starting -> stringResource(R.string.session_state_starting)
    is SessionState.Running -> stringResource(R.string.session_state_running)
    is SessionState.Paused -> stringResource(R.string.session_state_paused)
    is SessionState.Failed -> stringResource(R.string.session_state_failed)
}

@Composable
private fun thermalLabel(state: Int): String {
    val res = when (ThermalState.fromInt(state)) {
        ThermalState.Unknown -> R.string.thermal_state_0
        ThermalState.Nominal -> R.string.thermal_state_1
        ThermalState.Fair -> R.string.thermal_state_2
        ThermalState.Serious -> R.string.thermal_state_3
        ThermalState.Critical -> R.string.thermal_state_4
    }
    return stringResource(res)
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawFpsChart(
    history: List<Double>,
    maxFps: Double,
    lineColor: Color,
    gridColor: Color,
) {
    // Horizontal guides at 30/60/90/120 fps (below the chart's ceiling).
    listOf(30f, 60f, 90f, 120f).forEach { guide ->
        if (guide < maxFps.toFloat()) {
            val y = size.height * (1f - guide / maxFps.toFloat())
            drawLine(
                color = gridColor,
                start = androidx.compose.ui.geometry.Offset(0f, y),
                end = androidx.compose.ui.geometry.Offset(size.width, y),
                strokeWidth = 1f,
            )
        }
    }
    if (history.size < 2) {
        // Single sample: just mark the current value.
        val value = history.firstOrNull() ?: return
        val y = size.height * (1f - (value / maxFps).toFloat()).coerceIn(0f, 1f)
        drawCircle(color = lineColor, radius = 4f, center = androidx.compose.ui.geometry.Offset(size.width, y))
        return
    }
    val stepX = size.width / (history.size - 1f)
    val path = Path()
    history.forEachIndexed { index, fps ->
        val x = index * stepX
        val y = size.height * (1f - (fps / maxFps).toFloat()).coerceIn(0f, 1f)
        if (index == 0) {
            path.moveTo(x, y)
        } else {
            path.lineTo(x, y)
        }
    }
    drawPath(path, color = lineColor, style = Stroke(width = 2.dp.toPx()))
}
