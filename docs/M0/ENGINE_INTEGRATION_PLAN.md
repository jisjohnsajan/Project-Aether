# M0 — Engine Integration Plan (Horizon)

Date: 2026-12-13 · Owner: `engine-native/horizon-adapter` · Companion doc:
ADR-002, ADR-009.

## Current state (honest)

The adapter is **compiled and tested** in this repository with the
upstream deliberately NOT vendored (see STATUS.md): every gameplay call
returns `EngineError::Unavailable("Horizon upstream not vendored in this
build…")` — a clean, explicit failure surfaced to the UI. No stub fakes
playability. The input translation layer (`map_input`) and the
`HorizonUpstream` seam are real, unit-tested code that M2 binds.

## The seam

`engine-native/horizon-adapter` defines `HorizonUpstream` (boot /
start_world / pump_input / set_paused / shutdown) — the only surface the
vendored engine implements. The `GameEngine` contract (aether-api) is
satisfied by `HorizonAdapter` around it. The engine manager owns the
adapter; no UI touches either.

## M2 vendoring recipe

1. `git submodule add https://github.com/horizon-rust/horizon
   engine-native/horizon-upstream` at pin `4613547e…` (recorded in
   `upstream-pin.toml`; bump = deliberate, reviewed change).
2. Workspace: keep it OUT of the Aether workspace; build it as its own
   workspace (it is 80 crates, edition 2024, `rust-version 1.95`).
   The bridge is a thin crate inside its tree that implements
   `HorizonUpstream` against `horizon-client-lib`.
3. Toolchain (Starling-verified set): Rust 1.95+, `aarch64-linux-android`
   (+ the other three ABIs), cargo-ndk, NDK r28c, build-tools 35.0.0,
   platform 36, JDK 25 for preparation, Python 3.10+.
4. Graphics: wgpu creates the surface — Android: `ANativeWindow` from the
   Kotlin `SurfaceView` held by `GameSessionScreen` (the reserved region
   exists for exactly this); iOS: `CAMetalLayer` behind the session's
   MTKView. Vulkan primary, GLES 3 fallback (audited upstream behavior).
5. Input: `map_input` (tested) feeds the upstream `horizon-client-input`
   vocabulary; the upstream `android_runtime.rs` (input-mode state,
   gamepads) is the receiving side — audited at the pin.
6. Lifecycle: engine-manager state machine ↔ activity lifecycle (documented
   in ANDROID_10_COMPATIBILITY.md).
7. Events: upstream log/frame hooks → `EngineEvent` → manager queue +
   forwarder (pipeline already built and tested with the loopback
   harness).

## Game-file preparation (the two supported flows)

Both use the user's own game files; nothing is redistributed:

* **On-device (primary, Phase 2)**: in-app download from authorized
  Mojang endpoints (piston-meta manifest → client jar → SHA-1 verify —
  the plan builder in `aether-version-manager` models exactly these
  steps and is tested), then `horizon-prepare` on-device. Background
  download with resume support (WorkManager) so the OS doesn't kill it.
* **PC-prepared (secondary, Phase 1 expedient)**: the user runs
  `horizon-prepare` on their desktop copy (the audited upstream flow:
  reads `~/.minecraft`, needs JDK 25, writes the derived pack) and
  imports the result via SAF. This is how the community port bootstraps
  today and it needs zero network code in our app.

`aether-version-manager`'s `InstallStep` model renders the real steps in
the Install screen; nothing fakes progress.

## Upstream synchronization

* Pin-based: never track `main`. Every bump = update `upstream-pin.toml`
  + changelog entry + rerun of: our testkit, the loopback integration
  suite, and the engine's own CI check set that applies to the pieces we
  use (its differential harnesses need the game and run on maintainer
  machines — documented, not pretended).
* Application-specific code stays outside the engine tree; our patches
  (if ever needed) go upstream first (MTS-001 §7.1).

## Engine B (JVM track) — separate, later

`docs/engine-research/jvm-research-plan.md` defines the Ristretto gates
(class-file version probe already exists as `engine-java/classfile-probe`
and is tested). No Java engine is registered in the app until those gates
pass; the `EngineId::Java` discriminant is reserved in the wire contract
today so no ABI change is needed then.

## Milestone acceptance (M2, restated from the build prompt)

Build the vendored engine for Android ARM64, package it, launch without
crash, initialize the graphics surface, render a playable world, move
via touchscreen, rotate camera, show real FPS/frame-time, record RAM,
save/reload a test world. Each item maps to a hook that already exists in
this repository (input pipeline, perf telemetry, world manager, session
lifecycle) — the adapter seam is what gets wired.
