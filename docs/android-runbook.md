# Android on-device verification runbook (M2)

Every "device-blocked" item in STATUS.md becomes a shell command here. This
runbook is the acceptance script for the M2 milestone on a real Android 10
(API 29) device. **No item may be marked done until its command here has
produced the expected evidence on-device.**

Prerequisites: the signed universal APK
(`ProjectAether-universal-0.1.0.apk`), `adb` (platform-tools), a device
running Android 10+ with USB debugging, and a host with
`cargo`/`aether-cli` prepared files (or the side-load below).

## 0. Install and basic startup

```bash
adb install -r ProjectAether-universal-0.1.1-rc1.apk
adb logcat -c
adb shell am start -n dev.aether.android.debug/dev.aether.android.MainActivity   # debug suffix build
# (release: adb shell monkey -p dev.aether.android 1)
adb logcat -d | grep -iE "aether|JreInstaller|aether_ffi"
```

Expected (v0.1.1-rc1+): `AetherBridge: System.loadLibrary("aether_ffi") OK —
native core bundled`, `JreInstaller: JRE extracted for <abi> (crc32=…)`,
`aether core ready: aether-core …`, engines listed incl. engine id 1
("Java Edition (in-process JVM)").

On a build WITHOUT the native core the same logcat shows
`AetherBridge: System.loadLibrary("aether_ffi") failed` with the full
stack trace of the original exception — since v0.1.1 load failures are
logged, never swallowed (the v0.1.0 "not bundled" screen hid them).

Note (v0.1.1-rc1): it is signed with a NEW development keystore —
uninstall v0.1.0 before installing (`adb uninstall dev.aether.android`).

## 1. JNI_CreateJavaVM inside the app process (the M2 headline)

Via the app UI: Home → Play (since v0.1.1 the Play button selects the Java
engine, id 1, when registered — v0.1.0 routed Play to the native engine,
which honestly answers Unavailable; that misrouting is why v0.1.0 showed
the false "engine not bundled" screen; see
docs/build-logs/2026-12-14-session5-v0.1.0-investigation.md). In logcat
expect the engine's own markers:

```
java-engine: hosting 1.20.1 (<filesDir>/aether/runtimes/<abi>/lib/server/libjvm.so), main net.minecraft.client.main.Main
java-engine: JVM hosted in-process (java.version=17 …); invoking net.minecraft.client.main.Main
```

Stop the session; confirm the app process exits cleanly (the game's
System.exit terminates the app process — the Pojav model, see ADR-012):

```bash
adb shell ps -A | grep aether        # while running
adb logcat -d | grep "AETHER|java-engine"
```

If the engine answers Unavailable, the session screen shows
"Engine unavailable" + the engine's own reason (also logged as
`AetherRepository: sessionStart(engine=…) failed 3: <reason>`) — since
v0.1.1 diagnostics never misreport an engine failure as a missing
library.

## 2. Android 10 (API 29) compatibility

The APK's minSdk is 29. Run the same flow on an Android 10 device; expect
identical markers. Report the exact device model + build fingerprint in the
session log. (No emulator exists in this sandbox — no /dev/kvm — so
"Android 10" means a physical Android 10 device.)

## 3. 32-bit on a 64-bit-capable chip

If the device is arm64 with a 32-bit ABI installed (or a genuinely 32-bit
device): the universal APK contains armeabi-v7a + x86 Rust core, gl4es and
JRE17 for exactly this case; the app extracts the runtime for its primary
ABI. Evidence: `JreInstaller: JRE extracted for armeabi-v7a …` and the
engine markers above on such a device.

## 4. Side-loading verified game files (M2 PoC transport)

The app's HTTP transport is not implemented (honest gap in REPOSITORY_AUDIT);
M2 PoC uses adb side-load of the same SHA-1-verified tree the CLI produces:

```bash
adb shell am force-stop dev.aether.android
# aether prepare 1.20.1 on host produced aether-data/{versions,libraries,assets}
adb push aether-data/versions/1.20.1  /sdcard/Android/data/dev.aether.android/files/aether/versions/
adb push aether-data/libraries         /sdcard/Android/data/dev.aether.android/files/aether/
adb push aether-data/assets            /sdcard/Android/data/dev.aether.android/files/aether/
adb shell am start … && adb logcat | grep "java-engine|Main"
```

## 5. Rendering, movement, memory/FPS/thermal (the 9-point acceptance list)

1. App starts — §0.
2. Rust initializes the JVM — §1 markers.
3. Original Minecraft classes load — §1 `Main` invocation + the game's own
   log lines (`Setting user`, `Backend library: LWJGL 3.3.1`).
4. Graphics initialize — **open**: requires the surface/GLFW bridge (ADR-013
   open work). When it lands, expect `Render thread/INFO` lines and a
   visible title screen.
5. Title screen appears — §4.
6. A world loads — create world via UI (world manager) then session start.
7. Player movement — touch controls (joystick/look) drive the engine; the
   semantic events currently queue until the GLFW callback bridge lands.
8. World saving — the game's own autosave writes under the instance dir;
   verify `adb shell ls …/aether/instances/1.20.1/saves`.
9. Clean shutdown — app kill (System.exit path) without ANR or tombstone.

Performance telemetry: the app's Performance screen reads
`aether_perf_snapshot_json` (fps, frame-time avg/1% low, RSS, thermal).
Collect on device for the tier table (3 GB/4 GB/6 GB+) with 20–30 min
sustained runs per the low-end spec; record numbers in the session log.

## Evidence policy

Every run: `adb logcat -d > m2-device-<date>.log`, attach to
`docs/build-logs/`. Anything that fails records its exact failure (stack
trace, logcat) — the runbook exists so failures are precise, not hidden.
