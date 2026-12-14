# ADR-007: Game-file management & offline behavior

Date: 2026-12-13 · Status: Accepted

## Context

MTS-001 §10: legitimate files only, no piracy, no bypasses, sane
offline behavior.

## Decision

1. Never bundle, generate or redistribute Minecraft assets; the repo's
   ignore rules + review block them mechanically.
2. Installation model (native engine): user's own copy — either the
   in-app authorized download path (manifest → client jar → SHA-1
   verify → prepare; modeled as an explicit `InstallStep` plan in
   `aether-version-manager`, tested) or import of a PC-prepared pack
   (the audited `horizon-prepare` flow). No third-party mirrors, no
   bundled caches.
3. Account integration (Milestone online-services) will use the
   approved Microsoft device/auth flow with credentials in platform
   keystores; today the Accounts screens state honestly that the flow
   lands later — nothing fakes a login.
4. Offline: settings, worlds, profiles, and already-installed files work
   with no network; the core contains zero network clients by design;
   features needing online say so in the UI.
5. No offline-mode authentication bypass: engine sessions carry optional
   account data; server-side policy decides, we never spoof it.

## Consequences

* The Install UI renders true steps and true failures (no fake
  progress bars).
* The version manager is pure logic + injected transport (testable);
  HTTP lands with the platform network layer.
