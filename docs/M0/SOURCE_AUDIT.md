# M0 — Source Audit

Date: 2026-12-13 · Auditor: Project Aether build (this repository) · Scope: the upstream
projects named in MTS-001 / the build prompt.

## Method

What was actually done, and what was not:

* Horizon was **cloned** at pin `4613547ee6085cf61a39d75947fa50ab83f7afb5`
  (2026-12-13, 13,393 tracked files) and its root `Cargo.toml`, `LICENSE`,
  `README.md`, `.cargo/config.toml` and full file listing were read.
* Starling and Ristretto were audited via their public repository pages,
  release notes and README (no source copied — see LICENSE_AUDIT.md).
* Minecraft version facts were verified against minecraft.wiki and
  minecraft.net.
* NOT done: a line-by-line review of Horizon's ~80 crates (not feasible in
  this environment) and no code was taken from Starling (license forbids it
  and the spec forbids copying its launcher UI anyway).

## Horizon (github.com/horizon-rust/horizon)

Minecraft: Java Edition 26.3 rewritten in Rust. ~12.2k stars. Verified
facts that matter to Aether:

| Fact | Source |
| --- | --- |
| License: LGPL-3.0-or-later for original work; MIT for code merged before the license move | LICENSE file at the pin |
| Rust 1.90+ required (workspace `rust-version = 1.95`), edition 2024, ~80-crate workspace | root Cargo.toml |
| Renders through wgpu; vendors a patched wgpu-hal 30.0.1 + naga + libmimalloc-sys under `third_party/` | root Cargo.toml `[patch.crates-io]` |
| "Terrain up to 1,024 chunks away" (our adapter's max_render_distance source) | README |
| "Java mod jars do not run" — native mod system is Rust→Wasm (`.hmod`) | README, Mods section |
| Game files come from the user's own copy: `horizon-prepare` reads `~/.minecraft` `versions/26.3/`, `libraries/`, `assets/` + the 26.3 server jar, verified against `research-lock.json` checksums | README, Build from source |
| Needs JDK 25 (one-time preparation) and Python 3.10+ | README, Build from source |
| Upstream already contains an Android input runtime: `crates/horizon-client-render/src/android_runtime.rs` + `android_gamepad.rs`, adapted from Starling (MIT) | cloned source at the pin |
| Multiplayer: joins offline-mode servers; "cannot sign in to a Microsoft account yet" | README, Known issues |
| Launcher is a separate workspace member (excluded from the game workspace) | root Cargo.toml `exclude` |
| 281 differential harnesses against vanilla; "100% parity" claim is their own audit language | README, Project status |

Upstream officially supports Windows/macOS/Linux. Mobile is community
territory — which is exactly the gap Aether fills.

## Starling (github.com/starling-client/starling) — reference only

"Starling, formerly Horizon Android": a lightweight Android port of
Minecraft: Java Edition 26.3, built on Sunrise (a Horizon fork). Facts used
as our mobile integration reference (no code copied):

* License: **PolyForm Shield 1.0 with Starling Additional Terms** for new
  code — source-available, NOT open source. Treated strictly as
  documentation.
* Release APKs cover **all four ABIs** (arm64-v8a, armeabi-v7a, x86, x86_64)
  — evidence that the Horizon code family cross-compiles to every ABI we
  target.
* Rendering: Vulkan; toolchain: Rust 1.90+, `aarch64-linux-android` target,
  cargo-ndk, Android SDK build-tools 35.0.0 / platform 36, NDK r28c, JDK 25,
  Python 3.10+.
* Game files: nothing in the APK; downloaded from Mojang's servers on the
  phone or prepared from the user's desktop copy. Sign in with a Microsoft
  account that owns the game, or offline play.
* Touch controls: movable/resizable/fade-able layout, Bedrock control modes
  (stick fixed/floating, D-pad), controller support, Bedrock inventory.
* Tested on devices incl. POCO F6 Pro (SD 8 Gen 2), Tecno Pova 7, Redmi
  Note 8 — an Android-10-class Redmi is inside our target envelope.

Community data point (r/rust port thread, Rayan-XOO): wgpu on Android runs
Vulkan with a GLES 3 fallback; a single native APK ~18 MB; ~2.2 GB RAM in
use on a Galaxy S25; the `horizon-prepare` derived pack can be generated
once on a PC (we adopt both flows — see ENGINE_INTEGRATION_PLAN.md).

## Ristretto (github.com/theseus-rs/ristretto) — JVM research candidate

Async JVM in Rust: class loading, bytecode interpretation, Cranelift JIT,
generational Immix GC (zero-STW), threads, reflection, full JNI, complete
JDK toolchain. Java 8/11/17/21/25 conformance (1,621 tests). Platforms:
x86_64, aarch64, riscv64, wasm32-wasip3. License Apache-2.0/MIT.
Performance ~4.84× slower than OpenJDK C2 geomean; higher memory footprint
in some workloads. Version audited: 0.18.1 (crates.io).

Evaluation gates (NOT a compatibility claim): see
`docs/engine-research/jvm-research-plan.md`.

## Minecraft Java Edition 26.3

"Wilderness Bound" game drop, released 2026-09-15 (minecraft.wiki).
Minecraft switched to calendar-year version numbering ("26" = 2026)
per minecraft.net's "Minecraft new version numbering system" article.
As of 2026-12-13, 26.3 is the current Java release — matching MTS-001's
"Horizon 26.3" reference exactly.

## What this means for Aether

1. The engine adapter targets a real, actively-developed Rust engine —
   not vaporware.
2. Upstream is mobile-aware (Android input runtime merged) but has no
   shipped Android app; our value-add is the platform + experience.
3. The four-ABI universal APK goal is realistic (Starling ships exactly
   that), with Vulkan primary + GLES3 fallback as the graphics strategy.
4. Memory budgeting must assume ~2.2 GB engine RAM on flagship silicon —
   far more than mid-range devices have; mid-range defaults must start
   conservative (render distance 8, resolution scale 0.85).
5. Microsoft sign-in does not exist upstream yet, so the initial product's
   online features are bounded by what Horizon supports (offline-mode
   servers); we never implement any bypass.
