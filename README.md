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

## What actually runs today — and on which tier it was verified

Two verification tiers, kept strictly separate. **Host evidence is not
device evidence**, and this repository never mixes them.

**Tier 1 — verified on the build host** (Linux x86_64, rustc 1.100.1;
session-4 evidence: `docs/build-logs/2026-12-14-session4.md`):

* **144 tests passing** across the 31-crate workspace — 68 test suites,
  0 failures (one load-induced flake documented, then 3/3 in isolation).
* **ENGINE_JAVA (engine id 1) is wired through the real session system**:
  session start → Mojang metadata → classpath → in-process
  `JNI_CreateJavaVM` → the **original unmodified
  `net.minecraft.client.main.Main`** (`engines/java`, live test).
* **Host-side session verification on both Java 17 and Java 21**: Minecraft
  1.20.1 hosted on system Java 21 (21.0.13.1) **and** on Temurin Java 17
  (17.0.21.1 — Mojang's required runtime for 1.20.1, selected via
  `AETHER_LIBJVM`). In both runs the game's own crash report states
  *"Is Modded: Probably not. Client jar signature and brand is untouched"*
  and execution stops exactly at GLFW window creation — the documented
  headless-host boundary.
* **Mobile OpenJDK 17 vendored for all four ABIs** — including both 32-bit
  ABIs (armeabi-v7a ARM, x86 i386) — PojavLauncherTeam builds
  (`jre17-ec28559`), ELF-audited per artifact (machine class, bionic-only
  dependency closure, `JNI_CreateJavaVM` exported). ADR-012,
  `runtimes/openjdk-mobile/MANIFEST.md` + `SHA256SUMS`.
* **gl4es built for all four ABIs** at the pinned upstream commit
  (ADR-013); every packaged `.so` machine-verified by `readelf`.
  Compilation of the translation layer is **not** a rendering claim.
* **The universal APK exists — built, zipaligned, development-signed and
  gate-verified**: `ProjectAether-universal-0.1.0.apk`, 209 082 342
  bytes, 1072 files, signed with the APK Signature Scheme v3 (dev cert
  SHA-256 `879f78c8…8a449fc`). `tools/validation/verify-abi-apk.sh` →
  **PASS 12/12**: for every ABI the Rust core (`libaether_ffi.so`),
  `libgl4es.so` and the JRE 17 asset are all present and nonzero. Full
  details and checksums: `DELIVERY_REPORT.md`.
* Everything from sessions 1–3 still stands: real Mojang manifest
  (932 versions), SHA-1-verified downloads (52 libraries + client jar +
  asset index for 1.20.1 — zero failures), exact official-launcher-shaped
  commands for both metadata generations, the in-process JVM host
  mechanism itself, the C ABI verified from gcc-compiled C code (29/29),
  CLI selftest (19/19), and cross-target `cargo check` for all four
  Android ABIs + `aarch64-apple-ios`.

**Tier 2 — Android device verification: NOT PERFORMED.** No device was
attached and no emulator was possible in the build sandbox (no `/dev/kvm`).
**Title-screen rendering and actual gameplay remain unverified.**
On-device `JNI_CreateJavaVM`, Android 10 / API-29 behavior, per-ABI
`System.loadLibrary`, player movement, world save, memory/FPS/thermal are
all still open, and each has its exact acceptance command scripted in
`docs/android-runbook.md`. Nothing in this repository claims device
compatibility, graphics initialization or gameplay without device evidence.

## What does not run yet (read STATUS.md first)

* **On-device gameplay** — the Java engine chain is proven on the host up
  to the headless GLFW boundary; the same chain has never been run on an
  Android device. The remaining M2 work is the on-device half of
  `docs/android-runbook.md` (surface/GLFW bridge, title screen, world,
  movement, save, thermal).
* **Rendering** — gl4es is bundled and compiled, not exercised; the live
  surface bridge (ANativeWindow → EGL → GLFW callback shim) is open
  device-side work (ADR-013).
* **The native Horizon engine** — integrated at the adapter seam only;
  honestly answers `Unavailable` until vendored (M3+ track).
