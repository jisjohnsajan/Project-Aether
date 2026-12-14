# ADR-009: Engine compatibility contract

Date: 2026-12-13 · Status: Accepted

## Context

The spec requires explicit engine selection, capability honesty, and no
silent degradation (MTS-001 §3, §5.1).

## Decision

1. `aether_api::GameEngine` is the contract: the spec's §5.1 interface
   plus `status()` and an event handler (the spec's own note that the
   real implementation must handle async execution).
2. Capability cards are audited facts, never wishes (Horizon: Vulkan/
   GLES3/Metal backends, native-Wasm mods, no Java mods, offline-mode
   multiplayer, ~2.2 GB practical memory floor, 1024-chunk terrain
   capability recorded as a 32-chunk default cap).
3. `aether_engine_manager::select` enforces: config validation →
   capability check (`compatible()`), both as hard errors; mid-session
   engine switching refused; inputs only valid in Running/Paused; every
   violation is a typed `EngineError` (mapped to C ABI codes).
4. Events: `EngineEvent` → queue (poll channel, bounded 4096) +
   forwarder (typed callback; FFI serializes to JSON envelope
   `{"kind":..,"kind_code":..,"payload":..}`).
5. Unavailable engines report exactly what's missing
   (`Unavailable("Horizon upstream not vendored…")`) — surfaced to the
   UI as a diagnostic screen, never as fake gameplay.

## Consequences

* The diagnostic loopback engine exercises the identical contract, so
  tests cover the real path mobile frontends take.
* Capability data changes only with an audit citation.
