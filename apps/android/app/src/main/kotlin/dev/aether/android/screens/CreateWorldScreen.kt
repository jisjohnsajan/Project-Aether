package dev.aether.android.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherBridge
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.bridge.GameMode
import dev.aether.android.ui.components.PrimaryButton
import dev.aether.android.ui.components.SectionCard
import kotlinx.coroutines.launch

/**
 * Create-world form: name, game mode, optional seed. Calls
 * aether_create_world and surfaces every FFI error inline.
 */
@Composable
fun CreateWorldScreen(
    onBack: () -> Unit,
    onCreated: () -> Unit,
) {
    val state by AetherRepository.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()

    var name by remember { mutableStateOf("") }
    var mode by remember { mutableStateOf(GameMode.Survival) }
    var seedText by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    val seed: Long? = seedText.toLongOrNullStrict()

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
                stringResource(R.string.create_world_title),
                style = MaterialTheme.typography.titleLarge,
            )
        }

        Column(
            modifier = Modifier.padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            if (!state.nativeAvailable) {
                Text(
                    stringResource(R.string.core_unavailable),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                )
            }

            SectionCard(
                title = stringResource(R.string.create_world_details_title),
                subtitle = stringResource(R.string.create_world_details_subtitle),
            ) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(stringResource(R.string.create_world_name_label)) },
                    supportingText = { Text(stringResource(R.string.create_world_name_support)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(16.dp))
                Text(
                    stringResource(R.string.create_world_mode_label),
                    style = MaterialTheme.typography.labelLarge,
                )
                Spacer(Modifier.height(8.dp))
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    GameMode.entries.forEach { candidate ->
                        FilterChip(
                            selected = mode == candidate,
                            onClick = { mode = candidate },
                            label = { Text(candidate.name) },
                        )
                    }
                }
                Spacer(Modifier.height(16.dp))
                OutlinedTextField(
                    value = seedText,
                    onValueChange = { input ->
                        seedText = input.filter { it.isDigit() || it == '-' }
                    },
                    label = { Text(stringResource(R.string.create_world_seed_label)) },
                    supportingText = {
                        Text(
                            when {
                                seedText.isEmpty() ->
                                    stringResource(R.string.create_world_seed_support)
                                seed == null ->
                                    stringResource(R.string.create_world_seed_invalid)
                                else -> stringResource(R.string.create_world_seed_ready)
                            },
                        )
                    },
                    isError = seedText.isNotEmpty() && seed == null,
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Number,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
            }

            error?.let { err ->
                Text(
                    stringResource(R.string.create_world_failed_fmt, err),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                )
            }

            PrimaryButton(
                text = stringResource(R.string.create_world_cta),
                onClick = {
                    scope.launch {
                        busy = true
                        error = null
                        when (val r = AetherRepository.createWorld(name.trim(), mode, seed)) {
                            is AetherBridge.AetherResult.Success -> onCreated()
                            is AetherBridge.AetherResult.Err -> {
                                busy = false
                                error = "${r.status}: ${r.message}"
                            }
                        }
                    }
                },
                enabled = name.isNotBlank() && seed != null && !busy && state.nativeAvailable,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

/** Strict Long parse that rejects "+" and whitespace quirks of toLongOrNull. */
private fun String.toLongOrNullStrict(): Long? =
    if (isEmpty()) null else toLongOrNull()
