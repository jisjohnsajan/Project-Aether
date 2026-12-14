package dev.aether.android.session

import android.view.SurfaceView
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherBridge
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.bridge.AppState
import dev.aether.android.bridge.ButtonShape
import dev.aether.android.bridge.ControlProfile
import dev.aether.android.bridge.JoystickSpec
import dev.aether.android.bridge.PerfSnapshot
import dev.aether.android.bridge.SessionState
import dev.aether.android.ui.components.PrimaryButton
import dev.aether.android.ui.components.formatKbAsMb
import kotlinx.coroutines.launch
import kotlin.math.min

/**
 * The screen that launches when you press Play.
 *
 * LAYOUT, top to bottom:
 *  - a control strip (world name + state pill, pause/resume/stop, all wired
 *    to the REAL FFI session calls);
 *  - a full-screen region that RESERVES space for the engine's own graphics
 *    surface;
 *  - the REAL touch control layer (joystick + buttons from the active
 *    control profile) which routes aether_send_touch / aether_send_look /
 *    aether_send_move with multi-touch;
 *  - a live perf chip fed by the repository's telemetry ticker.
 *
 * HONESTY CONTRACT (non-negotiable):
 *  - if the native core/engine is unavailable (AETHER_ERR_UNAVAILABLE, or no
 *    libaether_ffi.so), this screen shows a clear "Engine not bundled in
 *    this build" diagnostic and NOTHING is ever simulated;
 *  - the engine creates its wgpu surface on the reserved SurfaceView once
 *    engine integration milestone M2 is wired; until then this screen
 *    exercises the real input pipeline and performance telemetry only.
 */

/** Overlay colors are fixed (not theme-aware): they must stay legible over
 *  arbitrary engine content, in both light and dark system themes. */
private val OverlayAccent = Color(0xFF58C5F0)

