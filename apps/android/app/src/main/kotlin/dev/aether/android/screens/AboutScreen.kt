package dev.aether.android.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.aether.android.R
import dev.aether.android.bridge.AetherRepository
import dev.aether.android.bridge.GraphicsCapability
import dev.aether.android.ui.components.SectionCard
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/**
 * About: core version + the doctor JSON pretty-printed, real device graphics
 * capability summary (Vulkan/GLES probing + the 16 KiB page-size note), legal
 * disclaimers, and license notes.
 */
@Composable
fun AboutScreen() {
    val state by AetherRepository.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val graphics = remember { GraphicsCapability.detect(context) }

    // Pretty-print the raw doctor JSON (re-indented for readability).
    val prettyDoctor = remember(state.doctorJson) {
        state.doctorJson?.let { raw ->
            runCatching {
                Json { prettyPrint = true }.encodeToString(
                    Json.parseToJsonElement(raw),
                )
            }.getOrNull()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            stringResource(R.string.about_title),
            style = MaterialTheme.typography.titleLarge,
        )

        // ---- Core ----------------------------------------------------------
        SectionCard(
            title = stringResource(R.string.about_core_section),
            subtitle = state.coreVersion ?: stringResource(R.string.about_core_missing),
        ) {
            Text(
                stringResource(R.string.about_core_body),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        // ---- Doctor ----------------------------------------------------------
        SectionCard(title = stringResource(R.string.about_doctor)) {
            if (prettyDoctor == null) {
                Text(
                    stringResource(R.string.loading_core),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                SelectionContainer {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 320.dp)
                            .verticalScroll(rememberScrollState()),
                    ) {
                        Text(
                            prettyDoctor,
                            style = MaterialTheme.typography.bodySmall.copy(
                                fontFamily = FontFamily.Monospace,
                            ),
                        )
                    }
                }
            }
        }

        // ---- Device graphics ---------------------------------------------
        SectionCard(title = stringResource(R.string.about_device_graphics)) {
            Text(
                graphics.summary,
                style = MaterialTheme.typography.bodyMedium,
            )
            Spacer(Modifier.height(8.dp))
            graphics.notes.forEach { note ->
                Text(
                    "• $note",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        // ---- Legal -----------------------------------------------------------
        SectionCard(title = stringResource(R.string.about_legal_title)) {
            Text(
                stringResource(R.string.about_legal_body),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                stringResource(R.string.about_byo_body),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        // ---- Licenses -----------------------------------------------------------
        SectionCard(title = stringResource(R.string.about_licenses_title)) {
            Text(
                stringResource(R.string.about_licenses_body),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        // ---- Core log tail (diagnostics) --------------------------------------
        if (state.logs.isNotEmpty()) {
            SectionCard(title = stringResource(R.string.about_log_title)) {
                SelectionContainer {
                    Column {
                        state.logs.takeLast(12).forEach { line ->
                            Text(
                                line,
                                style = MaterialTheme.typography.bodySmall.copy(
                                    fontFamily = FontFamily.Monospace,
                                ),
                            )
                        }
                    }
                }
            }
        }
    }
}
