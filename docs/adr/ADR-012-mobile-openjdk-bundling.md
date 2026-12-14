# ADR-012 — Mobile OpenJDK bundling, discovery, and the TLS-free engine boundary

**Status:** Accepted & implemented (2026-12-14, session 4). Evidence:
`docs/build-logs/2026-12-14-session4.md`, `runtimes/openjdk-mobile/MANIFEST.md`.

## Context

M2 requires a genuine Android-compatible OpenJDK for the in-process JVM host
(`jvm-host`, ADR-011). Upstream facts established by direct inspection:

* **PojavLauncherTeam/android-openjdk-build-multiarch** release `jre17-ec28559`
  ships JRE 17 for **all four ABIs** — including BOTH 32-bit ABIs
  (armeabi-v7a ARM, x86 i386) — with a **bionic-only** libjvm.so dependency
  closure (libm/libdl/libc) and `JNI_CreateJavaVM` exported. Java 17 is
  exactly what MC 1.20.1's metadata requires (java-runtime-gamma).
* The project's own maven (`maven.pojavlauncherd.net`) hosts the newer JRE 21
  builds but is **unreachable from this sandbox**; termux's main apt repo
  ships a genuine `openjdk-21` 21.0.13.1 **aarch64** build with two extra
  Termux shim deps (`libandroid-shmem.so`, `libandroid-spawn.so`).
* No 32-bit Android Java 21 build exists upstream at the reachable sources.

## Decision

1. **Primary runtime**: Pojav JRE 17, all four ABIs, bundled in the
   universal APK as compressed assets (`assets/jre/<abi>/jre17.tar.xz`),
   extracted on device at first run by `JreInstaller` (Kotlin) into
   `<filesDir>/aether/runtimes/<abi>/`. Tarballs stay out of git;
   `runtimes/openjdk-mobile/fetch-openjdk.sh` + `SHA256SUMS` make vendoring
   reproducible; every artifact was ELF-audited (machine class, DT_NEEDED
   closure, `JNI_CreateJavaVM` export).
2. **Java 21 (aarch64)**: Termux deb is vendored as the secondary runtime
   with its shim-library closure documented; NOT bundled in the session-4
   PoC APK. 32-bit Java 21 is documented as upstream-unavailable — 32-bit
   devices run 1.20.1 on Java 17, which is Mojang's own requirement.
3. **Engine-side runtime discovery** (`engines/java`): resolution order is
   `AETHER_LIBJVM` env → `<data-root>/runtimes/*/lib/server/libjvm.so`
   (version-major preference from the version's `javaVersion` requirement)
   → host discovery. Rationale: **Kotlin cannot set process env vars** for
   a Rust engine that reads `std::env::var`; the on-device runtime
   therefore lives under the app data root, where the engine finds it.
4. **TLS-free boundary preserved**: `aether-java-engine` depends on
   `metadata`/`download-manager` **without** their `http` features, and
   deliberately NOT on `version-manager` (whose manifest-level
   `features=["http"]` would drag ureq into every Android build). The
   engine is offline-first: side-loaded version metadata (per
   docs/android-runbook.md) is the mobile norm; the `http` feature of the
   engine crate is host-side convenience only. Verified: the four-ABI
   `libaether_ffi.so` DT_NEEDED is exactly libdl/libc (bionic) — no TLS.
5. **One JVM per process** (JNI rule) is enforced by a typed
   `AlreadyRunning` error; `System.exit` inside the game terminates the
   whole app process (the PojavLauncher model on Android) — documented in
   the engine and exercised by the child-process live test.

## Consequences

* The universal APK is ~209 MB (4×JRE17 assets + 4-ABI Rust core + gl4es).
* Runtime selection stays version-specific (per MC metadata requirement),
  satisfying "keep runtime selection version-specific".
* On-device JNI_CreateJavaVM is the remaining unverified link: the APK is
  built and its runtimes audited, but the sandbox has no device/KVM and no
  bionic linker artifact for qemu-user emulation — recorded as open, not
  claimed (see docs/android-runbook.md for the adb verification runbook).
