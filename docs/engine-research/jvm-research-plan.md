# JVM Research Plan — Engine B (Rust JVM)

Status: research track, runs parallel to the native MVP, never blocks it
(MTS-001 §14). Candidate: Ristretto (theseus-rs/ristretto, Apache-2.0
OR MIT), audited at version 0.18.1 — see SOURCE_AUDIT.md for facts.

## Audited starting point

Ristretto implements class loading, bytecode interpretation, a Cranelift
fast-path JIT, a generational Immix GC (zero stop-the-world), threads,
reflection, full JNI and a complete JDK toolchain, with conformance
suites across Java 8–25 (1,621 tests), on x86_64, aarch64 and riscv64,
plus wasm32-wasip3. Community-measured performance: ~4.84× slower than
OpenJDK C2 geomean; memory footprint higher than some OpenJDK configs.

None of that is a compatibility claim for Minecraft, and MTS-001 §7.2
says the runtime must satisfy the *actual* requirements of the target
release — so the gates below are the research contract.

## Gate 1 — Class-file format (tool shipped)

Minecraft 26.3 is built by a Java 25 JDK (the audited Horizon preparation
requires JDK 25), so its classes are expected to be format 69 (Java 25).
`engine-java/classfile-probe` reads any `.class` header and reports the
format version and the Java version it requires, flagging whether it is
inside Ristretto's audited range (52–69). This gate is **implemented and
tested**; run it against the actual client jar's classes at M6 start.

## Gate 2 — Runtime coverage on real workloads

1. Launch Ristretto's own `ristretto_cli java` against a small set of
   *user-supplied* game-adjacent classes (no proprietary code committed;
   runs happen on the researcher's machine with their own copy).
2. Measure: startup time, peak RSS, steady-state FPS if any rendering
   happens at all (expect: none — LWJGL/GL bindings are the hard part).
3. Exit criteria: basic programs run, threading and reflection work,
   memory inside a 1.5–2 GB envelope on an ARM64 dev board.

## Gate 3 — Native/library boundary

LWJGL (OpenGL/GLFW via JNI) is how Java Minecraft renders. The gate:
demonstrate a JNI-bound native graphics call path on ARM64 (headless EGL
or a framebuffer demo) inside Ristretto, or document that the engine must
replace the rendering path (which effectively means reusing the native
engine's renderer — then evaluate whether Engine B is worth its weight).

## Gate 4 — Mod-loader reality check (the hard one)

A working JVM alone does NOT give Fabric/Forge/NeoForge compatibility
(build prompt §7.3): those require dynamic class loading, bytecode
transformation, `java.lang.instrument`, mixins, reflection at scale,
native library loading, and version-specific runtime deps. Concrete
follow-ups: run a tiny mixin-processed class under Ristretto; verify
instrumentation API surface; only then does a Fabric investigation even
begin. Everything is documented as separate projects with their own
gates, never promised.

## Deliverables for the research track (M6)

* ARM64 Ristretto test-build report (Gate 2 numbers).
* Class-file probe results for the target release (Gate 1 output).
* Standard-library coverage notes from Ristretto's conformance suite.
* JIT feasibility note (Cranelift codegen on aarch64).
* JNI prototype result (Gate 3).
* Minecraft launch feasibility assessment (go/no-go to Phase 5).

## Hard isolation rule

Nothing from `engine-java/` may appear in the Android/iOS release builds:
`aether-ffi` gates the test harness behind the `test-engine` feature and
`EngineId::Java` is only a reserved wire discriminant until gates pass.
The build prompt's rule — "this work must not block the native Android
MVP" — is enforced by the build system, not by intentions.
