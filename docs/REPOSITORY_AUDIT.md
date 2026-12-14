# Repository Audit — complete implementation review before M2 execution

Date: 2026-12-14 (session 4). Method: direct inspection of every load-bearing
component (no delegation), cross-checked against STATUS.md claims.
Repo state audited: commit `9f7bcb0` (v0.1.0 push), clean working tree,
in sync with github.com/jisjohnsajan/Project-Aether `main`.

## 1. Verified working (DO NOT rewrite — additive changes only)

| Component | File(s) | Evidence of working state |
| --- | --- | --- |
| In-process JNI JVM host | `crates/jvm-host/src/inproc.rs` (363 lines) | dlopen libjvm → resolve `JNI_CreateJavaVM` → create with launcher options → `run_main("net.minecraft.client.main.Main")`. `AETHER_LIBJVM` override is the Android entry point (step 1 of `locate_libjvm`). One-VM-per-process lock; `DestroyJavaVM` from creating thread. Tested live (build-log 2026-12-14). |
| JNI glue ↔ Kotlin | `crates/aether-ffi/src/jni_glue.rs` (564 lines) | Every `external fun` of `AetherBridge.kt` implemented, `_`→`_1` mangling, out-handle string pattern (`aether_string_read`/`aether_free_string`) with a global registry. Marshaling only. |
| Mojang chain | `crates/metadata`, `download-manager`, `library-manager`, `version-manager` | manifest (932 versions) → version detail → libs + client jar + assets, SHA-1 verified; 1.20.1, 1.20.4 and 1.8.9 exercised (STATUS + TEST_RESULTS). |
| Launch plan assembly | `crates/game-launcher/src/lib.rs` | `build_jvm_args`, `build_game_args`, `build_plan`, both metadata generations; `aether launch --dry-run` verified. |
| Engine registry | `crates/aether-engine-manager/src/lib.rs` | register/select/lifecycle discipline, bounded event queue (4096) → FFI poll channel. |
| Renderer selection | `crates/graphics-core` | gl4es/LTW/GLES/headless policy unit-tested; unsupported features reported, never silent. |
| App scaffolding | `apps/android` (AGP 8.13.2, Kotlin 2.2.20, minSdk 29, compileSdk 36, no abiFilters → universal packaging, `useLegacyPackaging=false`) | 11 screens + AetherRepository poll loop; `System.loadLibrary("aether_ffi")` guarded with honest "not bundled" diagnostic. |
| Scripts | `tools/build/build-android.sh` (cargo-ndk × 4 ABIs → jniLibs), `build-universal-apk.sh`, `tools/validation/verify-abi-apk.sh` (4-ABI presence gate + unexpected-ABI detector) | Consistent with each other; never executed before session 4 (no NDK existed). |

## 2. The M2 gaps found (exact, no euphemism)

1. **No mobile OpenJDK is vendored or bundled.** `upstream-pin.toml` pins
   horizon/starling/ristretto only; `runtimes/` is empty; runtime-manager
   knows how to probe `release`-file JDK layouts (JAVA_HOME / PATH /
   aether-runtimes + adoptium tarball extraction) but nothing populates the
   runtimes dir for Android, and no ABI-pinned mobile OpenJDK artifact exists.
2. **ENGINE_JAVA (id 1) is registered nowhere.** `crates/aether-core/src/lib.rs`
   registers exactly two engines: `HorizonAdapter` (id 0, answers Unavailable
   until vendored) and `LoopbackEngine` (id 2, test). The chain
   `session_start(ENGINE_JAVA)` → game-launcher `build_plan` → jvm-host
   `InProcessJvm::run_main` exists as parts but **no `GameEngine`
   implementation bridges them**. This is the single most important M2 wiring
   gap: without it, no host (and no device) can start the Java engine through
   the session system.
3. **No graphics compatibility layer is built or bundled.** No gl4es source,
   build script, or artifact; LTW not vendored either. Graphics is design +
   unit tests only.
4. **No APK exists** (STATUS.md says so honestly). Gradle wrapper jar not
   shipped; needs `gradle wrapper --gradle-version 8.14` once.
5. **No on-device verification harness/runbook** for the M2 acceptance chain
   (JNI_CreateJavaVM in the app process, API 29, rendering, movement, memory,
   FPS, thermal).
6. **Android transport for download-manager is absent** — the app cannot fetch
   Mojang files itself yet; the M2 PoC must side-load game files via adb
   (documented in the runbook rather than hidden).
