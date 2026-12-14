package dev.aether.android

import android.app.Application
import dev.aether.android.bridge.AetherRepository

/**
 * Application entry point: creates the Aether core (rooted at
 * filesDir/aether) before the first activity renders, so every screen can
 * collect repository state immediately.
 */
class AetherApplication : Application() {

    override fun onCreate() {
        super.onCreate()
        // Bootstrap is async (SupervisorJob on Dispatchers.Default); the UI
        // observes AppState until coreReady flips true.
        AetherRepository.initialize(this)
    }
}
