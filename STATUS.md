# STATUS — the honest scoreboard

Updated: 2026-12-14, session 5 (v0.1.0 release investigation + v0.1.1-rc1).
This file separates what was **actually built and verified** from
everything else, because the build prompt forbids claiming success
without build output and forbids claiming device compatibility without
a device.

## Session 5 — v0.1.0 "engine not bundled" investigation (evidence: docs/build-logs/2026-12-14-session5-v0.1.0-investigation.md)

| Item | Evidence |
| --- | --- |
| **Reported issue reproduced as a deterministic code path, not a packaging defect**: the published v0.1.0 APK (downloaded fresh; SHA-256 == published) contains every entry for all four ABIs, all `.so` uncompressed + 16 KiB-aligned + correct ELF machines + bionic-only DT_NEEDED; `System.loadLibrary` has no packaging-level failure mode | ZIP/ELF audit in the session-5 log |
| **Root cause**: Play selected the first registered engine = Horizon (id 0, honestly Unavailable since upstream is not vendored) and `GameSessionScreen` rendered ANY Unavailable as the false "APK does not include libaether_ffi.so" screen; `AetherBridge` also swallowed load exceptions with no logging | code trace in the session-5 log |
| **Fix (v0.1.1-rc1)**: Play prefers ENGINE_JAVA (id 1); three honest diagnostics (real load exception / engine's own reason via `aether_last_error` / status+reason); "still initializing" message; load failures logged with stack traces | app sources; fix strings verified present in the built APK's resources/DEX |
| **RC rebuilt + gated**: `gradlew assembleRelease` → BUILD SUCCESSFUL; native libs reused bit-identical from v0.1.0 (all 8 SHA-256 equal); new dev cert; `apksigner verify` → Verifies; hardened `verify-abi-apk.sh` → PASS | session-5 log §5 |
| **RC NOT device-verified** — labeled release candidate for exactly that reason; v0.1.0 stays published untouched | runbook acceptance open |

## Session 4 — M2 in-sandbox (evidence: docs/build-logs/2026-12-14-session4.md)

| Item | Evidence |
| --- | --- |
| Full test suite (31 workspace members incl. engines/java) | **68 suites, 144 passed, 0 failed** |
| **ENGINE_JAVA (id 1) implemented and live-verified through the session system** — `aether-java-engine` bridges session start → metadata → classpath → in-process `JNI_CreateJavaVM` → original `net.minecraft.client.main.Main` | live test `AETHER_LIVE=1 cargo test -p aether-java-engine` → ok, both runtimes |
| **Real MC 1.20.1 hosted on Java 21** (system 21.0.13.1) | `AETHER-JAVA: JVM-CREATED java.version=21.0.13.1 ... MAIN-INVOKED net.minecraft.client.main.Main`; game's own crash report "Is Modded: Probably not", Failed to initialize GLFW (headless boundary) |
| **Real MC 1.20.1 hosted on Java 17** (Temurin 17.0.21.1 via AETHER_LIBJVM) | same markers; LWJGL 3.3.1 build 7 in the game's own report; Mojang's required runtime for 1.20.1 |
| **Mobile OpenJDK vendored + bundled** — Pojav JRE 17 for **all four ABIs incl. both 32-bit** (armeabi-v7a ARM, x86 i386), ELF-audited, bionic-only closure, `JNI_CreateJavaVM` exported | `runtimes/openjdk-mobile/MANIFEST.md` + SHA256SUMS; ADR-012 |
| **gl4es built for all four ABIs** (machine-verified per ABI) | ADR-013; readelf table in session-4 log |
| **THE UNIVERSAL APK EXISTS — built, zipaligned, dev-signed, verified** | `ProjectAether-universal-0.1.0.apk`, 209 082 342 bytes, 1072 files; `verify-abi-apk.sh` → **PASS (12/12)**: per ABI Rust core + gl4es + JRE17 asset |
| Adoptium runtime-install bug found & fixed (API 404 → 200) | `runtime-manager` URL now `/v3/assets/latest/<major>/hotspot`; JDK 17 install then succeeded |
| Xtool evaluated for the iOS app layer (MIT, pinned as tooling) | `docs/ios/XTOOL_EVALUATION.md` |

## Verified in sessions 1–3 (evidence: docs/build-logs/2026-12-13.md, 2026-12-14.md)

| Item | Evidence |
| --- | --- |
| Workspace builds (Linux x86_64, rustc 1.100.1; 30 crates at the time, 31 members today incl. engines/java) | cargo build finished, 0 errors |
| Unit + integration tests | **137 passed, 0 failed** |
| **In-process JVM host** (dlopen libjvm.so → JNI_CreateJavaVM → class lookups → DestroyJavaVM), the Android mechanism, on the installed OpenJDK 21 | `in_process_jvm_full_lifecycle ... ok`; `aether jvm-smoke` → **JVM-SMOKE: PASS** |
| **Real Mojang chain, live**: manifest (932 versions) → 1.20.1 metadata → 52 libraries + client jar + asset index, **all SHA-1 verified** (77.3 MB, zero failures) | `aether prepare 1.20.1`; client sha1 0c3ec587af28e5a785c0b4a7b8a30f9a8f78f838 |
| **Real Mojang code executed inside the Rust-hosted in-process JVM** (brigadier from a SHA-1-verified jar) | `AETHER_LIVE=1 cargo test -p jvm-host --test live_mojang_in_jvm` → ok |
| **`net.minecraft.client/main/Main` RESOLVED in the hosted JVM over the real 1.20.1 classpath** (53 entries) | `aether jvm-smoke --version 1.20.1` → JVM-SMOKE: PASS |
| Launcher chain (12 crates incl. jvm-host) cross-checks **TLS-free** for all 4 Android ABIs + aarch64-apple-ios | `cargo check -p … --target <abi>` all PASS (2026-12-14 log) |
| CLI selftest (storage, settings, worlds, profiles, engines, session, input, events, telemetry, backups, doctor) | **19/19 PASS** |
| C ABI exercised from gcc-compiled C code | **29/29 PASS** |
| Cross-target `cargo check` (4 Android ABIs + aarch64-apple-ios) | all Finished, 0 errors |
| JNI adapter cross-check (`android-jni`, aarch64) | Finished, 0 errors |
| Shipped config files parse & validate | tests in aether-settings/-controls |

## Explicitly NOT done — and why, exactly

1. **~~No APK exists.~~ → RESOLVED in session 4.** The universal APK is now
   built, dev-signed and verified (see the session-4 table). It carries the
   Rust core + gl4es + Pojav JRE 17 for all four ABIs — **including both
   32-bit ABIs** (armeabi-v7a ARM and x86 i386), the explicit user
   requirement for 32-bit-OS devices with 64-bit-capable chips. The APK is
   development-signed only; release signing needs the user keystore
   (AETHER_KEYSTORE flow, apps/android/README.md).
2. **No gameplay on any device.** The Horizon engine is integrated at
   the adapter seam only; until milestone M2 device runs (vendoring at the
   pinned commit in an Android-equipped environment), the native engine
   answers `Unavailable` with an exact message, and the session UI
   shows a diagnostic screen. No fake gameplay exists anywhere in this
   codebase.
3. **iOS not built.** No macOS/Xcode/Darwin SDK exists here. Xtool (MIT,
   pinned, `docs/ios/XTOOL_EVALUATION.md`) is the documented path to build
   and sign the Swift app layer from Linux; hands-on evaluation needs an
   Apple developer account + device. The iOS JVM research track is
   unchanged.
4. **No device/emulator testing at all** (no devices, no /dev/kvm in this
   sandbox — an emulator is not possible either). The M2 device acceptance
   script is `docs/android-runbook.md`: JNI_CreateJavaVM inside the app
   process on an Android 10 (API 29) phone, per-ABI `System.loadLibrary`,
   title-screen rendering, player movement, world save, clean shutdown,
   memory/FPS/thermal. **Nothing in this repository claims device
   compatibility until those commands produce their evidence.**
5. **The Java game is now booted through the session system on the host**
   (session 4: Java 17 AND Java 21, both live-verified to the game's own
   GLFW crash report — "Is Modded: Probably not"). What remains for M2 is
   precisely the on-device half: boot the same chain **on an Android
   device** with the bundled mobile OpenJDK + the GL/AL compatibility
   layer (surface, input, audio), per the runbook.
   `classfile-probe` gate tool: implemented and tested.
6. **Accounts/authentication not implemented** — by decision (ADR-007),
   the Microsoft flow lands with the online-services milestone; the
   Accounts screens say so plainly rather than faking a login.
7. **Version downloads not implemented in the app** (model + verification
   + plan are, with an injected transport; the HTTP client belongs to the
   platform layer). On-device M2 PoC uses the documented adb side-load.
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

## Definition of done for the NEXT session (M2 DEVICE criteria — everything in-sandbox is green)

1. ~~Android SDK + NDK r28c environment available.~~ ✔ session 4.
2. ~~`tools/build/build-universal-apk.sh` runs end-to-end.~~ ✔ session 4
   (Gradle BUILD SUCCESSFUL → signed APK → verify-abi-apk.sh PASS 12/12).
3. Horizon vendored at pin; adapter wired (`HorizonUpstream`
   implementation inside the engine tree). — still open (native track).
4. `verify-abi-apk.sh` green on all four ABIs ✔; **install + `System.
   loadLibrary` verified per ABI on device/emulator** — OPEN (needs a
   device: runbook §0).
5. ~~Loopback session replaced by real engine session~~ ✔ host-side
   (ENGINE_JAVA live test, Java 17 & 21); **on a test device** — OPEN
   (runbook §1–§5: title screen, world load, movement, save, thermal).

M2 is NOT complete until the device half of the runbook produces its
evidence. The APK for it ships in the session-4 delivery
(`ProjectAether-universal-0.1.0.apk`), published as the GitHub release
asset: https://github.com/jisjohnsajan/Project-Aether/releases/tag/v0.1.0
(facts and checksums in DELIVERY_REPORT.md).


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
