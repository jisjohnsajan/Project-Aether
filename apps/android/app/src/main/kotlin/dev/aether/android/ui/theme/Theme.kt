package dev.aether.android.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.foundation.isSystemInDarkTheme

/**
 * The single Aether Material3 theme.
 *
 * No dynamic colors by design: the brand palette is fixed so screenshots,
 * marketing and the in-engine overlay all match. Dark-first, follows the
 * system setting for light devices.
 */
@Composable
fun AetherTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val colors = if (darkTheme) DarkColors else LightColors
    MaterialTheme(
        colorScheme = colors,
        typography = AetherTypography,
        content = content,
    )
}
