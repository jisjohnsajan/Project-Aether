package dev.aether.android.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import dev.aether.android.R
import dev.aether.android.ui.components.SectionCard
import dev.aether.android.ui.components.StatusPill

/**
 * Accounts screen — the honest signed-out state.
 *
 * Microsoft account authentication is NOT implemented in this milestone and
 * this screen must never imply otherwise. No auth bypass, no mock tokens.
 */
@Composable
fun AccountsScreen(onBack: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp),
    ) {
        // ---- Header -----------------------------------------------------
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    Icons.AutoMirrored.Outlined.ArrowBack,
                    contentDescription = stringResource(R.string.action_back),
                )
            }
            Text(
                stringResource(R.string.accounts_title),
                style = MaterialTheme.typography.titleLarge,
            )
        }

        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            SectionCard(
                title = stringResource(R.string.accounts_ms_card),
                trailing = {
                    Icon(
                        Icons.Outlined.AccountCircle,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(28.dp),
                    )
                },
            ) {
                StatusPill(text = stringResource(R.string.accounts_signed_out))
                Spacer(Modifier.height(12.dp))
                Text(
                    stringResource(R.string.accounts_future),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.height(20.dp))
                OutlinedButton(
                    onClick = { /* intentionally disabled — integration is a later milestone */ },
                    enabled = false,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp),
                ) {
                    Text(stringResource(R.string.accounts_sign_in_later))
                }
            }

            SectionCard(title = stringResource(R.string.accounts_principles_title)) {
                Text(
                    stringResource(R.string.accounts_never_bypass),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
