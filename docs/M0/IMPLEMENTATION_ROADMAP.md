# M0 — Implementation Roadmap

Date: 2026-12-13 · Status legend: **DONE** (built+tested in this
repository, logs in `docs/build-logs/2026-12-13.md`) · **READY** (source
complete, needs an environment this sandbox lacks) · **PENDING** (not
started).

## M0 — Research & repository foundation — **DONE**

| Deliverable (from the build prompt) | Status | Where |
| --- | --- | --- |
| Horizon source audit | DONE (partial-depth, stated) | docs/M0/SOURCE_AUDIT.md |
| Starling integration audit | DONE (reference-only) | docs/M0/SOURCE_AUDIT.md |
| iOS feasibility audit | DONE (blocker identified) | docs/M0/IOS_XR_COMPATIBILITY.md |
| Licensing report | DONE | docs/M0/LICENSE_AUDIT.md |
| Rust JVM feasibility report | DONE (gates defined; candidate audited) | docs/engine-research/jvm-research-plan.md |
| Repository creation | DONE | this repo |
| Architecture decision records | DONE | docs/adr/ADR-001…010 |
| ABI compatibility audit | DONE | docs/M0/ABI_COMPATIBILITY.md |
| Android 10 compatibility audit | DONE | docs/M0/ANDROID_10_COMPATIBILITY.md |

## M1 — Project foundation — **DONE**

* Cargo workspace: 16 crates (13 application crates, horizon-adapter,
  classfile-probe, integration-tests). Builds clean on Linux
  (rustc 1.100.1) and cross-checks on all 4 Android ABIs + iOS.
* Engine abstraction (`GameEngine` trait + manager with no-silent-switch,
  capability gating), logging with credential redaction, settings, world
  manager, control profiles, performance telemetry, version manager, and
  the C ABI + JNI layer: **81 tests passing**.
* CLI (`aethercli` at M0 time; today `aether` in `tools/aether-cli` — see
  README quick start) with `doctor`/`selftest`: 19-check end-to-end selftest
  passing on this machine.
* C-level ABI verification: 29/29 checks from real gcc-compiled C code.

## M2 — First Android engine integration — **IN-SANDBOX HALF EXECUTED (session 4); DEVICE HALF OPEN**

Session 4 (2026-12-14): ENGINE_JAVA live-verified on the host through the
session system (real 1.20.1 → original `Main`, Java 17 + 21, Mojang's own
"Is Modded: Probably not"), mobile OpenJDK 17 bundled for all four ABIs,
gl4es built for all four ABIs, universal APK built/dev-signed/verified
(DELIVERY_REPORT.md). What remains is the on-device half of
`docs/android-runbook.md` (JNI_CreateJavaVM in the app process on an
Android 10 phone, graphics surface, playable world, touch movement,
camera, FPS overlay, RAM) — no device exists in the sandbox. Recipe:
docs/M0/ENGINE_INTEGRATION_PLAN.md.

## M3 — Universal APK — **EXECUTED (session 4): built, dev-signed, verified**

`tools/build/build-android.sh` builds all four ABIs with cargo-ndk
(16 KiB page alignment, `--no-default-features --features android-jni`),
copies to `app/src/main/jniLibs`, then Gradle assembles the universal APK;
`tools/validation/verify-abi-apk.sh` fails unless all four
`lib/*/libaether_ffi.so` entries exist in the APK. **Executed in session
4 with an SDK/NDK-equipped environment**: `ProjectAether-universal-0.1.0.apk`
(209 082 342 bytes, development-signed, 12/12 gate pass — SHA-256 in
DELIVERY_REPORT.md). On-device install/loadLibrary verification remains
open (runbook §0).

## M4 — Application experience — **READY (source) + runtime DONE for core**

Compose app screens (welcome/home/install/accounts/worlds/create/settings/
controls editor/graphics/performance/about/session) written; control
editor drag/resize/opacity/mirror flows call the real core. Core-side
worlds/controls/settings/perf are DONE+tested; the *UI* needs a real
device/emulator to be exercised.

## M5 — iOS — **READY (source), execution PENDING (needs macOS)**

SwiftUI app + XcodeGen + bridging header + build script delivered; core
cross-checks on aarch64-apple-ios. See IOS_XR_COMPATIBILITY.md.

## M6 — JVM research & Java compatibility — **PENDING (tool READY)**

`classfile-probe` (tested) is the first gate tool; gates and roadmap in
docs/engine-research/jvm-research-plan.md. Runs parallel, never blocks the
native MVP (enforced by feature flags, not by promises).

## The honest scoreboard

| Claim | True today? |
| --- | --- |
| Rust core builds + 81 tests pass on this machine | YES (logged) |
| C ABI verified from C code (29/29) | YES (logged) |
| Core cross-compiles to 4 Android ABIs + iOS | YES (cargo check, logged) |
| Universal APK artifact exists | **NO** — no Android SDK here; script-ready only |
| Engine gameplay on any device | **NO** — upstream not vendored yet (M2) |
| iOS build | **NO** — no macOS here; source-complete only |
