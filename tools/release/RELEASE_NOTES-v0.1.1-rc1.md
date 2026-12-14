# Project Aether — v0.1.1-rc1 (corrected release candidate)

Fix candidate for the v0.1.0 issue: the app installed from the v0.1.0
release showed **"Engine not bundled in this build. This APK does not
include libaether_ffi.so or its engine."** when pressing Play.

## Root cause (investigated on the exact published bits)

The v0.1.0 APK was NOT missing anything: the downloaded release asset
hashes to the published SHA-256, all four ABIs carry the Rust core,
gl4es and the JRE 17 assets, every `.so` is uncompressed and 16 KiB
page-aligned with the correct ELF machines — `System.loadLibrary` had no
packaging-level reason to fail.

The screen was a **UI misdiagnosis**: the Play button selected the FIRST
registered engine — the native Horizon engine (id 0) — which honestly
answers `Unavailable` (its upstream is not vendored, by design), and the
session screen rendered ANY "unavailable" status as the false
"APK does not include libaether_ffi.so" message. Full investigation with
per-link evidence: `docs/build-logs/2026-12-14-session5-v0.1.0-investigation.md`
in the repository.

## What v0.1.1-rc1 changes (app-side only; native libs bit-identical)

* **Play now selects the Java engine (id 1)** — the engine this build can
  actually run — instead of the honestly-unavailable native engine.
* **Three distinct honest diagnostics** replace the single false screen:
  a genuine native-load failure now shows the REAL exception (logged with
  its stack trace at startup, never swallowed); an engine "unavailable"
  answer shows the engine's own reason (e.g. "Horizon upstream not
  vendored…", carried up from the core's `aether_last_error`); other
  failures show status + reason.
* The still-initializing case (first-run JRE extraction) says so instead
  of claiming the core is missing.
* Hardened verification gate: `tools/validation/verify-abi-apk.sh` now
  also fails on compressed/misaligned/wrong-machine native entries and
  on failing signatures.

## Artifact

| Field | Value |
| --- | --- |
| File | `ProjectAether-universal-0.1.1-rc1.apk` |
| Size | 209 102 822 bytes |
| SHA-256 | `5cdbcc43f8be3f3f3ba35bb97a07cec31c822cb3dc7de5952ea3ed613ea9dd98` |
| Signing | development-signed (APK Signature Scheme v3), NEW dev cert SHA-256 `7a2326443e747b5bd349fdf4ac3146c21830abaa43e446951c57b76e49b27029` — **different from v0.1.0: uninstall v0.1.0 first** (`adb uninstall dev.aether.android`) |
| minSdk / targetSdk | 29 (Android 10) / 36 |

## Verified vs NOT verified (read before testing)

**Verified on the build host**: the APK rebuilds (`gradlew
assembleRelease` → BUILD SUCCESSFUL); the fix is present in the built
artifact (new strings in resources/DEX); all 8 native libraries are
byte-identical to v0.1.0 (no native-side change); the hardened gate
passes (presence + uncompressed + 16 KiB alignment + ELF machines +
signature). The root-cause chain itself was verified by code trace and
artifact audit — deterministic logic, no device required to explain it.

**NOT verified: on-device behavior.** This is a release CANDIDATE:
Play → Java-engine session start → JRE extraction →
`JNI_CreateJavaVM` in-process still needs device acceptance per
`docs/android-runbook.md` (§0 install/startup markers, §1 in-process JVM
markers, then the §5 list). No device, no gameplay, no rendering is
claimed. If it passes on your device, report the logcat evidence and it
becomes v0.1.1.

> Not an official Minecraft product. Not approved by or associated with
> Mojang or Microsoft. The APK ships no Minecraft files.
