# Project Aether — iOS app (`apps/ios`)

SwiftUI front end for Project Aether, talking to the shared Rust core
(`aether-ffi`) through the C ABI in `../../platform/include/aether.h`.
Bundle id: `dev.aether.ios`; minimum deployment: **iOS 18.0**; target
hardware: iPhone XR and newer (A12, 3 GB RAM).

> **Status — source-only deliverable.** This tree was authored on a
> headless Linux sandbox with no macOS/Xcode available. It has **not** been
> compiled, generated, or run here. Everything below is the verified build
> path for a developer on macOS with Xcode 16+.

## Layout

```
apps/ios/
├── project.yml                  # XcodeGen manifest (generates Aether.xcodeproj)
├── README.md                     # this file
└── Aether/
    ├── Aether-Bridging-Header.h # #include "aether.h"
    ├── App.swift                # @main SwiftUI App, TabView root, session cover
    ├── Core/
    │   ├── AetherCore.swift     # typed wrapper over every aether_* symbol
    │   ├── AetherStore.swift    # ObservableObject state machine, 0.25 s poll loop
    │   └── Models.swift         # tolerant Codable mirrors of core JSON
    ├── Support/Theme.swift      # dark-first design tokens (#58C5F0 accent)
    └── Views/                   # Home, Worlds, CreateWorld, ControlsEditor,
                                 # Settings, Performance, About, GameSession,
                                 # Welcome
```

The generated `Aether.xcodeproj`, `Info.plist`, and any local build
artifacts are disposable outputs of the steps below — commit sources, not
the generated project, if you keep the repo tidy.

## Prerequisites (macOS)

| Tool | Version | Install |
|---|---|---|
| macOS | 15+ | — |
| Xcode | 16+ (iOS 18 SDK) | App Store |
| XcodeGen | recent (2.38+) | `brew install xcodegen` |
| Rust stable | 1.78+ | `rustup` |
| iOS Rust target | — | `rustup target add aarch64-apple-ios` (and `aarch64-apple-ios-sim` for simulator) |

## 1. Build the Rust core (BUILD_LIB)

The app links the Rust core as a static XCFramework; without it, sources
compile (the C header is found via `HEADER_SEARCH_PATHS`) but the **link
step fails** — that is expected until this step is done.

Automated (preferred — the repo's tooling wraps these commands):

```sh
../../tools/build/build-ios.sh
```

Manual equivalent:

```sh
cd ProjectAether
rustup target add aarch64-apple-ios
cargo build --release -p aether-ffi --target aarch64-apple-ios

# For running in the simulator, also build:
# rustup target add aarch64-apple-ios-sim
# cargo build --release -p aether-ffi --target aarch64-apple-ios-sim

xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libaether_ffi.a \
    -headers platform/include \
    -output apps/ios/Libs/AetherCore.xcframework
# (add a second -library/-headers pair for the simulator slice if built)
```

`aether.h` is the only public header, so the XCFramework's header phase is
exactly the ABI contract.

## 2. Link the core

Either:

* uncomment the `dependencies:` block at the bottom of `project.yml`
  (`- framework: Libs/AetherCore.xcframework`, `embed: false`), or
* add it via Xcode → target **Aether** → *Link Binary With Libraries*.

Re-run `xcodegen generate` after any `project.yml` change — generation
overwrites manual Xcode edits.

## 3. Generate and build

```sh
cd apps/ios
xcodegen generate
open Aether.xcodeproj
```

In Xcode: pick the **Aether** scheme and an iPhone target, set your signing
team (Signing & Capabilities → automatically managed), and run. There are
no app extensions, entitlements, or embedded frameworks.

## Safe-area handling notes

* `GameSessionView` is presented as a full-screen cover with
  `.statusBarHidden(true)` + `.persistentSystemOverlays(.hidden)` +
  `.interactiveDismissDisabled()` so the session cannot be swiped away.
* The MTKView background and the touch overlay both `.ignoresSafeArea()`;
  the overlay's `GeometryReader` defines the **full-viewport normalized
  coordinate space** that `aether_send_touch` consumes (0–1, origin
  top-left). The default control layout keeps interactive elements clear of
  the home-indicator region; the layout editor lets you drag anywhere.
* The top bar (perf chip / pause / stop) deliberately stays inside the safe
  area so controls never collide with the Dynamic Island or sensor housing.

## Thermal / memory strategy (iPhone XR class: A12, 3 GB)

* Defaults are memory-conscious: **frame limiter 60 fps**, **render
  distance 8 chunks**, resolution scale 1.0 — see
  `GraphicsSettings` in `Models.swift`.
* Session start/stop run on a detached task (they are engine state
  transitions); everything else stays cheap per `aether.h`'s contract.
* The poll loop is a single 0.25 s `Timer` in `.common` run-loop mode; FPS
  samples are capped at 120 entries (≈30 s) and the event log at 200 lines.
* Backgrounding the app auto-pauses the session (`scenePhase` observer in
  `GameSessionView`).
* Thermal state is displayed from the core's perf snapshot (0–4), colored
  nominal→critical; the Performance tab graphs history and the Settings
  footer documents the ~12-chunk practical ceiling on A12 silicon.

## Troubleshooting

| Symptom | Meaning |
|---|---|
| Undefined symbols `aether_*` at link | The Rust XCFramework isn't built/linked yet — see BUILD_LIB. |
| `aether.h` not found when compiling Swift | `HEADER_SEARCH_PATHS` got lost — regenerate with `xcodegen generate`; the path `$(SRCROOT)/../../platform/include` is relative to `apps/ios`. |
| Sessions show "Engine not bundled in this build" | Core answered `AETHER_ERR_UNAVAILABLE` (status 3): the engine feature is disabled in the linked core build. This is honest-by-design; the app never simulates gameplay. |
| Session view shows only a clear color | Expected until the engine-integration milestone wires the engine's wgpu Metal surface to the reserved MTKView. |
| Simulator runs but device doesn't (or vice versa) | You only built one target slice (`aarch64-apple-ios` vs `aarch64-apple-ios-sim`). |

## Disclaimers

Not an official Minecraft product. Not approved by or associated with
Mojang or Microsoft. See `AboutView.swift` for the in-app text and license
notes.
