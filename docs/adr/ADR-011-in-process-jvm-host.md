# ADR-011 — The in-process JNI JVM host (the Android mechanism, implemented once, tested everywhere)

**Status:** Accepted & implemented (2026-12-14) · Supersedes the "planned in M6"
note in the `jvm-host` crate docs. Evidence: `docs/build-logs/2026-12-14.md`.

## Context

Project Aether's core promise: run the **original, unmodified** Minecraft Java
Edition on mobile through a **real JVM**, orchestrated by a Rust backend. Two
hosting models exist:

1. **Out-of-process** (`java` child process) — impossible on Android (no
   `bin/java` executable model, no fork/exec of a JVM), fine for dev/CI.
2. **In-process JNI embedding** — `dlopen` the JVM shared library of a mobile
   OpenJDK build, call `JNI_CreateJavaVM` inside the app process, drive the
   game's `main(String[])` over the JNI interface. This is the mechanism
   PojavLauncher and Amethyst use on Android.

## Decision

Implement the in-process host **now, in the portable backend** — not as an
Android-only platform detail:

* `jvm-host::inproc::InProcessJvm` — dlopen libjvm.so, resolve
  `JNI_CreateJavaVM` as a raw symbol, create the VM with launcher-generated
  options (classpath, natives path, heap, metadata JVM flags), then:
  `class_exists`, static calls with string args, and
  `run_main(class, args)` — the exact entry point
  `net.minecraft.client.main.Main` exposes.
* One JVM per process (JNI spec); creation and destruction serialized behind a
  process-global lock; `DestroyJavaVM` from the creating thread.
* The module is **verified on desktop JREs** (Linux, OpenJDK 21): boot →
  `java.version` → class lookup (positive + clean negative) → destroy; plus a
  live test that downloads a real Mojang library with SHA-1 verification and
  executes real Mojang code inside the hosted JVM, and a CLI-level check that
  `net/minecraft/client/main/Main` resolves over the full real 1.20.1
  classpath (`aether jvm-smoke --version 1.20.1`).
* On Android the **only** change is the libjvm source: a bundled multi-arch
  mobile OpenJDK build (`android-openjdk-build-multiarch`) inside the APK,
  selected per ABI, plus the JVM-facing surface/input bridges.

## Why this shape

* It keeps the "genuine JVM" contract honest: the same code path that is
  tested here is the one that will run the game on a phone; there is no
  Android-specific reimplementation of the invocation logic to get wrong.
* It isolates the unsafe surface: raw FFI is confined to `jni_sys.rs` +
  `LibJvm::load` + `InProcessJvm::create/destroy`; everything after creation
  goes through the `jni` crate's checked wrappers.
* It is testable without Android hardware — a hard requirement in this
  environment (no devices; STATUS.md forbids fake device claims).

## Consequences / discovered facts

1. **JDK 17+ exports only `JNI_CreateJavaVM` from libjvm.so**;
   `DestroyJavaVM` must go through the JavaVM invoke table
   (`jni::JavaVM::destroy`). Older builds (Java 8 mobile runtimes) may export
   more symbols — re-verify on device; the table route works for all.
2. `JNI_VERSION_1_8` (0x00010008) is the minimum accepted by JDK 19+ and is
   accepted by Java 8 → use it everywhere.
3. To keep this chain compilable for mobile targets, HTTP/TLS (ureq/ring) had
   to move behind **opt-in features** (`metadata/http`, `download-manager/http`,
   `runtime-manager/http`); the launcher chain now cross-checks clean for all
   four Android ABIs and aarch64-apple-ios.
4. Desktop `DestroyJavaVM` from a non-main (test-runner) thread works when the
   creating thread is the only attached thread — matched the PojavLauncher
   practice of running the VM on a dedicated thread.

## Follow-ups (next sessions)

* Re-run the same smoke suite on-device against the bundled mobile OpenJDK
  build (M2 entry criteria, see STATUS.md).
* Wire `run_main` into the Android session lifecycle (surface + input
  bridges) and capture stdout/crash logs through `game-lifecycle`'s log dir
  conventions.
* Keep the JVM-facing input bridge (ADR-005 semantics) posting GLFW-style
  events exactly as the desktop path does — no fork in input semantics.
