# STATUS — the honest scoreboard

Updated: 2026-12-14, end of session 3. This file separates what
was **actually built and verified** from everything else, because the
build prompt forbids claiming success without build output and forbids
claiming device compatibility without a device.

## Verified in this repository

Session 3 evidence: **docs/build-logs/2026-12-14.md** (in-process JVM host);
sessions 1–2 evidence: docs/build-logs/2026-12-13.md.

| Item | Evidence |
| --- | --- |
| Workspace builds (26 crates, Linux x86_64, rustc 1.100.1) | cargo build finished, 0 errors |
| Unit + integration tests | **137 passed, 0 failed** |
| **In-process JVM host** (dlopen libjvm.so → JNI_CreateJavaVM → class lookups → DestroyJavaVM), the Android mechanism, on the installed OpenJDK 21 | `in_process_jvm_full_lifecycle ... ok`; `aether jvm-smoke` → **JVM-SMOKE: PASS** |
| **Real Mojang chain, live**: manifest (932 versions) → 1.20.1 metadata → 52 libraries + client jar + asset index, **all SHA-1 verified** (77.3 MB, zero failures) | `aether prepare 1.20.1`; client sha1 0c3ec587af28e5a785c0b4a7b8a30f9a8f78f838 |
| **Real Mojang code executed inside the Rust-hosted in-process JVM** (brigadier from a SHA-1-verified jar) | `AETHER_LIVE=1 cargo test -p jvm-host --test live_mojang_in_jvm` → ok |
| **`net.minecraft.client/main/Main` RESOLVED in the hosted JVM over the real 1.20.1 classpath** (53 entries) | `aether jvm-smoke --version 1.20.1` → JVM-SMOKE: PASS |
| Launcher chain (12 crates incl. jvm-host) cross-checks **TLS-free** for all 4 Android ABIs + aarch64-apple-ios | `cargo check -p … --target <abi>` all PASS (2026-12-14 log) |
| CLI selftest (storage, settings, worlds, profiles, engines, session, input, events, telemetry, backups, doctor) | **19/19 PASS** |
| C ABI exercised from gcc-compiled C code | **29/29 PASS** |
| JNI adapter cross-check (`android-jni`, aarch64) | Finished, 0 errors |
| Shipped config files parse & validate | tests in aether-settings/-controls |
| CLI selftest (storage, settings, worlds, profiles, engines, session, input, events, telemetry, backups, doctor) | **19/19 PASS** |
| C ABI exercised from gcc-compiled C code | **29/29 PASS** |
| Cross-target `cargo check` (4 Android ABIs + aarch64-apple-ios) | all Finished, 0 errors |
| JNI adapter cross-check (`android-jni`, aarch64) | Finished, 0 errors |
| Shipped config files parse & validate | tests in aether-settings/-controls |

## Explicitly NOT done — and why, exactly

1. **No APK exists.** This sandbox has no Android SDK, NDK, or Gradle
   (verified by inspection), and installing a full toolchain was not
   feasible in this session. Everything needed to produce the universal
   APK is scripted and honest:
   `tools/build/build-universal-apk.sh` → per-ABI cargo-ndk builds
   (`--no-default-features --features android-jni`) → Gradle →
   `tools/validation/verify-abi-apk.sh` (fails unless all four
   `lib/<abi>/libaether_ffi.so` are present). Do not call any build
   without this file's checks.
2. **No gameplay on any device.** The Horizon engine is integrated at
   the adapter seam only; until milestone M2 (vendoring at the pinned
   commit in an Android-equipped environment), the native engine
   answers `Unavailable` with an exact message, and the session UI
   shows a diagnostic screen. No fake gameplay exists anywhere in this
   codebase.
3. **iOS not built.** No macOS/Xcode exists here. Source + project.yml +
   build script are complete for an equipped machine; first-build notes
   are in apps/ios/README.md.
4. **No device/emulator testing at all** (no devices). Per the build
   prompt's rule 14, nothing in this repository claims device
   compatibility.
