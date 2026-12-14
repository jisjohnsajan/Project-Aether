# ADR-010: Dependency & licensing policy

Date: 2026-12-13 · Status: Accepted

## Context

MTS-001 §7 (Category A/B/C) + the license audit.

## Decision

1. **Category A (adopt, permissive only)**: serde/serde_json/toml/
    thiserror/sha1/sha2/hex/tracing stack/jni crate — all MIT OR
    Apache-2.0. No copyleft, no nonstandard terms in the app core.
2. **Category B (integrate through adapters)**: Horizon (LGPL via the
   adapter seam + source shipping), any future JVM (Apache/MIT).
   Starling is explicitly NOT Category B — reference only.
3. **Category C (ours)**: UI, navigation, input abstraction, control
   editor, engine manager, world UX, profile system, perf dashboard,
   settings — all MIT, in this repo.
4. Heavy async/game-loop dependencies are refused in the application
   core today (Tokio deliberately absent: no `async` in the core at all;
   engine threads are plain OS threads, matching the spec's note that
   game-loop workloads don't belong in a general executor).
5. New direct dependencies require: dual-permissive license, no C build
   requirement on mobile targets unless wrapped, and a THIRD_PARTY
   notice line. `cargo deny`/`cargo about` inventory at first release.

## Consequences

* Small, fast, auditable builds (the whole core builds on 2 cores in
  seconds); the complexity budget is reserved for the engine milestone.
* LGPL exposure is confined to the adapter boundary and satisfied by our
  open build system.
