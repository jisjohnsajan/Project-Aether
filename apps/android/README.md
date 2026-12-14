# Project Aether — Android app

The complete Kotlin/Compose front end for Project Aether, bound to the
shared Rust core through the C ABI in `platform/include/aether.h`.

**Build status (session 4, 2026-12-14): the app HAS been built on the
build host** — `./gradlew assembleRelease` → BUILD SUCCESSFUL → the
zipaligned, development-signed, gate-verified universal APK
(`ProjectAether-universal-0.1.0.apk`, 209 082 342 bytes; facts and
checksums in `DELIVERY_REPORT.md`). **It has NOT been run on any Android
device or emulator** (no device, no /dev/kvm in the sandbox) — device
acceptance is scripted in `docs/android-runbook.md` and remains open.

## What is in this tree

```
apps/android/
├── settings.gradle.kts / build.gradle.kts / gradle.properties
├── gradle/wrapper/gradle-wrapper.properties     # no wrapper jar — see below
├── app/
│   ├── build.gradle.kts                         # AGP 8.13+, Kotlin 2.2, Compose
│   ├── proguard-rules.pro                       # JNI + serialization keeps
│   └── src/main/
│       ├── AndroidManifest.xml
│       ├── res/                                 # strings + minimal XML theme
│       └── kotlin/dev/aether/android/
│           ├── MainActivity.kt / AetherApplication.kt / AetherPreferences.kt
│           ├── bridge/                           # AetherBridge (JNI), models,
│           │                                    # repository, graphics probing
│           ├── navigation/                      # NavHost + adaptive nav chrome
│           ├── screens/                         # every screen (see below)
│           ├── session/                         # GameSessionScreen (play shell)
│           └── ui/                              # theme + shared components
```

## Prerequisites

| Tool          | Version / notes                                             |
|---------------|-------------------------------------------------------------|
| JDK           | 17+ (the build pins `kotlin { jvmToolchain(17) }`)          |
| Android SDK   | platform 36 (`compileSdk`/`targetSdk`), build-tools 35.x   |
| NDK           | r28c+ — REQUIRED for 16 KiB page-size alignment on API 35+ |
| Rust          | stable with `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, `i686-linux-android` targets |
| cargo-ndk     | used by the core build script                               |
| Gradle        | any local 8.13+ once, only to generate the wrapper (below) |

`local.properties` (not committed) should point at the SDK:
`sdk.dir=/path/to/Android/Sdk`.

## 1 — Build the Rust core for Android

The native library is NOT committed. Produce it with the repo build script:

```bash
# from apps/android (script path is relative to this directory)
../../tools/build/build-android.sh
```

The script compiles `libaether_ffi.so` for all four ABIs and copies them into:

```
app/src/main/jniLibs/{arm64-v8a,armeabi-v7a,x86_64,x86}/libaether_ffi.so
```

Without these files the app still builds, installs, and launches — it simply
routes to the honest "Engine not bundled in this build" diagnostic screen.

## 2 — Generate the Gradle wrapper (once, on a fresh clone)

`gradle-wrapper.jar` is not part of the repository (the global `*.jar`
gitignore excludes it — anti-jar policy; the wrapper scripts and
properties ARE committed):

```bash
cd apps/android
gradle wrapper --gradle-version 8.14
```

## 3 — Build

```bash
./gradlew assembleDebug          # debug build (applicationId suffix .debug)
./gradlew assembleRelease        # universal release APK (unsigned — see below)
```

There are deliberately **no ABI splits and no `abiFilters`**: a single universal
APK packages every ABI found in `jniLibs`. `packaging { jniLibs {
useLegacyPackaging = false } }` keeps `.so` files uncompressed, which modern
Android loads directly from the APK — this is also the fast path for 16 KiB
page-aligned libraries.

## Signing

Release builds are unsigned until a keystore is wired in
`app/build.gradle.kts` (`buildTypes.release.signingConfig`). For local testing
you can point it at the debug keystore; for distribution, create a real one:

```bash
keytool -genkeypair -v -keystore aether-release.keystore -alias aether \
        -keyalg RSA -keysize 4096 -validity 10000
```

## Notes you should not skip

- **JNI contract** — `bridge/AetherBridge.kt` documents the exact binding
  rules, including the two extra exports the Rust side must provide for the
  Kotlin frontend: `aether_string_read` and `aether_perf_snapshot_json`
  (the C struct `aether_perf_snapshot` cannot cross JNI directly).
- **16 KiB page size** — Android 15+ devices with 16 KiB kernels reject
  misaligned native libraries. Build the core with NDK r28c+ (its linker
  defaults `-z max-page-size=16384`) and verify:
  `llvm-readelf -l app/src/main/jniLibs/arm64-v8a/libaether_ffi.so`.
- **Launcher icons** — `mipmap` assets are not part of this source-only
  deliverable; add them before store distribution.
- **minify** — release minification is off until the R8 rules in
  `proguard-rules.pro` are validated against the FFI surface on a real build.
- **Honesty contract** — no screen simulates gameplay, download progress, or
  authentication. The session screen reserves the engine surface and exercises
  the real input/telemetry pipeline only.
