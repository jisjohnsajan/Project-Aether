package dev.aether.android.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme

/**
 * Project Aether palette: deep-space indigo surfaces with cyan/indigo/mint
 * accents. Deliberately NOT Minecraft-themed — a premium, minimal, dark-first
 * scheme. Fixed palettes only (no dynamic color), shared by light and dark.
 */

// --- Core brand colors -----------------------------------------------------
val IndigoSpace = Color(0xFF0B1020) // dark background
val IndigoSurface = Color(0xFF121A31)
val IndigoSurfaceVariant = Color(0xFF1C2746)
val CyanPrimary = Color(0xFF58C5F0)
val CyanPrimaryDim = Color(0xFF0F6E9C) // light-scheme primary (contrast-safe)
val IndigoSecondary = Color(0xFF8B9CF5)
val IndigoSecondaryDim = Color(0xFF4C55B0)
val MintTertiary = Color(0xFF6FD3B4)
val MintTertiaryDim = Color(0xFF1F6B57)
val CloudOnDark = Color(0xFFE7ECF7)
val MistOnDarkVariant = Color(0xFFB9C3DC)
val PaperBackground = Color(0xFFF5F8FD)
val InkOnLight = Color(0xFF191D2E)
val SlateOnLightVariant = Color(0xFF444C66)
val LightSurfaceVariant = Color(0xFFE1E6F2)

// --- Dark scheme (primary experience) --------------------------------------
internal val DarkColors = darkColorScheme(
    primary = CyanPrimary,
    onPrimary = Color(0xFF03222F),
    primaryContainer = Color(0xFF0E4A66),
    onPrimaryContainer = Color(0xFFB9E5FB),
    secondary = IndigoSecondary,
    onSecondary = Color(0xFF141B47),
    secondaryContainer = Color(0xFF2E3A78),
    onSecondaryContainer = Color(0xFFDCE2FF),
    tertiary = MintTertiary,
    onTertiary = Color(0xFF0A2B21),
    tertiaryContainer = Color(0xFF1C5140),
    onTertiaryContainer = Color(0xFFA6F2D9),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
    errorContainer = Color(0xFF93000A),
    onErrorContainer = Color(0xFFFFDAD6),
    background = IndigoSpace,
    onBackground = CloudOnDark,
    surface = IndigoSurface,
    onSurface = CloudOnDark,
    surfaceVariant = IndigoSurfaceVariant,
    onSurfaceVariant = MistOnDarkVariant,
    outline = Color(0xFF8A93AF),
    outlineVariant = Color(0xFF404963),
)

// --- Light scheme -----------------------------------------------------------
internal val LightColors = lightColorScheme(
    primary = CyanPrimaryDim,
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFC9E9FB),
    onPrimaryContainer = Color(0xFF04344C),
    secondary = IndigoSecondaryDim,
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFDCE2FF),
    onSecondaryContainer = Color(0xFF111A4E),
    tertiary = MintTertiaryDim,
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFA6F2D9),
    onTertiaryContainer = Color(0xFF0A2B21),
    error = Color(0xFFBA1A1A),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF410002),
    background = PaperBackground,
    onBackground = InkOnLight,
    surface = Color(0xFFFFFFFF),
    onSurface = InkOnLight,
    surfaceVariant = LightSurfaceVariant,
    onSurfaceVariant = SlateOnLightVariant,
    outline = Color(0xFF757A8C),
    outlineVariant = Color(0xFFC5CADB),
)
