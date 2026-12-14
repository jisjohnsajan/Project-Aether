package dev.aether.android.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherBridge
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.bridge.ButtonShape
import dev.aether.android.bridge.ButtonSpec
import dev.aether.android.bridge.ControlProfile
import dev.aether.android.bridge.ControlProfileDefaults
import dev.aether.android.bridge.JoystickSpec
import dev.aether.android.bridge.ProfileIssueKind
import dev.aether.android.bridge.mirrored
import dev.aether.android.ui.components.PillTone
import dev.aether.android.ui.components.PrimaryButton
import dev.aether.android.ui.components.SectionCard
import dev.aether.android.ui.components.StatusPill
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.math.min

/**
 * THE KEY SCREEN: the live touch-control layout editor.
 *
 *  - the active ControlProfile renders on a full-width Canvas in the SAME
 *    normalized coordinate space the engine hit-tests (see ControlProfile);
 *  - buttons/joystick are dragged with one finger (custom pointer loop — no
 *    slop, so pixel-precise placement);
 *  - the selected control gets a fine-tuning panel: action reassignment,
 *    position/size/opacity sliders, shape toggle, label text;
 *  - resize is slider-based (pinch would fight the drag handler — chosen
 *    deliberately, see design notes in the project docs);
 *  - handedness toggle mirrors every x coordinate;
 *  - Save/Reset go through the REAL core FFI (aether_save_control_profile /
 *    aether_reset_control_profile), with required-action validation surfaced
 *    before saving.
 */
