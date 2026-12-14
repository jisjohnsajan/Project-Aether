# Third-party notices

Aether's own code is MIT (see LICENSE). This file lists everything we
reference, adopt or integrate.

## Direct dependencies (all dual-licensed MIT OR Apache-2.0)

serde, serde_json, toml, thiserror, sha1, sha2, hex, tracing,
tracing-subscriber, jni (used only for the Android adapter feature).
Attribution text for release builds will be generated with
`cargo about`/`cargo deny` inventory at first release (ADR-010).

## Upstream references

* **Horizon** — https://github.com/horizon-rust/horizon, pinned at
  `4613547ee6085cf61a39d75947fa50ab83f7afb5` (2026-12-13).
  LGPL-3.0-or-later for its original work (MIT for code merged before the
  license move). Integrated through `engine-native/horizon-adapter`
  (milestone M2); its wgpu/wgpu-hal, naga, libmimalloc-sys, wasmtime
  and other transitive dependencies carry their own licenses, honored
  at vendoring time.
* **Starling** — https://github.com/starling-client/starling.
  PolyForm Shield 1.0 with Starling Additional Terms. **Reference
  documentation only: no Starling code is contained in this repository**
  (verified: zero files derive from it).
* **Ristretto** — https://github.com/theseus-rs/ristretto, Apache-2.0
  OR MIT. Research candidate; not yet a dependency.

## Trademarks and proprietary content

Minecraft is a trademark of Mojang Synergies AB; Minecraft code and
assets belong to Mojang and Microsoft under the Minecraft EULA. Aether
is not an official Minecraft product, is not approved by or associated
with Mojang or Microsoft, ships no game files, and contains no
Minecraft-derived assets. Game files are the user's own, verified
against official checksums (docs/M0/LICENSE_AUDIT.md).