5. **The Java game itself has not been booted** — the *hosting* is now
   real and verified: Rust creates a genuine JVM in-process (JNI_CreateJavaVM),
   resolves and executes real Mojang library code in it, and the real
   `net.minecraft.client.main.Main` resolves over the real 1.20.1 classpath
   (see build-logs/2026-12-14.md). What remains for M2: do this **on an Android
   device** with a bundled mobile OpenJDK build + the GL/AL compatibility
   layer (surface, input, audio), which needs the Android toolchain (item 1).
   `classfile-probe` gate tool: implemented and tested.
6. **Accounts/authentication not implemented** — by decision (ADR-007),
   the Microsoft flow lands with the online-services milestone; the
   Accounts screens say so plainly rather than faking a login.
7. **Version downloads not implemented** (model + verification + plan
   are, with an injected transport; the HTTP client belongs to the
   platform layer).
8. **Engine capability data is audit-sourced** and correct as of the
   pinned upstream commit (2026-12-13). It must be re-checked on every
   pin bump.

## Known minor items (non-blocking, recorded for the next session)

* Some cosmetic compiler warnings remain (brace style in macro call
  sites, unused imports in the test-only crate's lib target).
* The Android app's `AetherBridge.kt` declares its `external fun`s with
  the out-handle pattern (`out: LongArray` + `aether_string_read`/
  `aether_free_string`); the Rust side ships the matching JNI adapter
  (feature `android-jni`, symbol names JNI-mangled `_`→`_1`), so the
  entire Kotlin app binds without changes. The adapter cross-checks on
  all four Android ABIs.
* iOS Swift models must tolerate the wire's exact enum casing (they
  were written case-insensitive by design; re-verify on first compile).

## Definition of done for the NEXT session (M2 entry criteria)

1. Android SDK + NDK r28c environment available.
2. `tools/build/build-universal-apk.sh` runs end-to-end.
3. Horizon vendored at pin; adapter wired (`HorizonUpstream`
   implementation inside the engine tree).
4. `verify-abi-apk.sh` green on all four ABIs; install + `System.
   loadLibrary` verified per ABI on device/emulator.
5. Loopback session replaced by real engine session on a test device;
   MTS-001 §15 acceptance list re-run with real numbers.


---

# Session 2 — the genuine JVM launch chain (M1 + M2 desktop proof)

Scope: implement the primary engine path the project spec requires — real
metadata, real runtimes, verified original files, and a real launch of the
unmodified game jar — while leaving session 1's application layer intact.

## Verified in this session (evidence: docs/TEST_RESULTS.md)

| Item | Evidence |
| --- | --- |
| Merged 30-crate workspace builds | `cargo build` finished, 0 errors |
| Full test suite | **135 passed, 0 failed** (81 session-1 + 54 new) |
| Live Mojang metadata tests | 3/3 (manifest 932 versions; real javaVersion assertions incl. the new `java-runtime-epsilon`/Java 25 era for 26.4) |
| Version preparation with SHA-1 verification | 1.20.4: 52 libraries + client jar, 79.8 MB, 0 failures; 1.8.9: 31 artifacts + 2 natives jars extracted (6 .so), 0 failures |
| Exact launch command (both metadata generations) | `aether launch --dry-run`; metadata-derived JVM args, 53-entry classpath |
| **Real launch of the original 1.20.4 jar on Java 21** | ran through `net.minecraft.client.main.Main`; vanilla log states `Is Modded: Probably not. Client jar signature and brand is untouched`; stopped exactly at GLFW init on the headless host with full crash diagnostics on both sides |
| Runtime compatibility gate | 1.8.9 correctly refused on Java 21; `--allow-incompatible-java` override captured the genuine libjawt failure |
| Input layer | semantic model + LWJGL2/GLFW3 keymaps (`aether keymap`), profiles/mirroring/deadzones — unit-tested |
| Renderer selection model | gl4es/LTW policy with explicit unsupported-feature reporting — unit-tested |

## Explicitly NOT done (unchanged from session 1, plus)

5. **No on-GPU rendering** — the JVM chain is proven to window-creation on a
   headless Linux host; the Android JNI host + gl4es/LTW bridge + GLFW
   callback injection are the next milestone (M3–M6). No device, no APK.
6. **Microsoft authentication** — offline dev credentials only (token "0");
   MSA device-code flow needs a registered client id and is not started.
7. **Assets** — index download implemented and verified; object download
   implemented (`--assets`) but not exercised (not needed pre-render).
