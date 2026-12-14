# Xtool evaluation — building Aether's iOS app layer without macOS

Date: 2026-12-14 (session 4). Requested by the user ("Xtool is a repo for
ios app dev, check that"). This is a **paper evaluation from direct
inspection** of the upstream project (README, repo metadata, docs); no iOS
build was performed or is claimed — this sandbox has no Darwin toolchain,
no Apple developer account, and no iOS device.

## 1. What Xtool is (facts from upstream)

* Repo: `xtool-org/xtool` — "Cross-platform Xcode replacement. Build and
  deploy iOS apps with SwiftPM on Linux, Windows, and macOS."
* License **MIT**; ~18 k stars; actively maintained (pushed within days of
  this evaluation); Swift. xtool 2.0 in beta (hot reloading, Xcode-project
  building, macOS app targets).
* Capabilities: `new`/`dev` (build a SwiftPM package into an iOS app),
  `setup`/`sdk` (installs a Darwin Swift SDK on Linux), `auth` + `ds`
  (Apple Developer Services API — certificates, profiles), `devices`,
  `install`/`launch`/`uninstall` on real devices; library surface via
  XKit / XToolSupport SwiftPM products.

## 2. Fit for Project Aether's iOS track (ADR-004 alignment)

ADR-004 made "macOS + Xcode 16" a hard requirement of the iOS *app layer*
(this sandbox documented `apps/ios` as a source-only deliverable for that
reason). Xtool changes that constraint:

| Aether iOS need | Xtool answer | Verdict |
| --- | --- | --- |
| Compile the SwiftUI app (`apps/ios`, SwiftPM-able) | SwiftPM package → iOS app on Linux | ✔ removes the macOS requirement for the app layer |
| Sign + provision a dev build | `auth`/`ds` + sign via Apple Developer Services | ✔ for development installs (needs an Apple developer account — user-side) |
| Install/launch on a physical iPhone | `xtool devices` + `install`/`launch` | ✔ matches our device-first honesty model |
| **Host the JVM** (Aether's real problem) | *not addressed by Xtool at all* | ✖ unchanged: iOS JIT ban, interpreter/AOT JVM research, Metal bridge stay the milestone-M6+ research track |
| iOS simulator | none on Linux (and none here anyway — no KVM) | ✖ device-only testing, same as Android |

**Consequence**: Xtool is adopted as *tooling* for the iOS app layer. It
does **not** alter Aether's iOS JVM strategy one inch — the hard part of
iOS remains the JVM, and that stays in `docs/engine-research` and ADR-006.

## 3. Honest limitations (why this is not yet "done")

1. Not evaluated hands-on (no Darwin SDK install here; disk ~3 GB free and
   the SDK is multi-GB, plus no Apple account/device for `auth`/`install`).
2. Aether's `apps/ios` currently ships XcodeGen `project.yml` (an Xcode
   project generator); building via Xtool wants a SwiftPM-first layout —
   a `Package.swift` with app targets. That migration is mechanical but
   not authored here, and will be done when an equipped environment exists
   (same policy as the Android M2 entry criteria).
3. The C ABI bridge (`aether.h` + Xcode bridging header) becomes a SwiftPM
   C-target include — straightforward, but unverified until first build.
4. Swift interface of Xkit/XToolSupport is not semver-stable upstream;
   pin a version when adopted.

## 4. Pin

Recorded in `upstream-pin.toml` (tooling upstream, role: iOS app-layer
build path without macOS). First hands-on evaluation lands in the iOS
milestone with an Apple developer account + device; the acceptance evidence
will be: `xtool dev` producing an installable Aether .ipa signed with the
user's certificate, installed and launched on a real iPhone.

## 5. What does NOT change

* iOS JVM feasibility (ADR-006 research track) — untouched.
* iOS 18+/iPhone XR+ floor, Metal bridge questions — untouched.
* "No device, no claim" rule — the same as Android M2: Xtool is
  infrastructure, not evidence.
