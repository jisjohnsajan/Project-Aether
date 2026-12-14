# ADR-006: JVM research strategy

Date: 2026-12-13 · Status: Accepted

## Context

MTS-001 §7.2 and build prompt §3: the Rust JVM (Engine B) is a parallel
research objective that must never block the native MVP, and no Java
compatibility may be claimed without evidence.

## Decision

1. Candidate: Ristretto (audited facts in SOURCE_AUDIT.md). We do not
   write our own JVM unless candidates fail documented gates.
2. Gates (docs/engine-research/jvm-research-plan.md): class-file format
   probe (implemented: `engine-java/classfile-probe`, tested), runtime
   coverage on ARM64, JNI/native-library boundary (LWJGL is the real
   wall), then the Fabric/Forge reality check (instrumentation, mixins,
   bytecode transformation — explicitly separate projects).
3. Isolation is enforced by the build system: `EngineId::Java` is a
   reserved wire id; no Java engine registers in app builds; research
   artifacts stay out of release .so files.

## Consequences

* Phase 5 starts only on gate evidence — the roadmap's honest scoreboard
  carries the "Java engine: not implemented" line until then.
* No mod-compatibility claims ride along with "a JVM exists" (the
  build prompt's warning is treated as the rule).
