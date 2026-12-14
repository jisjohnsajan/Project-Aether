# ADR-003: Android platform architecture

Date: 2026-12-13 · Status: Accepted

## Context

Android 10+ (minSdk 29), one universal APK, Compose UI, Rust core. The
boundary between Kotlin and Rust must be stable, testable on Linux, and
small enough to review.

## Decision

1. **Single C ABI** (`platform/include/aether.h`) is the only contract;
   all rich data crosses as UTF-8 JSON; app handles are int64; every call
   returns a status code; events flow through one poll channel and an
   optional callback. Verified from real C code (29-check smoke test).
2. **JNI adapter in Rust** (`aether-ffi` feature `android-jni`): Kotlin
   `external fun`s bind to `Java_dev_aether_android_bridge_AetherBridge_*`
   functions that marshal to the C ABI — no JNI logic in Kotlin beyond
   declarations, no JNIEnv pointers in app code. The adapter
   cross-checks for all four Android targets.
3. Kotlin polls events (250 ms) rather than receiving C callbacks — the
   JVM boundary stays simple and thread-safe.
4. `System.loadLibrary("aether_ffi")`; the .so carries both the C ABI
   and the JNI symbols; the diagnostic harness is compiled out
   (`--no-default-features`) for distribution builds.
5. Graphics: capability check (Vulkan features + GLES3) at launch; the
   engine owns its surface on the reserved `SurfaceView` region during
   M2; the app renders the touch-control layer above it.

## Consequences

* The same .so also serves the C smoke test on Linux — one ABI, multiple
  frontends, drift-proof (the smoke test would catch a header/impl
  mismatch — it already caught a real one during development).
* JSON payloads cost serialization, negligible at these rates, and buy
  a contract both Kotlin and Swift parse identically.
