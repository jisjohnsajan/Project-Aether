# Project Aether

A mobile-first platform for **Minecraft: Java Edition** compatibility:
the **genuine JVM launch chain** (real Mojang metadata, verified runtimes and
downloads, original unmodified game jars launched through a real JVM),
a Rust core, dual-engine architecture (native Horizon engine + Rust JVM
research track), Android-first with iOS to follow — with a launcher, world
manager, customizable touch controls, version management, performance
telemetry and a C ABI shared by both mobile frontends.

> Not an official Minecraft product. Not approved by or associated with
> Mojang or Microsoft. Aether ships no Minecraft files: you play on the
> files from your own, legally obtained copy (see docs/M0/LICENSE_AUDIT.md).

## What actually runs today

Verified on this repository's build host (Linux x86_64, rustc 1.100.1 —
logs in `docs/build-logs/`):

* **Genuine JVM launch chain (session 2)** — 14 crates that fetch the real
  piston-meta manifest, resolve per-version Java requirements (live-verified
  components incl. the new `java-runtime-epsilon`/Java 25 era), download and
  SHA-1-verify original game files (libraries, natives, client jar), build
  exact official-launcher-shaped commands for both metadata generations, and
  launch the **original unmodified Minecraft jar on a real JVM** with full
  lifecycle + crash diagnostics: 1.20.4 executed through
  `net.minecraft.client.main.Main` on Java 21 until (headless) GLFW init —
  see docs/TEST_RESULTS.md. Plus the engine-independent semantic input model
  with LWJGL2/GLFW3 adapters, and a renderer-selection model (gl4es / LTW)
  that reports unsupported features instead of silently failing.
* **Rust core (session 1)** — 16-crate application workspace: engine contract + manager
  (no silent engine switching, capability gating), input system, control
  profiles (TOML, validated), settings, storage (atomic writes,
  checksummed world backups), version manager (manifest model + SHA-1
  verification + install plans), world manager, performance telemetry
  (FPS, 1% low, jitter, real RSS), logging with credential redaction.
  **81 unit/integration tests passing.** The merged workspace runs
  **135 tests, 0 failures**.
* **C ABI** (`platform/include/aether.h`) implemented by
  `libaether_ffi.so` and **verified from real C code** (gcc-compiled
  smoke test, 29/29 checks) — including a loopback engine session,
  input routing, performance snapshot and typed error paths.
* **JNI adapter** for Android (feature `android-jni`), cross-checked for
  all four Android ABIs.
* **`aethercli`** — `doctor`, `selftest` (19/19 checks pass), worlds,
  settings, profiles.
* **Cross-target compilation**: `cargo check` succeeds for
  aarch64/armv7/i686/x86_64 `*-linux-android` and `aarch64-apple-ios`.
* **Frontend sources** — Kotlin/Compose Android app (11+ screens) and
  SwiftUI iOS app, written to the same ABI (not compiled here: no
  Android SDK, no macOS — see STATUS.md).

## What does not run yet (read STATUS.md first)

No APK artifact, no engine gameplay on any device: the Horizon upstream
is integrated at the adapter-seam level and honestly returns
`Unavailable` until milestone M2 (vendoring + Android toolchain). The
Java launch chain is proven on desktop Linux — the original jar runs on
a real JVM up to (headless) display init — and, since session 3, the
**in-process JNI host** (the Android mechanism: dlopen libjvm →
`JNI_CreateJavaVM`) is implemented and verified: a genuine JVM boots
inside the Rust process, real Mojang library code executes in it, and
the real `net.minecraft.client/main/Main` resolves over the real 1.20.1
classpath (`aether jvm-smoke --version 1.20.1`). Mobile graphics/input
bridging (gl4es/LTW, GLFW callbacks, on-device mobile OpenJDK runtime)
is the remaining M2 work. We do not claim device compatibility we have
not tested.

## Repository map

```text
crates/                aether-{api,logging,input,controls,settings,storage,
                       version-manager,world-manager,performance,
                       engine-manager,test-engine,core,ffi}
crates/ (launch       metadata, runtime-manager, download-manager,
 chain, session 2)    library-manager, version-manager, game-launcher,
                       game-lifecycle, jvm-host, input-core, input-java,
                       graphics-core, diagnostics, aether-foundation
engine-native/         horizon-adapter (the integration seam, audited facts)
engine-java/           classfile-probe (JVM research gate tool)
platform/include/      aether.h — the C ABI contract (both apps + C tests)
apps/android/          Kotlin + Jetpack Compose application (source)
apps/ios/              SwiftUI application + XcodeGen project.yml (source)
config/                default settings, performance profiles, control layouts
docs/                  M0 audits, ADR-001..010, engine research, build logs
tools/                 build + validation scripts (universal APK, iOS, ABI checks)
tools/aether-cli/      `aether` CLI: manifest/inspect/audit/prepare/
                       runtimes/install-runtime/launch/report/keymap
tests/integration/     end-to-end integration test crate
upstream-pin.toml      pinned upstream revisions (P7: reproducibility)
```

## Quick start (host)

```sh
cargo test --workspace                 # 135 tests
cargo run -p aether-core --bin aethercli selftest
./tools/validation/run-ffi-smoke.sh   # C ABI from real C code

# genuine JVM launch chain (downloads real files; needs network + a JVM):
AETHER_HOME=./aether-data cargo run -p aether-cli --bin aether -- prepare 1.20.4
AETHER_HOME=./aether-data cargo run -p aether-cli --bin aether -- launch 1.20.4 --dry-run
AETHER_HOME=./aether-data cargo run -p aether-cli --bin aether -- launch 1.20.4 --heap 512
cargo test -p aether-cli --test live -- --ignored   # live Mojang metadata tests
```

Mobile builds: `tools/build/build-universal-apk.sh` (Android, needs
SDK/NDK) and `tools/build/build-ios.sh` (needs macOS) — see BUILDING.md.

## Documentation index

* docs/M0/ — SOURCE_AUDIT, ABI_COMPATIBILITY, ANDROID_10_COMPATIBILITY,
  IOS_XR_COMPATIBILITY, LICENSE_AUDIT, ENGINE_INTEGRATION_PLAN,
  IMPLEMENTATION_ROADMAP, JVM_COMPATIBILITY, VERSION_COMPATIBILITY,
  GRAPHICS_COMPATIBILITY, INPUT_ARCHITECTURE
* docs/TEST_RESULTS.md — session 2 verified-launch evidence
* docs/adr/ — ADR-001 … ADR-010
* docs/engine-research/jvm-research-plan.md
* docs/build-logs/ — verified build/test evidence
* STATUS.md — the honest scoreboard

License: MIT for Aether's original work (LICENSE); third-party notices
in THIRD_PARTY_NOTICES.md; upstream pins in upstream-pin.toml.
