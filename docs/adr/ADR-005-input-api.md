# ADR-005: Shared input API

Date: 2026-12-13 · Status: Accepted

## Context

One control system must serve touch, gamepad and keyboard, on two
platforms, plus future mod-exposed actions (MTS-001 §8.3).

## Decision

1. All coordinates are **normalized (0.0–1.0, origin top-left)** in the
   logical viewport; layouts are resolution/orientation-independent.
2. The wire vocabulary (`aether_api::input`): `Touch{phase,x,y,pointer}`,
   `Key{keycode,pressed}`, `Look{dx,dy}`, `Move{x,y}`, `Text`.
3. `PlayerAction` covers the spec's action set plus `Custom(u32)` for
   mod-registered action descriptors; the control layer creates buttons
   for them when an engine/mod registers one (design present, engine
   wiring lands with mod support).
4. Input math (dead zone, clamping, ramp — `aether-input::VirtualJoystick`,
   `LookFilter` sensitivity/invert) is pure and unit-tested; frontends
   only supply raw coordinates.
5. Profiles are portable TOML/JSON (snake_case keys; enums as documented
   case per type), validated before save (bounds + overlap + required
   actions) so a broken layout cannot reach a session.
6. Unknown fields in incoming profile JSON are ignored (forward
   compatible; extra UI-side metadata like client-generated ids ride
   along harmlessly).

## Consequences

* Left-handed mode is a mirror transform (x → 1−x), tested as the exact
  inverse of the right-handed default.
* The engine-agnostic pipeline means switching engines never changes
  controls UX.
