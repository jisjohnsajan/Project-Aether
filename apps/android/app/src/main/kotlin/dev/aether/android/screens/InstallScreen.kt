package dev.aether.android.screens

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Warning
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.ui.components.PillTone
import dev.aether.android.ui.components.SectionCard
import dev.aether.android.ui.components.StatusPill
import dev.aether.android.ui.components.formatBytes

/**
 * Game-file preparation screen.
 *
 * HONEST by design: this screen reflects the real version-manager pipeline
 * (FetchManifest -> Download -> Verify -> Prepare -> Finalize) but performs
 * NO network calls and NO simulated progress — every step is "Not started"
 * until the downloader integration lands with the version-manager milestone.
 * The storage numbers shown are the REAL core-root stats from aether_doctor.
 */
@Composable
fun InstallScreen() {
    val state by AetherRepository.state.collectAsStateWithLifecycle()

    // The pipeline stages with their honest current state (all NotStarted —
    // the download integration ships with a later milestone).
    val steps = listOf(
        InstallStepUi(R.string.install_step_fetch_manifest, R.string.install_step_fetch_manifest_desc),
        InstallStepUi(R.string.install_step_download, R.string.install_step_download_desc),
        InstallStepUi(R.string.install_step_verify, R.string.install_step_verify_desc),
        InstallStepUi(R.string.install_step_prepare, R.string.install_step_prepare_desc),
        InstallStepUi(R.string.install_step_finalize, R.string.install_step_finalize_desc),
    )

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // ---- Bring your own files -------------------------------------
        SectionCard(
            title = stringResource(R.string.install_offline_title),
            subtitle = stringResource(R.string.install_offline_subtitle),
        ) {
            Text(
                stringResource(R.string.install_offline_body),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(12.dp))
            val storage = state.doctor?.storage
            if (storage == null) {
                Text(
                    stringResource(R.string.loading_core),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                Text(
                    stringResource(R.string.install_storage_root),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    storage.root ?: "—",
                    style = MaterialTheme.typography.bodySmall,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    stringResource(
                        R.string.install_used_bytes_fmt,
                        formatBytes(storage.usedBytes ?: 0L),
                    ),
                    style = MaterialTheme.typography.bodyMedium,
                )
                val stat = runCatching { android.os.StatFs(storage.root ?: "/") }.getOrNull()
                if (stat != null && stat.totalBytes > 0) {
                    val free = stat.availableBytes
                    val total = stat.totalBytes
                    val used = if (total > free) total - free else 0L
                    Spacer(Modifier.height(8.dp))
                    Text(
                        stringResource(
                            R.string.home_storage_free_fmt,
                            formatBytes(free),
                            formatBytes(total),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Spacer(Modifier.height(8.dp))
                    LinearProgressIndicator(
                        progress = { (used.toDouble() / total).toFloat() },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }

        // ---- Pipeline ---------------------------------------------------
        SectionCard(
            title = stringResource(R.string.install_pipeline_title),
            subtitle = stringResource(R.string.install_pipeline_subtitle),
        ) {
            steps.forEachIndexed { index, step ->
                StepRow(step = step, showDivider = index != steps.lastIndex)
            }
            Text(
                stringResource(R.string.install_step_note),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        // ---- Legal -----------------------------------------------------
        SectionCard(title = stringResource(R.string.install_legal_title)) {
            Text(
                stringResource(R.string.install_legal_body),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

// ---------------------------------------------------------------------------
// Step model + row rendering
// ---------------------------------------------------------------------------

/** States from the version-manager design (UI mirror; core not yet wired). */
private enum class StepUiState(val tone: PillTone) {
    NotStarted(PillTone.Info),
    InProgress(PillTone.Warn),
    NeedsAttention(PillTone.Error),
    Done(PillTone.Ok),
}

private data class InstallStepUi(
    val titleRes: Int,
    val descRes: Int,
    val state: StepUiState = StepUiState.NotStarted,
)

@Composable
private fun StepRow(step: InstallStepUi, showDivider: Boolean) {
    Column {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Leading status marker.
            when (step.state) {
                StepUiState.Done -> Icon(
                    Icons.Outlined.Check,
                    contentDescription = stringResource(R.string.install_state_done),
                    tint = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.size(20.dp),
                )
                StepUiState.InProgress -> CircularProgressIndicator(
                    modifier = Modifier.size(20.dp),
                    strokeWidth = 2.dp,
                )
                StepUiState.NeedsAttention -> Icon(
                    Icons.Outlined.Warning,
                    contentDescription = stringResource(R.string.install_state_needs_attention),
                    tint = MaterialTheme.colorScheme.error,
                    modifier = Modifier.size(20.dp),
                )
                StepUiState.NotStarted -> Box(
                    modifier = Modifier
                        .size(12.dp)
                        .clip(CircleShape)
                        .border(2.dp, MaterialTheme.colorScheme.outlineVariant, CircleShape),
                )
            }
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    stringResource(step.titleRes),
                    style = MaterialTheme.typography.titleSmall,
                )
                Text(
                    stringResource(step.descRes),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Spacer(Modifier.width(8.dp))
            StatusPill(
                text = stepStateLabel(step.state),
                tone = step.state.tone,
            )
        }
        if (showDivider) HorizontalDivider()
    }
}

@Composable
private fun stepStateLabel(state: StepUiState): String = when (state) {
    StepUiState.NotStarted -> stringResource(R.string.install_state_not_started)
    StepUiState.InProgress -> stringResource(R.string.install_state_in_progress)
    StepUiState.NeedsAttention -> stringResource(R.string.install_state_needs_attention)
    StepUiState.Done -> stringResource(R.string.install_state_done)
}
