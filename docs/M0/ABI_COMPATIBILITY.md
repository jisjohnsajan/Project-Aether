# M0 — ABI Compatibility

Date: 2026-12-13 · Subject: the universal APK's four ABIs and the iOS target.

## Distribution goal (build prompt, non-negotiable requirement)

One universal APK containing native libraries for every supported ABI:

1. `arm64-v8a` (primary — every real phone)
2. `armeabi-v7a` (older devices; the Redmi 9-class low-end reference is 32-bit-capable)
3. `x86_64` (emulators, some tablets/Chromebooks)
4. `x86` (legacy emulators)

We do not label an ARM64-only build "universal" — `tools/validation/verify-abi-apk.sh`
fails the build if any declared ABI directory is missing from the APK.

## What was actually verified in this environment

| Check | Result |
| --- | --- |
| `cargo check --workspace --target aarch64-linux-android` | Finished, 0 errors |
| `cargo check --workspace --target armv7-linux-androideabi` | Finished, 0 errors |
| `cargo check --workspace --target i686-linux-android` (x86) | Finished, 0 errors |
| `cargo check --workspace --target x86_64-linux-android` | Finished, 0 errors |
| `cargo check --workspace --target aarch64-apple-ios` | Finished, 0 errors |
| `cargo check -p aether-ffi --target aarch64-linux-android --features android-jni --no-default-features` (the JNI adapter) | Finished, 0 errors |
| C ABI exercised from real C code (gcc against `libaether_ffi.so`) | 29/29 checks pass |

Full log: `docs/build-logs/2026-12-13.md`.

`cargo check` proves the core cross-compiles to every target (no
target-gated code paths beyond `cfg(target_os)`); it does not link, and it
is not device compatibility (build prompt rule 14 — we do not claim that).

## What cannot be verified here — stated plainly

This sandbox has **no Android SDK, no NDK, no Gradle** and no devices, so
no `.apk` was produced. Producing one requires an environment with:

* Android SDK (platform 36, build-tools 35.0.0), NDK r28c, JDK 17+ for
  Gradle (JDK 25 for engine preparation), Gradle 8.14+, cargo-ndk
* the Horizon upstream vendored at the pinned commit (M2 — see
  ENGINE_INTEGRATION_PLAN.md), because the *engine* is the heavyweight
  consumer of wgpu/wasmtime and must be built per-ABI too

Everything is scripted: `tools/build/build-android.sh` →
`tools/build/build-universal-apk.sh` → `tools/validation/verify-abi-apk.sh`.

## Per-ABI engineering notes

* **arm64-v8a** — Starling proves the Horizon family runs here (Vulkan
  on Adreno/Mali). 16 KiB page alignment required for Android 15+ class
  devices; NDK r28c aligns by default, and our build script passes
  `-C link-arg=-z max-page-size=16384` explicitly.
* **armeabi-v7a** — 32-bit: engine RAM headroom is the constraint
  (2.2 GB engine + 32-bit address space). Ship it; the engine manager's
  `min_memory_mb` gate and a low default render distance (4) protect the
  experience. If the vendored upstream turns out not to build for
  armv7, the documented fallback is a 3-ABI universal APK + a clearly
  named arm64-only variant — never a silent omission.
* **x86_64 / x86** — emulator/dev convenience. Same core; engine
  perf claims don't apply.
* **iOS (aarch64-apple-ios)** — separate artifact (xcframework), not in
  the APK at all; Metal, not Vulkan. See IOS_XR_COMPATIBILITY.md.

## Architecture-specific risks to audit at M2 (per build prompt)

When the Horizon workspace is vendored, `tools/validation/audit-abi-deps.sh`
runs per target and records, per ABI:

* any `#[cfg(target_arch)]` / asm / SIMD in the dependency tree
  (`rg -n "target_arch|core::arch|asm!" --type rust`)
* wgpu backend availability (Vulkan vs GLES3 fallback on Android 10
  devices without Vulkan)
* wasmtime (native mods) codegen support for the target
* the linker can actually produce the `.so` (this is the step `cargo
  check` cannot cover)

No incompatible component was found in the audited upstream *today*
(its Android runtime is platform-pure state code, MIT, and upstream CI
compiles it everywhere), but rule 14 applies: no ABI is "supported" until
the APK containing it installs and loads on a device or emulator of that
ABI, and that verification is an open item.
