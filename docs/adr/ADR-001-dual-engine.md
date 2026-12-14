# ADR-001: Dual-engine architecture

Date: 2026-12-13 · Status: Accepted

## Context

MTS-001 mandates two independent execution engines: a native Rust engine
(Horizon) and a Java execution path (Rust JVM research). The app must not
depend on either one directly (P1).

## Decision

1. One application-facing contract, `aether_api::GameEngine`, implemented
   by adapters per engine. The manager owns all `Box<dyn GameEngine>`.
2. Engines register at startup; selection is explicit per profile;
   incompatible selection is an error — never a silent switch to the
   other engine (enforced in `aether-engine-manager::select`, tested).
3. The Java engine has no implementation today: `EngineId::Java` is a
   reserved wire discriminant gated behind the JVM research plan's
   criteria (docs/engine-research/jvm-research-plan.md).

## Consequences

* The UI cannot tell a "real" engine from a diagnostic one beyond its
  capability card; the loopback harness uses the same contract.
* Adding an engine never touches UI code — Phase 5's Java work lands as
  one more adapter.
* The explicit-no-fallback rule can frustrate users; it is surfaced as a
  clear error instead of a mystery downgrade (product decision recorded
  in the UX docs).
