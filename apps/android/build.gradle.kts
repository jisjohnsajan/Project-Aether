/*
 * Project Aether — Android app root build script.
 *
 * Toolchain pins (see apps/android/README.md for the full matrix):
 *   - AGP 8.13+ (8.13.2)
 *   - Kotlin 2.2 with the bundled Compose compiler plugin + serialization plugin
 *   - JDK 17 (module-level `kotlin { jvmToolchain(17) }`)
 */
plugins {
    id("com.android.application") version "8.13.2" apply false
    id("org.jetbrains.kotlin.android") version "2.2.20" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.20" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.2.20" apply false
}