@Composable
fun GameSessionScreen(
    worldId: String,
    engineId: Int,
    onExitSession: () -> Unit,
) {
    val repo = AetherRepository
    val state by repo.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val session = state.session

    // Start the session once per (world, engine) entry.
    LaunchedEffect(worldId, engineId) {
        repo.startSession(worldId, engineId)
    }

    // Keep the screen awake while the engine runs.
    KeepScreenOn(enabled = session is SessionState.Starting || session is SessionState.Running)

    // Back behavior: pause first; only a second back (or back while paused /
    // failed / idle) actually stops the session and leaves.
    BackHandler {
        when (session) {
            is SessionState.Running -> scope.launch { repo.pauseSession() }
            else -> {
                scope.launch { repo.stopSession() }
                onExitSession()
            }
        }
    }

    // ------------------------------------------------------------------
    // Honest failure routing (v0.1.1 fix — see the v0.1.0 investigation):
    // v0.1.0 rendered THREE different failure modes as one false
    // "This APK does not include libaether_ffi.so" screen. Each case now
    // gets its own diagnostic carrying the REAL reason:
    //   1. native core failed to load        -> "Native core could not load"
    //      + the actual exception text (never swallowed);
    //   2. engine answered Unavailable         -> "Engine unavailable" + the
    //      engine's own message (e.g. Horizon not vendored / Java engine
    //      runtime not found / still initializing);
    //   3. any other session failure          -> status + reason.
    // ------------------------------------------------------------------
    if (!state.nativeAvailable) {
        NativeCoreNotLoaded(state = state, onExit = onExitSession)
        return
    }
    val failed = session as? SessionState.Failed
    if (failed != null && failed.status == AetherBridge.AETHER_ERR_UNAVAILABLE) {
        EngineUnavailable(state = state, failed = failed, onExit = onExitSession)
        return
    }
    if (failed != null) {
        SessionFailed(state = state, failed = failed, onExit = onExitSession)
        return
    }

    val worldName = state.worlds.firstOrNull { it.id == worldId }?.name ?: worldId

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background),
    ) {
        // ---- Control strip -----------------------------------------------
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .statusBarsPadding()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    worldName,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                )
                Text(
                    sessionStatusLine(session),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            when (session) {
                is SessionState.Running -> TextButton(
                    onClick = { scope.launch { repo.pauseSession() } },
                ) { Text(stringResource(R.string.session_pause)) }
                is SessionState.Paused -> TextButton(
                    onClick = { scope.launch { repo.resumeSession() } },
                ) { Text(stringResource(R.string.session_resume)) }
                else -> {}
            }
            FilledTonalButton(
                onClick = {
                    scope.launch { repo.stopSession() }
                    onExitSession()
                },
            ) {
                Text(stringResource(R.string.session_stop))
            }
        }

        // ---- Engine surface + touch layer ----------------------------------
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .background(Color.Black),
        ) {
            // The engine attaches its wgpu surface (via ANativeWindow) to this
            // SurfaceView once engine integration milestone M2 is wired.
            // Until then the region is RESERVED and renders nothing — this
            // screen exercises the real input pipeline and telemetry only.
            AndroidView(
                factory = { context -> SurfaceView(context) },
                modifier = Modifier.matchParentSize(),
            )

            // The REAL touch control layer (multi-touch, no fake input).
            TouchControlLayer(
                profile = state.activeProfile,
                enabled = session is SessionState.Running,
                modifier = Modifier.matchParentSize(),
            )

            // Live perf chip (bottom-left).
            PerfChip(
                perf = state.perf,
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .padding(12.dp),
            )

            // ---- State overlays -------------------------------------------
            when (session) {
                is SessionState.Starting -> SessionScrim {
                    CircularProgressIndicator(color = Color.White)
                    Spacer(Modifier.height(16.dp))
                    Text(
                        stringResource(R.string.session_state_starting),
                        color = Color.White,
                        style = MaterialTheme.typography.titleMedium,
                    )
                }
                is SessionState.Paused -> SessionScrim {
                    Text(
                        stringResource(R.string.session_paused_overlay),
                        color = Color.White,
                        style = MaterialTheme.typography.titleLarge,
                    )
                    Spacer(Modifier.height(20.dp))
                    PrimaryButton(
                        text = stringResource(R.string.session_resume),
                        onClick = { scope.launch { repo.resumeSession() } },
                    )
                    Spacer(Modifier.height(8.dp))
                    TextButton(
                        onClick = {
                            scope.launch { repo.stopSession() }
                            onExitSession()
                        },
                    ) { Text(stringResource(R.string.session_exit)) }
                }
                is SessionState.Failed -> SessionScrim {
                    Text(
                        stringResource(R.string.session_failed_title),
                        color = Color.White,
                        style = MaterialTheme.typography.titleLarge,
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "${session.status}: ${session.reason}",
                        color = Color.White,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Spacer(Modifier.height(20.dp))
                    PrimaryButton(
                        text = stringResource(R.string.session_exit),
                        onClick = onExitSession,
                    )
                }
                SessionState.Idle -> SessionScrim {
                    Text(
                        stringResource(R.string.session_state_idle),
                        color = Color.White,
                        style = MaterialTheme.typography.titleMedium,
                    )
                    Spacer(Modifier.height(16.dp))
                    PrimaryButton(
                        text = stringResource(R.string.session_exit),
                        onClick = onExitSession,
                    )
                }
                is SessionState.Running -> {}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Diagnostics — honest, each carrying its REAL reason; never a simulated game.
// v0.1.0 showed one false "This APK does not include libaether_ffi.so" screen
// for all three failure classes (the reported v0.1.0 issue).
// ---------------------------------------------------------------------------

@Composable
private fun DiagnosticScaffold(
    title: String,
    onExit: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .padding(32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            title,
            style = MaterialTheme.typography.titleLarge,
            color = MaterialTheme.colorScheme.error,
        )
        Spacer(Modifier.height(12.dp))
        content()
        Spacer(Modifier.height(24.dp))
        PrimaryButton(
            text = stringResource(R.string.session_exit),
            onClick = onExit,
        )
    }
}

/** Case 1 — the native core itself failed to load: show the REAL exception. */
@Composable
private fun NativeCoreNotLoaded(state: AppState, onExit: () -> Unit) {
    DiagnosticScaffold(
        title = stringResource(R.string.native_core_not_loaded_title),
        onExit = onExit,
    ) {
        Text(
            text = stringResource(R.string.native_core_not_loaded_body),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        // The actual exception behind the failure — never swallowed:
        // AetherBridge preserves and logs it (Log.e, full stack) at startup.
        AetherBridge.libraryLoadError?.let { err ->
            Spacer(Modifier.height(8.dp))
            Text(
                text = err,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.error,
            )
        }
        state.coreVersion?.let {
            Spacer(Modifier.height(8.dp))
            Text(
                stringResource(R.string.engine_not_bundled_version_fmt, it),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

/** Case 2 — the engine answered Unavailable: show the engine's own reason. */
@Composable
private fun EngineUnavailable(state: AppState, failed: SessionState.Failed, onExit: () -> Unit) {
    DiagnosticScaffold(
        title = stringResource(R.string.engine_unavailable_title),
        onExit = onExit,
    ) {
        Text(
            text = stringResource(R.string.engine_unavailable_body),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            // The engine's REAL message, e.g. "Horizon upstream not vendored
            // in this build…" or the Java engine's runtime status — carried up
            // through aether_last_error since v0.1.1.
            text = failed.reason,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.error,
        )
        if (state.coreVersion != null) {
            Spacer(Modifier.height(8.dp))
            Text(
                stringResource(R.string.engine_unavailable_core_ok_fmt, state.coreVersion!!),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

/** Case 3 — any other session failure: status + real reason. */
@Composable
private fun SessionFailed(state: AppState, failed: SessionState.Failed, onExit: () -> Unit) {
    DiagnosticScaffold(
        title = stringResource(R.string.session_failed_title),
        onExit = onExit,
    ) {
        Text(
            text = "status ${failed.status} — ${AetherBridge.statusText(failed.status)}",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = failed.reason,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.error,
        )
        if (state.coreVersion != null) {
            Spacer(Modifier.height(8.dp))
            Text(
                stringResource(R.string.engine_not_bundled_version_fmt, state.coreVersion!!),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

// ---------------------------------------------------------------------------
// Touch control layer — the REAL input pipeline
// ---------------------------------------------------------------------------

/**
 * Full-bleed multitouch layer. Routing:
 *  - joystick  -> aether_send_move (clamped unit vector) + visual knob;
 *  - buttons   -> aether_send_touch (START/END at the normalized touch
 *                 position — the core hit-tests the active profile itself);
 *  - anywhere else -> camera look via aether_send_look (normalized deltas).
 */
@Composable
private fun TouchControlLayer(
    profile: ControlProfile?,
    enabled: Boolean,
    modifier: Modifier = Modifier,
) {
    if (profile == null) {
        // No profile loaded (no core): nothing to route — still honest.
        Box(modifier)
        return
    }

    val roles = remember { mutableMapOf<Long, TouchRole>() }
    val lookAnchors = remember { mutableMapOf<Long, Offset>() }
    val knobOffset = remember { mutableStateOf(Offset.Zero) }

    Box(
        modifier = modifier
            .pointerInput(profile, enabled) {
                if (!enabled) return@pointerInput
                // Density is only available on PointerInputScope (the outer
                // receiver), so pixel conversions + viewport size are
                // captured up here once and closed over below.
                val buttonForgivenessPx = 12.dp.toPx()
                val joystickForgivenessPx = 16.dp.toPx()
                val viewport = size
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent()

                        fun normX(px: Float): Float =
                            if (viewport.width > 0) px / viewport.width else 0f

                        fun normY(py: Float): Float =
                            if (viewport.height > 0) py / viewport.height else 0f

                        fun hitRole(pos: Offset): TouchRole {
                            // Buttons first (topmost in draw order = later wins).
                            profile.buttons.forEachIndexed { index, button ->
                                val center = Offset(
                                    (button.x * viewport.width).toFloat(),
                                    (button.y * viewport.height).toFloat(),
                                )
                                val minDim = min(viewport.width, viewport.height).toFloat()
                                val radius =
                                    (button.size * minDim / 2f) + buttonForgivenessPx
                                if ((pos - center).getDistance() <= radius) {
                                    return TouchRole.Button(index)
                                }
                            }
                            profile.joystick?.let { joystick ->
                                val center = Offset(
                                    (joystick.x * viewport.width).toFloat(),
                                    (joystick.y * viewport.height).toFloat(),
                                )
                                val minDim = min(viewport.width, viewport.height).toFloat()
                                val radius = (joystick.size * minDim) + joystickForgivenessPx
                                if ((pos - center).getDistance() <= radius) {
                                    return TouchRole.Joystick
                                }
                            }
                            return TouchRole.Look
                        }

                        event.changes.forEach { change ->
                            val pointerId = change.id.value
                            if (change.pressed && !change.previousPressed) {
                                // ---- Pointer down -------------------------
                                val pos = change.position
                                val role = hitRole(pos)
                                roles[pointerId] = role
                                when (role) {
                                    TouchRole.Joystick -> {
                                        profile.joystick?.let { joystick ->
                                            knobOffset.value = clampedKnob(
                                                pos,
                                                joystick,
                                                viewport,
                                            )
                                        }
                                    }
                                    is TouchRole.Button -> {
                                        AetherRepository.sendTouch(
                                            AetherBridge.AETHER_TOUCH_START,
                                            normX(pos.x),
                                            normY(pos.y),
                                            pointerId,
                                        )
                                    }
                                    TouchRole.Look -> {
                                        lookAnchors[pointerId] = pos
                                    }
                                }
                            } else if (change.pressed) {
                                // ---- Pointer move -------------------------
                                val pos = change.position
                                when (val role = roles[pointerId]) {
                                    TouchRole.Joystick -> {
                                        val joystick = profile.joystick
                                            ?: return@forEach
                                        val knob = clampedKnob(pos, joystick, viewport)
                                        knobOffset.value = knob
                                        val radius = joystickRadiusPx(joystick, viewport)
                                        val vector = clampToUnitCircle(
                                            knob.x / radius,
                                            knob.y / radius,
                                        )
                                        AetherRepository.sendMove(vector.first, vector.second)
                                    }
                                    is TouchRole.Button -> {
                                        // Static buttons: drags are ignored.
                                    }
                                    TouchRole.Look -> {
                                        val previous = lookAnchors[pointerId]
                                            ?: change.previousPosition
                                        lookAnchors[pointerId] = pos
                                        AetherRepository.sendLook(
                                            normX(pos.x - previous.x),
                                            normY(pos.y - previous.y),
                                        )
                                    }
                                    null -> {}
                                }
                            } else if (change.previousPressed) {
                                // ---- Pointer up ---------------------------
                                val pos = change.position
                                when (val role = roles.remove(pointerId)) {
                                    TouchRole.Joystick -> {
                                        knobOffset.value = Offset.Zero
                                        AetherRepository.sendMove(0f, 0f)
                                    }
                                    is TouchRole.Button -> {
                                        AetherRepository.sendTouch(
                                            AetherBridge.AETHER_TOUCH_END,
                                            normX(pos.x),
                                            normY(pos.y),
                                            pointerId,
                                        )
                                    }
                                    TouchRole.Look -> lookAnchors.remove(pointerId)
                                    null -> {}
                                }
                            }
                        }
                    }
                }
            },
    ) {
        Canvas(Modifier.matchParentSize()) {
            drawPlayControls(profile = profile, knob = knobOffset.value)
        }
    }
}

/** Role of an active pointer while it is down. */
private sealed interface TouchRole {
    data object Joystick : TouchRole
    data object Look : TouchRole
    data class Button(val index: Int) : TouchRole
}

// ---------------------------------------------------------------------------
// Geometry helpers (normalized profile space <-> pixels)
// ---------------------------------------------------------------------------

private fun joystickCenterPx(joystick: JoystickSpec, viewport: IntSize): Offset =
    Offset(
        (joystick.x * viewport.width).toFloat(),
        (joystick.y * viewport.height).toFloat(),
    )

private fun joystickRadiusPx(joystick: JoystickSpec, viewport: IntSize): Float {
    val minDim = min(viewport.width, viewport.height).toFloat()
    return (joystick.size * minDim).coerceAtLeast(1.0).toFloat()
}

private fun clampedKnob(
    position: Offset,
    joystick: JoystickSpec,
    viewport: IntSize,
): Offset {
    val center = joystickCenterPx(joystick, viewport)
    val radius = joystickRadiusPx(joystick, viewport)
    val delta = position - center
    val length = delta.getDistance()
    return if (length > radius && length > 0f) delta * (radius / length) else delta
}

private fun clampToUnitCircle(x: Float, y: Float): Pair<Float, Float> {
    val length = kotlin.math.sqrt(x * x + y * y)
    if (length <= 1f || length == 0f) return x to y
    return (x / length) to (y / length)
}

// ---------------------------------------------------------------------------
// Visuals
// ---------------------------------------------------------------------------

private fun DrawScope.drawPlayControls(profile: ControlProfile, knob: Offset) {
    val minDim = min(size.width, size.height)

    // Joystick base + knob + ring.
    profile.joystick?.let { joystick ->
        val center = Offset(
            (joystick.x * size.width).toFloat(),
            (joystick.y * size.height).toFloat(),
        )
        val radius = (joystick.size * minDim).toFloat()
        drawCircle(color = Color.White.copy(alpha = 0.10f), radius = radius, center = center)
        drawCircle(
            color = Color.White.copy(alpha = 0.35f),
            radius = radius,
            center = center,
            style = Stroke(width = 3f),
        )
        drawCircle(
            color = Color.White.copy(alpha = 0.55f),
            radius = radius * 0.38f,
            center = center + knob,
        )
        drawNativeLabel("Move", center)
    }

    // Buttons.
    profile.buttons.forEach { button ->
        val center = Offset(
            (button.x * size.width).toFloat(),
            (button.y * size.height).toFloat(),
        )
        val radius = (button.size * minDim / 2).toFloat()
        val alpha = button.opacity.toFloat().coerceIn(0.15f, 1f)
        val fill = Color.White.copy(alpha = alpha * 0.30f)
        if (button.shape == ButtonShape.Circle) {
            drawCircle(color = fill, radius = radius, center = center)
            drawCircle(
                color = OverlayAccent.copy(alpha = alpha),
                radius = radius,
                center = center,
                style = Stroke(width = 2.5f),
            )
        } else {
            drawRoundRect(
                color = fill,
                topLeft = Offset(center.x - radius, center.y - radius),
                size = Size(radius * 2, radius * 2),
                cornerRadius = CornerRadius(radius * 0.3f),
            )
            drawRoundRect(
                color = OverlayAccent.copy(alpha = alpha),
                topLeft = Offset(center.x - radius, center.y - radius),
                size = Size(radius * 2, radius * 2),
                cornerRadius = CornerRadius(radius * 0.3f),
                style = Stroke(width = 2.5f),
            )
        }
        drawNativeLabel((button.label ?: "").ifBlank { button.action }, center)
    }
}

private fun DrawScope.drawNativeLabel(text: String, center: Offset) {
    val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
        color = android.graphics.Color.WHITE
        textAlign = android.graphics.Paint.Align.CENTER
        textSize = 14f * density
    }
    drawContext.canvas.nativeCanvas.drawText(
        text,
        center.x,
        center.y + paint.textSize / 3f,
        paint,
    )
}

// ---------------------------------------------------------------------------
// Small session UI atoms
// ---------------------------------------------------------------------------

@Composable
private fun SessionScrim(content: @Composable () -> Unit) {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.62f)),
        contentAlignment = Alignment.Center,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            content()
        }
    }
}

@Composable
private fun PerfChip(perf: PerfSnapshot?, modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(50),
        color = Color.Black.copy(alpha = 0.55f),
    ) {
        Text(
            text = if (perf == null) {
                stringResource(R.string.session_perf_pending)
            } else {
                stringResource(
                    R.string.session_perf_fmt,
                    perf.fps,
                    perf.frameTimeMsAvg,
                    formatKbAsMb(perf.rssKb),
                )
            },
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
            color = Color.White,
            style = MaterialTheme.typography.labelMedium,
        )
    }
}

@Composable
private fun sessionStatusLine(session: SessionState): String = when (session) {
    SessionState.Idle -> stringResource(R.string.session_state_idle)
    is SessionState.Starting -> stringResource(R.string.session_state_starting)
    is SessionState.Running -> session.engineName
    is SessionState.Paused -> stringResource(R.string.session_state_paused)
    is SessionState.Failed -> stringResource(R.string.session_state_failed)
}

@Composable
private fun KeepScreenOn(enabled: Boolean) {
    val view = LocalView.current
    DisposableEffect(enabled) {
        if (enabled) view.keepScreenOn = true
        onDispose {
            if (enabled) view.keepScreenOn = false
        }
    }
}
