# ADR-002: Horizon integration strategy

Date: 2026-12-13 · Status: Accepted

## Context

The native engine is upstream Horizon (LGPL-3.0-or-later, ~80-crate
workspace). We must not fork its game logic, must keep it replaceable,
must keep our application code outside the engine, and must stay license-
compliant (MTS-001 §7.1; LICENSE_AUDIT.md).

## Decision

1. Integrate through `engine-native/horizon-adapter` implementing
   `GameEngine` over a `HorizonUpstream` seam; the seam is the only code
   that will touch vendored engine crates.
2. Vendor upstream at a pinned commit (submodule; `upstream-pin.toml`
   records `4613547e…` today). Never track `main`; bumps are reviewed,
   logged, and re-tested.
3. Until vendoring happens (milestone M2 needs a full Android toolchain),
   the adapter compiles and returns `EngineError::Unavailable` with a
   message naming exactly what is missing. No stub gameplay, ever.
4. License posture: LGPL combined work satisfied by shipping full source
   + build scripts; upstream attribution in THIRD_PARTY_NOTICES.md.
5. Starling is documentation-only (PolyForm Shield; no code copying), and
   we do not reuse its launcher UI — our UI is independently designed
   (P5, mobile-first).

## Consequences

* Upstream API churn lands in one file family (the seam), not across the
  app.
* Our capability card is audited data, not aspiration: render distance
  cap 32-chunk default (1,024 upstream capability), no Java mods,
  offline-mode multiplayer only (as of the pin).
* A future engine swap (or Engine B graduation) is a seam swap.
