# M0 — Android 10 (API 29) Compatibility

Date: 2026-12-13 · Decision record for the minimum-supported platform.

## Baseline (build prompt, non-negotiable)

* `minSdk 29` (Android 10), `targetSdk 36`, `compileSdk 36` — written in
  `apps/android/app/build.gradle.kts`.
* One universal APK, no ABI splits (see ABI_COMPATIBILITY.md).
* Graphics: capability check with an OpenGL ES 3 fallback — the app never
  assumes Vulkan.

## Graphics capability strategy

Verified against the audits: the Horizon family renders through wgpu with
Vulkan primary and a GLES 3 fallback on Android. Our app-side check lives
in `apps/android/.../bridge/GraphicsCapability.kt`:

1. `PackageManager.hasSystemFeature(FEATURE_VULKAN_HARDWARE_VERSION)` →
   Vulkan-capable.
2. `ActivityManager.deviceConfigurationInfo.reqGlEsVersion >= 0x30000` →
   GLES 3.0 fallback available.
3. Neither → the app says so at launch and the engine is not started
   (a clear diagnostic, never a black screen).

Android 10 itself requires Vulkan 1.1 only on *new* devices with
sufficient RAM; plenty of API-29 hardware in the wild is GLES-only — hence
the fallback path is mandatory, matching Starling's approach (their
release notes describe Vulkan as the backend with GLES fallback in the
porting thread data).

## Storage and offline behavior (MTS-001 §10)

* Everything the app owns lives under app-managed storage
  (`context.filesDir/aether`) — the Rust core's storage root. No
  `MANAGE_EXTERNAL_STORAGE`, no `requestLegacyExternalStorage`.
* Imported worlds/zip files enter through the system file picker (SAF)
  and are copied in; exported backups go out the same way.
* Offline: settings, worlds, control profiles and previously installed
  game files never touch the network. Only version manifests + game-file
  downloads and account flows do. The Rust core enforces this by design
  (no network client in the core at all).

## Credentials

* Platform-protected storage (Android Keystore) for auth artifacts —
  implemented in the `aether-auth` milestone; the core already refuses
  to log credentials (`aether-logging::Secret`).
* Tokens never appear in diagnostics (tested in aether-logging).

## Process lifecycle

The engine manager's state machine maps 1:1 onto Android lifecycle events:
`onPause` → `aether_session_pause`, `onResume` → `aether_session_resume`,
`onDestroy`/process death → `aether_session_stop` + world metadata already
persisted atomically (atomic writes, checksummed backups — tested in
aether-storage/aether-world-manager).

## Notable API-29 constraints honored

* Dark theme + light theme via Compose Material3 (system follow).
* Touch targets ≥ 48dp (control editor validates ≥ 44pt-equivalent).
* `configChanges` on the session activity to avoid recreating the engine
  surface on rotation (declared in the manifest).
* Predictive back gesture: not opted out; back during a session shows the
  pause sheet first (UX decision documented for M4 polish).

## Verification status

Honest line: no Android SDK exists in this sandbox, so none of the above
was run on an API-29 device or emulator here. The design is written to the
documented API-29 constraints and must be device-verified in M2/M3
(build prompt rule 14: never claim compatibility based only on
compilation).
