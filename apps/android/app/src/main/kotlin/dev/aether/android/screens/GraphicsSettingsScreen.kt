package dev.aether.android.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import dev.aether.android.bridge.GraphicsPreset
import dev.aether.android.bridge.ParticlesMode
import dev.aether.android.ui.components.SectionCard
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Graphics settings: render distance (2..32 chunks), resolution scale
 * (0.5..1.0), FPS limit (30/60/120/unlimited), preset picker, particles,
 * entity distance, V-Sync. All live-saved via aether_save_settings.
 *
 * Null settings fields mean "engine default"; committing a slider converts
 * them to explicit values (render distance default displays as 8 chunks,
 * resolution/entity default as 1.0).
 */
@Composable
fun GraphicsSettingsScreen(onBack: () -> Unit) {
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
                stringResource(R.string.graphics_title),
                style = MaterialTheme.typography.titleLarge,
            )
        }

        val settings = state.settings
        if (settings == null) {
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
            // ---- Render distance -------------------------------------------
            SectionCard(
                title = stringResource(R.string.graphics_render_distance),
                subtitle = stringResource(R.string.graphics_render_distance_hint),
            ) {
                ChipSlider(
                    initial = (draft.graphics.renderDistance ?: 8).toFloat(),
                    valueRange = 2f..32f,
                    steps = 29,
                    label = { chunks ->
                        stringResource(R.string.graphics_render_distance_fmt, chunks.toInt())
                    },
                    onCommit = { value ->
                        save(draft.copy(graphics = draft.graphics.copy(renderDistance = value.toInt())))
                    },
                )
            }

            // ---- Resolution scale -------------------------------------------
            SectionCard(title = stringResource(R.string.graphics_resolution_scale)) {
                ChipSlider(
                    initial = (draft.graphics.resolutionScale ?: 1.0).toFloat(),
                    valueRange = 0.5f..1f,
                    steps = 9,
                    label = { scale ->
                        stringResource(R.string.graphics_resolution_scale_fmt, (scale * 100).toInt())
                    },
                    onCommit = { value ->
                        save(draft.copy(graphics = draft.graphics.copy(resolutionScale = value.toDouble())))
                    },
                )
            }

            // ---- FPS limit -----------------------------------------------------
            SectionCard(title = stringResource(R.string.graphics_fps_limit)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(30, 60, 120).forEach { limit ->
                        FilterChip(
                            selected = draft.graphics.fpsLimit == limit,
                            onClick = {
                                save(draft.copy(graphics = draft.graphics.copy(fpsLimit = limit)))
                            },
                            label = { Text(limit.toString()) },
                        )
                    }
                    FilterChip(
                        selected = draft.graphics.fpsLimit == null,
                        onClick = {
                            save(draft.copy(graphics = draft.graphics.copy(fpsLimit = null)))
                        },
                        label = { Text(stringResource(R.string.graphics_fps_unlimited)) },
                    )
                }
            }

            // ---- Preset ---------------------------------------------------------
            SectionCard(title = stringResource(R.string.graphics_preset)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    GraphicsPreset.entries.forEach { preset ->
                        FilterChip(
                            selected = draft.graphics.graphicsPreset == preset,
                            onClick = {
                                save(draft.copy(graphics = draft.graphics.copy(graphicsPreset = preset)))
                            },
                            label = { Text(presetLabel(preset)) },
                        )
                    }
                }
            }

            // ---- V-Sync ----------------------------------------------------------
            SectionCard(title = stringResource(R.string.graphics_vsync)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        stringResource(R.string.graphics_vsync),
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.weight(1f),
                    )
                    Switch(
                        checked = draft.graphics.vsync,
                        onCheckedChange = { checked ->
                            save(draft.copy(graphics = draft.graphics.copy(vsync = checked)))
                        },
                    )
                }
            }

            // ---- Particles -------------------------------------------------------
            SectionCard(title = stringResource(R.string.graphics_particles)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ParticlesMode.entries.forEach { mode ->
                        FilterChip(
                            selected = draft.graphics.particles == mode,
                            onClick = {
                                save(draft.copy(graphics = draft.graphics.copy(particles = mode)))
                            },
                            label = { Text(particlesLabel(mode)) },
                        )
                    }
                }
            }

            // ---- Entity distance ---------------------------------------------------
            SectionCard(title = stringResource(R.string.graphics_entity_distance)) {
                ChipSlider(
                    initial = (draft.graphics.entityDistance ?: 1.0).toFloat(),
                    valueRange = 0.5f..1f,
                    steps = 9,
                    label = { fraction ->
                        stringResource(
                            R.string.graphics_entity_distance_fmt,
                            (fraction * 100).toInt(),
                        )
                    },
                    onCommit = { value ->
                        save(draft.copy(graphics = draft.graphics.copy(entityDistance = value.toDouble())))
                    },
                )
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
// Private helpers
// ---------------------------------------------------------------------------

/**
 * Discrete slider with a live local value; commits (live-saves) only on
 * release. Shared by GameSettingsScreen-like flows via duplication on
 * purpose (tiny, self-contained screens beat premature abstraction).
 */
@Composable
private fun ChipSlider(
    initial: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    steps: Int,
    label: @Composable (Float) -> String,
    onCommit: (Float) -> Unit,
) {
    var local by remember(initial) {
        mutableStateOf(initial.coerceIn(valueRange.start, valueRange.endInclusive))
    }
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                label(local),
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(bottom = 4.dp),
            )
        }
        Slider(
            value = local,
            onValueChange = { local = it },
            onValueChangeFinished = { onCommit(local) },
            valueRange = valueRange,
            steps = steps,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun presetLabel(preset: GraphicsPreset): String = when (preset) {
    GraphicsPreset.Performance -> stringResource(R.string.graphics_preset_performance)
    GraphicsPreset.Balanced -> stringResource(R.string.graphics_preset_balanced)
    GraphicsPreset.Fancy -> stringResource(R.string.graphics_preset_fancy)
}

@Composable
private fun particlesLabel(mode: ParticlesMode): String = when (mode) {
    ParticlesMode.All -> stringResource(R.string.graphics_particles_all)
    ParticlesMode.Decreased -> stringResource(R.string.graphics_particles_decreased)
    ParticlesMode.Minimal -> stringResource(R.string.graphics_particles_minimal)
}
