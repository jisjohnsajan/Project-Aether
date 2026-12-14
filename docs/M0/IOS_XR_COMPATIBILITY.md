# M0 — iOS / iPhone XR Compatibility

Date: 2026-12-13 · Subject: iOS 18 floor, iPhone XR and newer.

## The hard blocker, stated exactly

This build environment is **Linux without macOS or Xcode**. iOS
applications cannot be compiled, signed, or device-tested here. What is
delivered instead is the complete, review-ready iOS application source
plus the exact build recipe for a macOS environment:

* SwiftUI app: `apps/ios/Aether/` (17 files: App, views for Home/Worlds/
  Controls/Settings/Performance/About/Welcome, session view with MTKView
  region, C-ABI core wrapper with event trampoline).
* `apps/ios/project.yml` — XcodeGen manifest (target "Aether", iOS 18.0,
  bridging header to `platform/include/aether.h`).
* `tools/build/build-ios.sh` — cargo release build of `aether-ffi` for
  `aarch64-apple-ios` + xcframework packaging + `xcodegen generate` +
  `xcodebuild` invocation, for someone with Xcode 16+.

What IS verified here: `cargo check --workspace --target
aarch64-apple-ios` completes with zero errors (the whole Rust core
cross-compiles to the iOS target). That is compilation, not device
compatibility — build prompt rule 14 applies explicitly.

## iPhone XR / A12 / 3 GB RAM envelope

* **Memory**: 3 GB total device RAM; the audited Horizon engine uses
  ~2.2 GB on an S25-class SoC. On A12 the practical ceiling forces
  conservative defaults: render distance 8, resolution scale 0.85,
  fps limit 60 (Settings defaults + the `balanced` performance profile).
  `min_memory_mb: 2300` in the native engine's capability card means the
  engine manager will refuse to start on devices that cannot host it —
  an explicit error, never a watchdog-loop.
* **Thermal**: sustained gaming on A12 throttles. The performance
  overlay's `thermal_state` field is wired to the platform thermal
  source (iOS exposes thermal conditions to apps); the engine manager's
  frame limiter is the primary mitigation, plus a "reduce to
  power-saver" suggestion in the UX when thermal hits `serious`.
* **Metal, not Vulkan**: the audited upstream renders via wgpu whose
  Metal backend is the iOS path (the vendored wgpu-hal patch set even
  fixes Metal HDR colorspace lookups). Nothing Android-Vulkan is reused
  on iOS; the app's graphics summary states Metal-by-engine.
* **iOS 18 minimum, no iOS 26+ APIs**: the SwiftUI code targets the 18.0
  deployment baseline and uses no APIs gated above it (reviewed file by
  file; the subagent build pass checked availability gates).

## iPhone-dimension specifics

* Safe areas: every screen uses SwiftUI safe-area insets; the control
  editor canvas insets for the notch/Dynamic Island and home indicator
  so normalized layout coordinates can't sit under system UI.
* Touch targets ≥ 44 pt (enforced in the controls editor).
* Session view: full-screen cover with `prefersStatusBarHidden`-style
  minimal chrome via SwiftUI; the MTKView region is reserved for the
  engine's own Metal surface during M2 wiring (the code comments say
  exactly this — it renders a clear color + live stats, never fake 3D).

## App Store considerations (recorded now, decided later)

* No JIT required (native Rust engine; the JVM research track would add
  one and is out of scope for shipping iOS).
* Game files: user-owned, downloaded/verified from authorized endpoints
  or sideloaded from the user's desktop copy — the same legitimacy
  stance as Android, per MTS-001 §10.
* Trademark: app name "Aether", no Minecraft branding/assets anywhere;
  "Not an official Minecraft product" disclaimer in About.

## Verification checklist (for the macOS-equipped builder)

1. `tools/build/build-ios.sh` → `Libs/AetherCore.xcframework` builds.
2. `xcodegen generate` → project opens in Xcode 16.
3. Simulator run → doctor JSON renders, worlds CRUD, control editor
   drags, loopback session drives the perf chart (test-engine feature
   enabled in debug builds only).
4. iPhone XR real-device run: memory + thermal soak ≥ 30 minutes.
5. Metal surface attach once the engine milestone lands (M2).

None of these five are claimed done today.
