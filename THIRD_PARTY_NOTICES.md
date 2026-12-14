# Third-party notices

Aether's own code is MIT (see LICENSE). This file lists everything we
reference, adopt or integrate — including everything BUNDLED into the
universal APK (session 4): the Pojav OpenJDK 17 runtimes and gl4es below
are distributed inside `ProjectAether-universal-0.1.0.apk`.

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

## Bundled in the universal APK (session 4)

* **Pojav OpenJDK 17** —
  https://github.com/PojavLauncherTeam/android-openjdk-build-multiarch,
  release `jre17-ec28559`, **GPL-2.0-with-classpath-exception**
  (OpenJDK). Bundled as `assets/jre/<abi>/jre17.tar.xz` for all four
  ABIs; source and build scripts at the upstream repository (identical
  bits, not recompiled by Aether). ELF-audited in
  `runtimes/openjdk-mobile/MANIFEST.md` (ADR-012).
* **gl4es** — https://github.com/ptitSeb/gl4es, commit
  `806c8089e60c2a266588f2580a4a3d90452c7b6d`, **MIT**. Built by us
  from the pinned source via the Android NDK for all four ABIs and
  bundled as `lib/<abi>/libgl4es.so` (ADR-013).
* **Termux OpenJDK 21** — packages.termux.dev `openjdk-21_21.0.13.1`
  aarch64, **GPL-2.0-with-classpath-exception** (OpenJDK). Vendored for
  host-side Java 21 evidence only; NOT bundled in the v0.1.0 APK.
* **xtool** — https://github.com/xtool-org/xtool, **MIT**. iOS app-layer
  build tooling, pinned; not yet consumed (no binary bundled).

## Trademarks and proprietary content

Minecraft is a trademark of Mojang Synergies AB; Minecraft code and
assets belong to Mojang and Microsoft under the Minecraft EULA. Aether
is not an official Minecraft product, is not approved by or associated
with Mojang or Microsoft, ships no game files, and contains no
Minecraft-derived assets. Game files are the user's own, verified
against official checksums (docs/M0/LICENSE_AUDIT.md).
