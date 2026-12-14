package dev.aether.android.screens

import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.material.icons.automirrored.outlined.List
import androidx.compose.material.icons.outlined.Build
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.bridge.AetherSettings
import dev.aether.android.bridge.Handedness
import dev.aether.android.ui.components.SectionCard
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.Locale

/**
 * General settings hub: audio, input, diagnostics. Every change live-saves
 * through aether_save_settings (via the repository). Graphics has its own
 * screen (GraphicsSettingsScreen); touch controls live in ControlsEditorScreen.
 */
@Composable
fun GameSettingsScreen(
    onBack: () -> Unit,
    onOpenGraphics: () -> Unit,
    onOpenControls: () -> Unit,
    onOpenPerformance: () -> Unit,
) {
    val state by AetherRepository.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()

    val savedMessage = stringResource(R.string.settings_saved)
    var feedback by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(feedback) {
        if (feedback != null) {
            delay(2000)
            feedback = null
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
                stringResource(R.string.settings_title),
                style = MaterialTheme.typography.titleLarge,
            )
        }

        val settings = state.settings
        if (settings == null) {
            // Core still booting (or absent): honest placeholder, no fake UI.
            Column(
                modifier = Modifier.padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Text(
                    stringResource(R.string.loading_core),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (!state.nativeAvailable) {
                    Text(
                        stringResource(R.string.core_unavailable),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.error,
                    )
                }
            }
            return@Column
        }

        // Local editable draft — committed to the core on change-finish.
        var draft by remember(settings) { mutableStateOf(settings) }

        fun save(newDraft: AetherSettings) {
            draft = newDraft
            scope.launch {
                AetherRepository.saveSettings(newDraft)
                feedback = savedMessage
            }
        }

        Column(
            modifier = Modifier.padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // ---- Audio ---------------------------------------------------
            SectionCard(title = stringResource(R.string.settings_section_audio)) {
                SettingSlider(
                    label = stringResource(R.string.settings_master_volume),
                    initial = (draft.audio.master ?: 1.0).toFloat(),
                    valueRange = 0f..1f,
                    format = { volumeLabel(it) },
                    onCommit = { value ->
                        save(draft.copy(audio = draft.audio.copy(master = value.toDouble())))
                    },
                )
            }

            // ---- Input ---------------------------------------------------
            SectionCard(title = stringResource(R.string.settings_section_input)) {
                SettingSlider(
                    label = stringResource(R.string.settings_sensitivity),
                    initial = draft.input.sensitivity.toFloat(),
                    valueRange = 0.1f..3f,
                    format = { multiplierLabel(it.toDouble()) },
                    onCommit = { value ->
                        save(draft.copy(input = draft.input.copy(sensitivity = value.toDouble())))
                    },
                )
                Spacer(Modifier.height(8.dp))
                SettingSwitchRow(
                    label = stringResource(R.string.settings_invert_y),
                    checked = draft.input.invertY,
                    onCheckedChange = { checked ->
                        save(draft.copy(input = draft.input.copy(invertY = checked)))
                    },
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    stringResource(R.string.settings_handedness),
                    style = MaterialTheme.typography.labelLarge,
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(
                        selected = !draft.input.leftHanded,
                        onClick = {
                            save(draft.copy(input = draft.input.copy(handedness = Handedness.Right)))
                        },
                        label = { Text(stringResource(R.string.settings_right)) },
                    )
                    FilterChip(
                        selected = draft.input.leftHanded,
                        onClick = {
                            save(draft.copy(input = draft.input.copy(handedness = Handedness.Left)))
                        },
                        label = { Text(stringResource(R.string.settings_left)) },
                    )
                }
            }

            // ---- Diagnostics ----------------------------------------------
            SectionCard(title = stringResource(R.string.settings_section_diagnostics)) {
                SettingSwitchRow(
                    label = stringResource(R.string.settings_perf_overlay),
                    checked = draft.diagnostics.performanceOverlay,
                    onCheckedChange = { checked ->
                        save(
                            draft.copy(
                                diagnostics = draft.diagnostics.copy(performanceOverlay = checked),
                            ),
                        )
                    },
                )
            }

            // ---- More ------------------------------------------------------
            SectionCard(title = stringResource(R.string.settings_more_title)) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SettingLinkRow(
                        icon = { Icon(Icons.Outlined.Build, contentDescription = null) },
                        label = stringResource(R.string.settings_open_graphics),
                        onClick = onOpenGraphics,
                    )
                    SettingLinkRow(
                        icon = { Icon(Icons.AutoMirrored.Outlined.List, contentDescription = null) },
                        label = stringResource(R.string.settings_open_controls),
                        onClick = onOpenControls,
                    )
                    SettingLinkRow(
                        icon = { Icon(Icons.Outlined.Refresh, contentDescription = null) },
                        label = stringResource(R.string.settings_open_performance),
                        onClick = onOpenPerformance,
                    )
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
}

// ---------------------------------------------------------------------------
// Small private building blocks (kept local and deliberately simple)
// ---------------------------------------------------------------------------

/**
 * A slider with a live local value that only commits (live-saves) when the
 * user releases the thumb — keeps FFI traffic low while dragging.
 */
@Composable
private fun SettingSlider(
    label: String,
    initial: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    format: (Float) -> String,
    onCommit: (Float) -> Unit,
) {
    var local by remember(initial) { mutableStateOf(initial.coerceIn(valueRange.start, valueRange.endInclusive)) }
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                label,
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.weight(1f),
            )
            Text(
                format(local),
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.primary,
            )
        }
        Slider(
            value = local,
            onValueChange = { local = it },
            onValueChangeFinished = { onCommit(local) },
            valueRange = valueRange,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun SettingSwitchRow(
    label: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            label,
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.weight(1f),
        )
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun SettingLinkRow(
    icon: @Composable () -> Unit,
    label: String,
    onClick: () -> Unit,
) {
    OutlinedButton(
        onClick = onClick,
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp),
    ) {
        icon()
        Spacer(Modifier.width(8.dp))
        Text(label)
    }
}

/** "60%" style volume labels (technical value, not copy). */
private fun volumeLabel(fraction: Float): String =
    String.format(Locale.US, "%d%%", (fraction * 100).toInt())

/** "x1.20" style sensitivity labels. */
private fun multiplierLabel(value: Double): String =
    String.format(Locale.US, "x%.2f", value)