7. **Kotlin side has no game-session surface** (no SurfaceView / GL surface /
   touch-forwarding game activity). All 11 screens are application-UI.
   A minimal session surface is required for on-device M2 evidence; it is
   pipeline, not UI polish.

## 3. Environment facts (measured this session; they shape M2 scope)

* No `/dev/kvm`, no emulator: **device-only steps are scripted + documented,
  never claimed**. Software-only emulator options are evaluated in the session
  4 build log; the honest default is qemu-user for JVM native verification.
* Reachable: `dl.google.com`, `maven.google.com`, `services.gradle.org`,
  `github.com`, `api.github.com`, `static.rust-lang.org`, `index.crates.io`,
  `swift.org` (implied by xtool research).
  **NOT reachable: `maven.pojavlauncherd.net`, `repo.pojavlauncherd.net`** —
  mobile OpenJDK therefore comes from the GitHub release artifacts of
  `PojavLauncherTeam/android-openjdk-build-multiarch` (same upstream project,
  different distribution channel).
* Host: Debian 13 x86_64, OpenJDK 21 (21.0.13.1) system JDK, gcc/g++ present;
  cmake/ninja absent until SDK components are installed.
* Rust 1.100.1 present at `.rustup-home/toolchains/1.100.1-x86_64-unknown-linux-gnu`
  (matches the workspace pin); Android targets + cargo-ndk not yet installed.
* 6.6 GB free disk, 4 GB RAM, 2 cores at session start — enough for
  SDK + NDK + per-ABI builds with cleanup discipline; gradle heap lowered
  accordingly (see build log session 4).
* iOS-track fact (user-supplied direction, session 4): **xtool**
  (`xtool-org/xtool`, MIT, v1.24.0 stable / 2.0 beta) builds and deploys iOS
  apps from Linux via SwiftPM — the concrete route around the previous
  "no macOS/Xcode" blocker for the app-shell build. JVM-on-iOS feasibility
  remains a separate, unsolved question (ADR-004).

## 4. M2 execution plan derived from this audit (order matters)

1. Install Android cmdline-tools + NDK r28c + platform/build-tools/cmake.
2. `rustup target add` the 4 Android targets + `cargo install cargo-ndk`.
3. Vendor mobile OpenJDK (17 & 21) for all ABIs upstream actually ships,
   from the pinned GitHub release; ELF-audit every artifact (DT_NEEDED closure,
   `JNI_CreateJavaVM` export); pin in `upstream-pin.toml`; ADR-012 (bundling +
   selection policy: JRE zips ship as APK assets, extracted at first run;
   runtime-MC version matrix per docs/M0/JVM_COMPATIBILITY.md).
4. Implement `engines/java` JavaGameEngine (GameEngine impl over jvm-host +
   game-launcher), register as ENGINE_JAVA=1 in aether-core. Desktop-verified:
   session start on 1.20.1 boots real Main through the session system (fails
   exactly at GLFW on headless — the expected, documented boundary).
5. Cross-compile all 4 ABIs → jniLibs (first real run of build-android.sh).
6. gl4es: vendor ptitSeb/gl4es at a pinned commit, build via NDK+CMake for
   all 4 ABIs, bundle as `libgl4es_115.so`; LTW documented as the 1.17+ path
   (ADR-013). Compilation of the layer is *not* claimed as rendering proof;
   rendering proof requires the device run.
7. Universal APK: 4-ABI Rust libs + 4-ABI gl4es + bundled JRE assets;
   `verify-abi-apk.sh` gate; the APK is listed as existing only after it is
   actually built.
8. Host-side: full test suite re-run + 1.20.1 through Main on Java 21 (17 via
   a real Temurin 17 tarball in runtimes/ if disk allows).
9. Per-ABI native library verification: ELF audit + symbol exports;
   qemu-user load/JVM-create test where the environment permits (labeled
   user-mode emulation, not a device).
10. On-device runbook + harness script (adb install, push verified game files,
    run, collect logcat/FPS/thermal evidence, the 9-point acceptance chain);
    Android-10 (API 29) emulator attempted only if software emulation proves
    viable in-sandbox — otherwise documented as blocked.
11. STATUS.md + build-log session 4 + DELIVERY_REPORT.md + commit + push.

## 5. Rules honored by this audit

No working component was rewritten during the audit (read-only inspection
preceded all session-4 changes). No compatibility claim was upgraded. Every
gap above is stated as a gap because the milestone rule is: compilation alone
proves nothing, and absence of evidence must be documented, not papered over.