@Composable
fun ControlsEditorScreen(onBack: () -> Unit) {
    val state by AetherRepository.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()

    // Keyed on the repository's active profile: reloads after bootstrap,
    // save, or reset — while local edits (no repository change) persist.
    var profile by remember(state.activeProfile) {
        mutableStateOf(state.activeProfile ?: ControlProfileDefaults.defaultProfile())
    }
    var selected by remember { mutableStateOf<ControlSelection?>(null) }
    var showResetDialog by remember { mutableStateOf(false) }
    var showActionDialog by remember { mutableStateOf(false) }
    var feedback by remember { mutableStateOf<String?>(null) }

    val savedMessage = stringResource(R.string.controls_saved)
    val resetMessage = stringResource(R.string.controls_reset_done)
    LaunchedEffect(feedback) {
        if (feedback != null) {
            delay(2500)
            feedback = null
        }
    }

    val issues = profile.validate()

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState()),
    ) {
        // ---- Header ------------------------------------------------------
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 20.dp, top = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    Icons.AutoMirrored.Outlined.ArrowBack,
                    contentDescription = stringResource(R.string.action_back),
                )
            }
            Text(
                stringResource(R.string.controls_title),
                style = MaterialTheme.typography.titleLarge,
            )
        }

        Column(
            modifier = Modifier.padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // ---- The live layout canvas -----------------------------------
            Text(
                stringResource(R.string.controls_editor_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            val accent = MaterialTheme.colorScheme.primary
            val outline = MaterialTheme.colorScheme.outlineVariant
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(340.dp)
                    .clip(RoundedCornerShape(20.dp))
                    .border(
                        width = 1.dp,
                        color = MaterialTheme.colorScheme.outline,
                        shape = RoundedCornerShape(20.dp),
                    )
                    .background(MaterialTheme.colorScheme.surfaceVariant)
                    .pointerInput(profile) {
                        // Density/size come from PointerInputScope (the outer
                        // receiver) — capture them once before the gesture loop.
                        val buttonForgivenessPx = 12.dp.toPx()
                        val joystickForgivenessPx = 16.dp.toPx()
                        val viewport = size
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            // Tap on empty space deselects.
                            selected = hitTestControl(
                                position = down.position,
                                profile = profile,
                                size = viewport,
                                buttonForgivenessPx = buttonForgivenessPx,
                                joystickForgivenessPx = joystickForgivenessPx,
                            )
                            var last = down.position
                            while (true) {
                                val event = awaitPointerEvent()
                                val change = event.changes
                                    .firstOrNull { it.id == down.id } ?: break
                                if (!change.pressed) break
                                val position = change.position
                                val delta = position - last
                                last = position
                                val selection = selected
                                if (selection != null &&
                                    (delta.x != 0f || delta.y != 0f)
                                ) {
                                    profile = profile.moveBy(selection, delta, viewport)
                                }
                                change.consume()
                            }
                        }
                    },
            ) {
                Canvas(Modifier.matchParentSize()) {
                    drawProfileControls(
                        profile = profile,
                        selected = selected,
                        accent = accent,
                        outline = outline,
                    )
                }
            }

            // ---- Validation issues -----------------------------------------
            if (issues.isNotEmpty()) {
                SectionCard(title = stringResource(R.string.controls_validation_title)) {
                    issues.forEach { issue ->
                        Text(
                            text = when (issue.kind) {
                                ProfileIssueKind.MissingAction -> stringResource(
                                    R.string.controls_missing_action_fmt,
                                    issue.detail,
                                )
                                ProfileIssueKind.OutOfRange -> stringResource(
                                    R.string.controls_invalid_range_fmt,
                                    issue.detail,
                                )
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                }
            }

            // ---- Global profile settings -----------------------------------
            SectionCard(title = stringResource(R.string.controls_globals_title)) {
                Text(
                    stringResource(R.string.settings_handedness),
                    style = MaterialTheme.typography.labelLarge,
                )
                Spacer(Modifier.height(8.dp))
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    StatusPill(
                        text = profile.handedness.name,
                        tone = PillTone.Info,
                    )
                    Spacer(Modifier.weight(1f))
                    OutlinedButton(
                        onClick = { profile = profile.mirrored() },
                        modifier = Modifier.height(44.dp),
                    ) {
                        Text(stringResource(R.string.controls_flip_layout))
                    }
                }
                Spacer(Modifier.height(16.dp))
                EditSlider(
                    label = stringResource(R.string.controls_sensitivity),
                    value = profile.sensitivity.toFloat(),
                    valueRange = 0.1f..3f,
                    valueLabel = String.format(Locale.US, "x%.2f", profile.sensitivity),
                ) { value ->
                    profile = profile.copy(sensitivity = value.toDouble())
                }
            }

            // ---- Selected-control panel -------------------------------------
            val buttonSelection = selected as? ControlSelection.Button
            val selectedButtonSpec = buttonSelection
                ?.let { selection -> profile.buttons.getOrNull(selection.index) }
            when {
                selected is ControlSelection.Joystick -> JoystickPanel(
                    joystick = profile.joystick,
                    onChange = { spec -> profile = profile.copy(joystick = spec) },
                )
                selectedButtonSpec != null && buttonSelection != null -> ButtonPanel(
                    button = selectedButtonSpec,
                    showActionDialog = { showActionDialog = true },
                    onChange = { spec ->
                        profile = profile.copy(
                            buttons = profile.buttons.toMutableList()
                                .also { it[buttonSelection.index] = spec },
                        )
                    },
                )
                else -> Text(
                    stringResource(R.string.controls_none_selected),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }

            // ---- Save / reset ------------------------------------------------
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                PrimaryButton(
                    text = stringResource(R.string.controls_save_profile),
                    onClick = {
                        scope.launch {
                            when (val r = AetherRepository.saveControlProfile(profile)) {
                                is AetherBridge.AetherResult.Success -> feedback = savedMessage
                                is AetherBridge.AetherResult.Err ->
                                    feedback = "${r.status}: ${r.message}"
                            }
                        }
                    },
                    enabled = issues.isEmpty() && state.nativeAvailable,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedButton(
                    onClick = { showResetDialog = true },
                    enabled = state.nativeAvailable,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp),
                ) {
                    Text(stringResource(R.string.controls_reset_profile))
                }
            }

            feedback?.let { msg ->
                Text(
                    msg,
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
            }
        }
    }

    // ---- Reset confirmation ----------------------------------------------
    if (showResetDialog) {
        AlertDialog(
            onDismissRequest = { showResetDialog = false },
            title = { Text(stringResource(R.string.controls_reset_confirm_title)) },
            text = { Text(stringResource(R.string.controls_reset_confirm_body)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        showResetDialog = false
                        scope.launch {
                            when (val r = AetherRepository.resetControlProfile(profile.name)) {
                                is AetherBridge.AetherResult.Success -> {
                                    selected = null
                                    feedback = resetMessage
                                }
                                is AetherBridge.AetherResult.Err ->
                                    feedback = "${r.status}: ${r.message}"
                            }
                        }
                    },
                ) {
                    Text(stringResource(R.string.action_confirm))
                }
            },
            dismissButton = {
                TextButton(onClick = { showResetDialog = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }

    // ---- Action reassign dialog --------------------------------------------
    if (showActionDialog && selected is ControlSelection.Button) {
        val buttonIndex = (selected as ControlSelection.Button).index
        val currentAction = profile.buttons.getOrNull(buttonIndex)?.action ?: ""
        AlertDialog(
            onDismissRequest = { showActionDialog = false },
            title = { Text(stringResource(R.string.controls_reassign)) },
            text = {
                Column {
                    ControlProfileDefaults.AVAILABLE_ACTIONS.forEach { action ->
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 4.dp),
                        ) {
                            RadioButton(
                                selected = action == currentAction,
                                onClick = {
                                    showActionDialog = false
                                    profile.buttons.getOrNull(buttonIndex)?.let { spec ->
                                        profile = profile.copy(
                                            buttons = profile.buttons.toMutableList()
                                                .also { it[buttonIndex] = spec.copy(action = action) },
                                        )
                                    }
                                },
                            )
                            Text(action, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showActionDialog = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }
}

// ---------------------------------------------------------------------------
// Selection model + geometry helpers
// ---------------------------------------------------------------------------

/** Which control on the canvas is currently selected for fine-tuning. */
private sealed interface ControlSelection {
    data class Button(val index: Int) : ControlSelection
    data object Joystick : ControlSelection
}

/** Hit-tests in the same normalized space the core hit-tests. */
private fun hitTestControl(
    position: Offset,
    profile: ControlProfile,
    size: IntSize,
    buttonForgivenessPx: Float,
    joystickForgivenessPx: Float,
): ControlSelection? {
    val minDim = min(size.width, size.height).toFloat()
    // Topmost first: later entries draw above earlier ones.
    for (index in profile.buttons.indices.reversed()) {
        val button = profile.buttons[index]
        val center = Offset(
            (button.x * size.width).toFloat(),
            (button.y * size.height).toFloat(),
        )
        val radius = (button.size * minDim / 2f) + buttonForgivenessPx
        if ((position - center).getDistance() <= radius) {
            return ControlSelection.Button(index)
        }
    }
    profile.joystick?.let { joystick ->
        val center = Offset(
            (joystick.x * size.width).toFloat(),
            (joystick.y * size.height).toFloat(),
        )
        val radius = (joystick.size * minDim) + joystickForgivenessPx
        if ((position - center).getDistance() <= radius) {
            return ControlSelection.Joystick
        }
    }
    return null
}

/** Moves the selected control by a pixel delta, normalized + clamped. */
private fun ControlProfile.moveBy(
    selection: ControlSelection,
    delta: Offset,
    size: IntSize,
): ControlProfile {
    val dx = if (size.width > 0) delta.x / size.width else 0.0
    val dy = if (size.height > 0) delta.y / size.height else 0.0
    return when (selection) {
        is ControlSelection.Button -> {
            val buttons = buttons.toMutableList()
            val spec = buttons[selection.index]
            buttons[selection.index] = spec.copy(
                x = (spec.x + dx).coerceIn(0.0, 1.0),
                y = (spec.y + dy).coerceIn(0.0, 1.0),
            )
            copy(buttons = buttons)
        }
        is ControlSelection.Joystick -> copy(
            joystick = joystick?.let { spec ->
                spec.copy(
                    x = (spec.x + dx).coerceIn(0.0, 1.0),
                    y = (spec.y + dy).coerceIn(0.0, 1.0),
                )
            },
        )
    }
}

// ---------------------------------------------------------------------------
// Canvas rendering
// ---------------------------------------------------------------------------

private fun DrawScope.drawProfileControls(
    profile: ControlProfile,
    selected: ControlSelection?,
    accent: Color,
    outline: Color,
) {
    val minDim = min(size.width, size.height)

    // Joystick base + knob.
    profile.joystick?.let { joystick ->
        val center = Offset(
            (joystick.x * size.width).toFloat(),
            (joystick.y * size.height).toFloat(),
        )
        val radius = (joystick.size * minDim).toFloat()
        drawCircle(color = Color.White.copy(alpha = 0.10f), radius = radius, center = center)
        drawCircle(
            color = Color.White.copy(alpha = 0.45f),
            radius = radius * 0.40f,
            center = center,
        )
        drawCircle(
            color = if (selected is ControlSelection.Joystick) accent else Color.White.copy(alpha = 0.55f),
            radius = radius,
            center = center,
            style = Stroke(width = if (selected is ControlSelection.Joystick) 4f else 2f),
        )
        drawLabel("Move", center, radius)
    }

    // Buttons.
    profile.buttons.forEachIndexed { index, button ->
        val center = Offset(
            (button.x * size.width).toFloat(),
            (button.y * size.height).toFloat(),
        )
        val radius = (button.size * minDim / 2).toFloat()
        val fill = Color.White.copy(alpha = (button.opacity * 0.45f).coerceIn(0.05f, 1f))
        val isSelected = selected is ControlSelection.Button && selected.index == index
        if (button.shape == ButtonShape.Circle) {
            drawCircle(color = fill, radius = radius, center = center)
        } else {
            drawRoundRect(
                color = fill,
                topLeft = Offset(center.x - radius, center.y - radius),
                size = Size(radius * 2, radius * 2),
                cornerRadius = CornerRadius(radius * 0.35f),
            )
        }
        drawCircle(
            color = if (isSelected) accent else Color.White.copy(alpha = 0.6f),
            radius = radius,
            center = center,
            style = Stroke(width = if (isSelected) 4f else 2f),
        ) // selection ring (invisible stroke around rect buttons keeps hit parity)
        drawLabel(button.label.ifBlank { button.action }, center, radius)
    }
}

/** Labels via the native canvas — Compose Canvas has no text primitive. */
private fun DrawScope.drawLabel(text: String, center: Offset, radius: Float) {
    val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
        color = android.graphics.Color.WHITE
        textAlign = android.graphics.Paint.Align.CENTER
        textSize = (radius * 0.9f).coerceAtLeast(10f)
    }
    drawContext.canvas.nativeCanvas.drawText(
        text,
        center.x,
        center.y + paint.textSize / 3f,
        paint,
    )
}

// ---------------------------------------------------------------------------
// Fine-tuning panels
// ---------------------------------------------------------------------------

@Composable
private fun JoystickPanel(
    joystick: JoystickSpec?,
    onChange: (JoystickSpec?) -> Unit,
) {
    SectionCard(title = stringResource(R.string.controls_selected_joystick)) {
        if (joystick == null) {
            Text(stringResource(R.string.controls_joystick_missing))
            return@SectionCard
        }
        EditSlider(
            label = stringResource(R.string.controls_position_x),
            value = joystick.x.toFloat(),
            valueRange = 0f..1f,
            valueLabel = fractionLabel(joystick.x),
        ) { value -> onChange(joystick.copy(x = value.toDouble())) }

        EditSlider(
            label = stringResource(R.string.controls_position_y),
            value = joystick.y.toFloat(),
            valueRange = 0f..1f,
            valueLabel = fractionLabel(joystick.y),
        ) { value -> onChange(joystick.copy(y = value.toDouble())) }

        EditSlider(
            label = stringResource(R.string.controls_size),
            value = joystick.size.toFloat(),
            valueRange = 0.06f..0.35f,
            valueLabel = fractionLabel(joystick.size),
        ) { value -> onChange(joystick.copy(size = value.toDouble())) }

        EditSlider(
            label = stringResource(R.string.controls_deadzone),
            value = joystick.deadzone.toFloat(),
            valueRange = 0.05f..0.30f,
            valueLabel = fractionLabel(joystick.deadzone),
        ) { value -> onChange(joystick.copy(deadzone = value.toDouble())) }
    }
}

@Composable
private fun ButtonPanel(
    button: ButtonSpec,
    showActionDialog: () -> Unit,
    onChange: (ButtonSpec) -> Unit,
) {
    SectionCard(title = stringResource(R.string.controls_selected_button, button.action)) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                stringResource(R.string.controls_action),
                style = MaterialTheme.typography.labelLarge,
                modifier = Modifier.weight(1f),
            )
            OutlinedButton(onClick = showActionDialog, modifier = Modifier.height(44.dp)) {
                Text(stringResource(R.string.controls_reassign))
            }
        }
        Spacer(Modifier.height(12.dp))

        EditSlider(
            label = stringResource(R.string.controls_position_x),
            value = button.x.toFloat(),
            valueRange = 0f..1f,
            valueLabel = fractionLabel(button.x),
        ) { value -> onChange(button.copy(x = value.toDouble())) }

        EditSlider(
            label = stringResource(R.string.controls_position_y),
            value = button.y.toFloat(),
            valueRange = 0f..1f,
            valueLabel = fractionLabel(button.y),
        ) { value -> onChange(button.copy(y = value.toDouble())) }

        EditSlider(
            label = stringResource(R.string.controls_size),
            value = button.size.toFloat(),
            valueRange = 0.04f..0.25f,
            valueLabel = fractionLabel(button.size),
        ) { value -> onChange(button.copy(size = value.toDouble())) }

        EditSlider(
            label = stringResource(R.string.controls_opacity),
            value = button.opacity.toFloat(),
            valueRange = 0.2f..1f,
            valueLabel = String.format(Locale.US, "%d%%", (button.opacity * 100).toInt()),
        ) { value -> onChange(button.copy(opacity = value.toDouble())) }

        Spacer(Modifier.height(8.dp))
        Text(
            stringResource(R.string.controls_shape),
            style = MaterialTheme.typography.labelLarge,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(
                selected = button.shape == ButtonShape.Circle,
                onClick = { onChange(button.copy(shape = ButtonShape.Circle)) },
                label = { Text(stringResource(R.string.controls_shape_circle)) },
            )
            FilterChip(
                selected = button.shape == ButtonShape.Rect,
                onClick = { onChange(button.copy(shape = ButtonShape.Rect)) },
                label = { Text(stringResource(R.string.controls_shape_rect)) },
            )
        }
        Spacer(Modifier.height(12.dp))
        OutlinedTextField(
            value = button.label,
            onValueChange = { onChange(button.copy(label = it.take(12))) },
            label = { Text(stringResource(R.string.controls_label)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** Slider that live-updates the profile (editor context: no commit dance). */
@Composable
private fun EditSlider(
    label: String,
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    valueLabel: String,
    onChange: (Float) -> Unit,
) {
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                label,
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.weight(1f),
            )
            Text(
                valueLabel,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.primary,
            )
        }
        Slider(
            value = value.coerceIn(valueRange.start, valueRange.endInclusive),
            onValueChange = onChange,
            valueRange = valueRange,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

private fun fractionLabel(value: Double): String =
    String.format(Locale.US, "%.2f", value)
