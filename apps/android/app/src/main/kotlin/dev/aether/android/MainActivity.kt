package dev.aether.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import dev.aether.android.navigation.AetherApp
import dev.aether.android.ui.theme.AetherTheme

/**
 * The single activity of the app. Everything else is Compose — see
 * dev.aether.android.navigation.AetherApp for the nav graph.
 *
 * Back behavior: the NavHost pops normally; the in-session screen installs a
 * BackHandler that pauses the engine first instead of instantly leaving.
 * KeepScreenOn is applied by the session screen while a session is active.
 */
class MainActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            AetherTheme {
                AetherApp()
            }
        }
    }
}
