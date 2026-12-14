/*
 * Project Aether — :app module build script.
 *
 * Stack pins: Kotlin 2.2, Jetpack Compose (BOM 2026.09.00), Material3,
 * Navigation Compose, kotlinx-serialization-json, Activity-Compose,
 * Lifecycle-Compose. Single-activity Compose app.
 */
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "dev.aether.android"
    compileSdk = 36

    defaultConfig {
        applicationId = "dev.aether.android"
        minSdk = 29 // Android 10 — mandatory floor for Project Aether.
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"

        // UNIVERSAL APK — deliberately NO abiFilters and NO splits {} block:
        // every ABI the Rust build drops into src/main/jniLibs (arm64-v8a,
        // armeabi-v7a, x86_64, x86) is packaged together in one APK.
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
        }
        release {
            // Keep minification off for now: R8 must be validated against the
            // JNI surface (see proguard-rules.pro) before it is enabled.
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            // SIGNING PLACEHOLDER — wire a real keystore before shipping:
            //   signingConfig = signingConfigs.create("release") { ... }
            // Until then, `./gradlew assembleRelease` produces an unsigned APK.
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    packaging {
        jniLibs {
            // Uncompressed .so loading (Android 6.0+): required for 16 KiB
            // page-aligned native libs and faster cold start on modern devices.
            useLegacyPackaging = false
        }
    }

    lint {
        abortOnError = false
    }
}

kotlin {
    // JDK 17 toolchain — the floor required by AGP 8.13 / Kotlin 2.2.
    jvmToolchain(17)
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2025.06.00")
    implementation(composeBom)

    // Compose UI stack.
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    // Only the small core icon set — guaranteed icon names only (see screens).
    implementation("androidx.compose.material:material-icons-core")
    debugImplementation("androidx.compose.ui:ui-tooling")

    // AndroidX glue.
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.9.2")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.2")
    implementation("androidx.navigation:navigation-compose:2.9.3")

    // Serialization for the JSON payloads crossing the FFI boundary.
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
    // Coroutines used by the repository event/perf pollers.
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")

    // JRE asset extraction (JreInstaller): tar + xz decompression for the
    // bundled mobile OpenJDK archives (M2, session 4).
    implementation("org.apache.commons:commons-compress:1.27.1")
    implementation("org.tukaani:xz:1.10")

    // XML theme bridge only (Theme.Aether parent). All real UI is Compose.
    implementation("com.google.android.material:material:1.13.0")
}
