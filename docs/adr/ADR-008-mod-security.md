# ADR-008: Mod security model

Date: 2026-12-13 · Status: Accepted (policy now; enforcement with mods)

## Context

MTS-001 §12: "Native Rust mods must be treated as potentially untrusted
native code. A permission screen alone is not a sandbox."

## Decision

1. Native `.hmod` mods (Rust→Wasm per the audited upstream) are the only
   mod kind with a *credible* path into Aether, because the runtime is
   sandboxed at the language boundary (no arbitrary native code
   execution by default). That is a property of the upstream mod
   system, not of our review process.
2. Truly native (non-Wasm) mods are treated as untrusted executables:
   install requires explicit consent, a manifest, and integrity
   checksums; a permission screen alone is documented as *not* a
   sandbox — we do not pretend otherwise in UI copy.
3. Mod filesystem access is restricted to mod-scoped directories under
   the storage root (path validation already enforced by
   `aether_storage::validate_name` for every managed path component).
4. Imported archives are validated before extraction (size limits,
   path-traversal rejection); malformed configs can never crash the app
   (settings/profile loaders return typed errors — tested).
5. The mod manager milestone ships with a compatibility/permission
   report per mod (metadata, dependency and capability surface) —
   reflecting the audited reality that Horizon's mod API is its own
   ecosystem, not Java mod compatibility.

## Consequences

* We adopt upstream's sandboxed mod runtime rather than inventing a
  weaker one.
* Claims discipline: no "mods are safe" marketing line; the UI states
  what sandbox actually exists.
