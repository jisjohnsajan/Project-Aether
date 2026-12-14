package dev.aether.android.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherBridge
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.bridge.WorldDescriptor
import dev.aether.android.ui.components.PrimaryButton
import dev.aether.android.ui.components.SectionCard
import kotlinx.coroutines.launch

/**
 * World list from the core (aether_list_worlds) with backup/delete actions
 * and a play entry point. Every FFI outcome is surfaced, never swallowed.
 */
@Composable
fun WorldsScreen(
    onCreateWorld: () -> Unit,
    onPlayWorld: (String) -> Unit,
) {
    val state by AetherRepository.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()

    // Transient operation feedback (backup/delete results).
    var message by remember { mutableStateOf<String?>(null) }
    var pendingDelete by remember { mutableStateOf<WorldDescriptor?>(null) }

    // Pre-resolved copy for the async result banners.
    val backedUpMessage = stringResource(R.string.worlds_backed_up)
    val deletedMessage = stringResource(R.string.worlds_deleted)

    LaunchedEffect(Unit) { AetherRepository.refreshWorlds() }

    Column(
        modifier = Modifier.fillMaxWidth(),
    ) {
        // ---- Header ----------------------------------------------------
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 20.dp, end = 20.dp, top = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                stringResource(R.string.worlds_title),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = onCreateWorld) {
                Icon(
                    Icons.Outlined.Add,
                    contentDescription = stringResource(R.string.worlds_create),
                )
            }
        }

        if (state.worlds.isEmpty()) {
            EmptyWorlds(onCreateWorld)
        } else {
            LazyColumn(
                contentPadding = androidx.compose.foundation.layout.PaddingValues(
                    start = 20.dp, end = 20.dp, top = 8.dp, bottom = 24.dp,
                ),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                items(state.worlds, key = { it.id }) { world ->
                    WorldCard(
                        world = world,
                        onPlay = { onPlayWorld(world.id) },
                        onBackup = {
                            scope.launch {
                                when (val r = AetherRepository.backupWorld(world.id)) {
                                    is AetherBridge.AetherResult.Success ->
                                        message = backedUpMessage
                                    is AetherBridge.AetherResult.Err ->
                                        message = r.message
                                }
                            }
                        },
                        onDelete = { pendingDelete = world },
                    )
                }
                item {
                    message?.let { msg ->
                        Text(
                            msg,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }

    // ---- Delete confirmation --------------------------------------------
    pendingDelete?.let { world ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text(stringResource(R.string.worlds_delete_confirm_title)) },
            text = { Text(stringResource(R.string.worlds_delete_confirm_body)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingDelete = null
                        scope.launch {
                            when (val r = AetherRepository.deleteWorld(world.id)) {
                                is AetherBridge.AetherResult.Success ->
                                    message = deletedMessage
                                is AetherBridge.AetherResult.Err ->
                                    message = r.message
                            }
                        }
                    },
                ) {
                    Text(stringResource(R.string.worlds_delete))
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingDelete = null }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }
}

@Composable
private fun EmptyWorlds(onCreateWorld: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            stringResource(R.string.worlds_empty),
            style = MaterialTheme.typography.titleMedium,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            stringResource(R.string.worlds_empty_body),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(20.dp))
        PrimaryButton(
            text = stringResource(R.string.worlds_create),
            onClick = onCreateWorld,
        )
    }
}

@Composable
private fun WorldCard(
    world: WorldDescriptor,
    onPlay: () -> Unit,
    onBackup: () -> Unit,
    onDelete: () -> Unit,
) {
    SectionCard(title = world.name, subtitle = worldMeta(world)) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Button(onClick = onPlay, modifier = Modifier.height(44.dp)) {
                Text(stringResource(R.string.worlds_play))
            }
            OutlinedButton(onClick = onBackup, modifier = Modifier.height(44.dp)) {
                Text(stringResource(R.string.worlds_backup))
            }
            OutlinedButton(onClick = onDelete, modifier = Modifier.height(44.dp)) {
                Text(stringResource(R.string.worlds_delete))
            }
        }
    }
}

/** mode + seed + size line (technical values, not user copy). */
private fun worldMeta(world: WorldDescriptor): String {
    val builder = StringBuilder(world.gameMode.name)
    world.seed?.let { builder.append(" · seed ").append(it) }
    world.sizeBytes?.let { bytes ->
        builder
            .append(" · ")
            .append(String.format(java.util.Locale.US, "%.1f MB", bytes / (1024.0 * 1024.0)))
    }
    return builder.toString()
}