* **iOS** — SwiftUI app source + XcodeGen project; xtool is pinned and
  evaluated (`docs/ios/XTOOL_EVALUATION.md`) but no macOS/Apple toolchain
  was available here.
* **Microsoft authentication, in-app version downloads** — by decision
  (ADR-007), later milestones; the app says so plainly rather than faking.

## Repository map

```text
crates/                aether-{api,logging,input,controls,settings,storage,
                       version-manager,world-manager,performance,
                       engine-manager,test-engine,core,ffi},
                       metadata, runtime-manager, download-manager,
                       library-manager, version-manager, game-launcher,
                       game-lifecycle, jvm-host, input-core, input-java,
                       graphics-core, diagnostics, aether-foundation
engines/java/          aether-java-engine (ENGINE_JAVA, id 1) + live test;
                       classfile-probe (JVM research gate tool)
engine-native/         horizon-adapter (the integration seam, audited facts)
runtimes/              openjdk-mobile: vendored Pojav JRE 17 ×4 ABIs
                       (+ Termux JRE 21 aarch64), MANIFEST + SHA256SUMS
native-libraries/      gl4es-upstream (source at pin; gitignored)
platform/include/      aether.h — the C ABI contract (both apps + C tests)
apps/android/          Kotlin + Jetpack Compose application (built this
                       session: universal APK; JreInstaller, GameSessionScreen)
apps/ios/              SwiftUI application + XcodeGen project.yml (source)
config/                default settings, performance profiles, control layouts
docs/                  M0 audits, ADR-001..013, android-runbook, build logs,
                       REPOSITORY_AUDIT (pre-M2 evidence), ios, engine research
tools/                 build + validation scripts (universal APK, gl4es,
                       runtimes, release publishing) + `aether` CLI
tests/integration/     end-to-end integration test crate
upstream-pin.toml      pinned upstream revisions (P7: reproducibility)
```

## Quick start (host)

```sh
cargo test --workspace                    # 144 tests, 68 suites
cargo run -p aether-cli --bin aether -- selftest        # 19/19 checks
./tools/validation/run-ffi-smoke.sh       # C ABI from real C code

# genuine JVM launch chain (downloads real files; needs network + a JVM):
AETHER_HOME=./aether-data cargo run -p aether-cli --bin aether -- prepare 1.20.1
AETHER_HOME=./aether-data cargo run -p aether-cli --bin aether -- launch 1.20.1 --dry-run
AETHER_HOME=./aether-data cargo run -p aether-cli --bin aether -- jvm-smoke --version 1.20.1
cargo test -p aether-cli --test live -- --ignored   # live Mojang metadata tests

# the session-4 headline: real 1.20.1 through the session system
# (child-process harness; see docs/build-logs/2026-12-14-session4.md):
AETHER_LIVE=1 cargo test -p aether-java-engine          # both JDKs, see log
```

Android delivery: `tools/build/build-universal-apk.sh` (all four ABIs,
bundled JRE + gl4es, then `verify-abi-apk.sh`); artifact facts and
checksums in `DELIVERY_REPORT.md`. iOS: `tools/build/build-ios.sh` (needs
macOS, or the pinned xtool route).

## Documentation index

* DELIVERY_REPORT.md — session-4 artifact facts (APK size/SHA-256,
  signing, ABI verification, test results, verification boundary)
* STATUS.md — the honest scoreboard
* docs/build-logs/ — verified build/test evidence per session
* docs/TEST_RESULTS.md — session-2 launch-chain evidence
* docs/REPOSITORY_AUDIT.md — pre-M2 audit (historical, preserved as found)
* docs/android-runbook.md — the on-device acceptance script (open)
* docs/adr/ — ADR-001 … ADR-013
* docs/M0/ — source/ABI/license/JVM/graphics audits and the roadmap
* docs/engine-research/jvm-research-plan.md
* docs/ios/XTOOL_EVALUATION.md

License: MIT for Aether's original work (LICENSE); third-party notices
in THIRD_PARTY_NOTICES.md; upstream pins in upstream-pin.toml.
