package dev.aether.android.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.bridge.RenderingBackend
import dev.aether.android.bridge.WorldDescriptor
import dev.aether.android.ui.components.PrimaryButton
import dev.aether.android.ui.components.SectionCard
import dev.aether.android.ui.components.StatChip
import dev.aether.android.ui.components.StatusPill
import dev.aether.android.ui.components.formatBytes
import dev.aether.android.ui.components.formatKbAsMb
import java.util.Locale

/**
 * Home dashboard: play CTA, active engine, storage summary, last world, quick
 * perf, account state, quick links. All data comes live from the repository.
 */
@Composable
fun HomeScreen(
    onChooseWorld: () -> Unit,
    onOpenAccounts: () -> Unit,
    onOpenControls: () -> Unit,
    onOpenPerformance: () -> Unit,
    onPlayWorld: (String) -> Unit,
) {
    val state by AetherRepository.state.collectAsStateWithLifecycle()

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // ---- Header --------------------------------------------------
        Column {
            Text(
                stringResource(R.string.home_title),
                style = MaterialTheme.typography.titleLarge,
            )
            Text(
                stringResource(R.string.home_tagline),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        PrimaryButton(
            text = stringResource(R.string.home_play_cta),
            onClick = onChooseWorld,
            modifier = Modifier.fillMaxWidth(),
        )

        // ---- Active engine -------------------------------------------
        SectionCard(title = stringResource(R.string.home_active_engine)) {
            val engine = state.engines.firstOrNull()
            if (engine == null) {
                Text(
                    stringResource(R.string.home_no_engine),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                )
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(engine.name, style = MaterialTheme.typography.titleMedium)
                        Text(
                            engine.version.ifEmpty { stringResource(R.string.home_engine_version_unknown) },
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    StatusPill(text = backendLabel(engine.capabilities.renderingBackends.firstOrNull()))
                }
            }
        }

        // ---- Storage summary -----------------------------------------
        SectionCard(title = stringResource(R.string.home_storage)) {
            val storage = state.doctor?.storage
            if (storage == null) {
                Text(
                    stringResource(R.string.loading_core),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                // The core reports {root, used_bytes}; free/total come from
                // the filesystem itself (StatFs on the real root path).
                val rootPath = storage.root ?: "—"
                Text(
                    rootPath,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    stringResource(
                        R.string.home_storage_free_fmt,
                        formatBytes(storage.usedBytes),
                        formatBytes(0L),
                    ),
                    style = MaterialTheme.typography.bodyMedium,
                )
                val stat = runCatching { android.os.StatFs(rootPath) }.getOrNull()
                if (stat != null) {
                    val free = stat.availableBytes
                    val total = stat.totalBytes
                    val used = if (total > free) total - free else (storage.usedBytes ?: 0L)
                    Text(
                        stringResource(
                            R.string.home_storage_free_fmt,
                            formatBytes(free),
                            formatBytes(total),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    if (total > 0) {
                        Spacer(Modifier.height(8.dp))
                        LinearProgressIndicator(
                            progress = { (used.toDouble() / total).toFloat() },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }

        // ---- Last world ----------------------------------------------
        SectionCard(title = stringResource(R.string.home_last_world)) {
            val lastWorld = state.worlds.maxByOrNull {
                it.lastPlayedUnix ?: it.createdUnix ?: 0L
            }
            if (lastWorld == null) {
                Text(
                    stringResource(R.string.home_no_worlds),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.height(8.dp))
                Button(onClick = onChooseWorld) {
                    Text(stringResource(R.string.worlds_create))
                }
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(lastWorld.name, style = MaterialTheme.typography.titleMedium)
                        Text(
                            worldMetaLine(lastWorld),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Spacer(Modifier.width(8.dp))
                    Button(onClick = { onPlayWorld(lastWorld.id) }) {
                        Text(stringResource(R.string.worlds_play))
                    }
                }
            }
        }

        // ---- Quick perf -----------------------------------------------
        SectionCard(title = stringResource(R.string.home_quick_perf)) {
            val perf = state.perf
            if (perf == null) {
                Text(
                    stringResource(R.string.home_no_perf),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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
                    StatChip(
                        label = stringResource(R.string.perf_rss),
                        value = formatKbAsMb(perf.rssKb),
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }

        // ---- Accounts -------------------------------------------------
        SectionCard(
            title = stringResource(R.string.home_accounts_card),
            trailing = {
                Icon(
                    Icons.Outlined.AccountCircle,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            },
        ) {
            Text(
                stringResource(R.string.home_accounts_signed_out),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(8.dp))
            TextButton(onClick = onOpenAccounts) {
                Text(stringResource(R.string.home_open_accounts))
            }
        }

        // ---- Quick links ----------------------------------------------
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(
                onClick = onOpenControls,
                modifier = Modifier.weight(1f),
            ) {
                Text(stringResource(R.string.home_open_controls))
            }
            OutlinedButton(
                onClick = onOpenPerformance,
                modifier = Modifier.weight(1f),
            ) {
                Text(stringResource(R.string.home_open_performance))
            }
        }
    }
}

@Composable
private fun backendLabel(backend: RenderingBackend?): String = when (backend) {
    RenderingBackend.Vulkan -> stringResource(R.string.backend_vulkan)
    RenderingBackend.GlEs3 -> stringResource(R.string.backend_opengl_es)
    RenderingBackend.Metal -> stringResource(R.string.backend_metal)
    null -> stringResource(R.string.backend_none)
}

/** World meta line: mode + seed when known (technical values, not copy). */
private fun worldMetaLine(world: WorldDescriptor): String {
    val builder = StringBuilder(world.gameMode.name)
    world.seed?.let { builder.append(" · seed ").append(it) }
    return builder.toString()
}
