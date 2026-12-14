# ADR-004: iOS rendering & integration architecture

Date: 2026-12-13 · Status: Accepted (execution pending macOS)

## Context

iPhone XR and newer, iOS 18 minimum, SwiftUI app, Rust core, Metal. The
sandbox cannot build iOS (no Xcode) — see IOS_XR_COMPATIBILITY.md.

## Decision

1. The same C ABI (`aether.h`) via a bridging header; Swift calls it
   directly (no JNI layer needed on iOS). Typed Swift wrapper:
   `apps/ios/Aether/Core/AetherCore.swift`.
2. Swift registers a C function-pointer event callback (the trampoline)
   — events also mirror into the poll channel for tooling.
3. Rendering belongs to the engine on iOS: wgpu's Metal backend creates
   its surface on the session view's `MTKView`/`CAMetalLayer`. The app's
   MTKView region today renders a clear color + live status and its
   comments say exactly that; no fake 3D.
4. Memory/thermal for A12/3 GB: default render distance 8, resolution
   scale 0.85, fps limit 60 (Settings defaults); thermal state flows into
   the perf overlay; `min_memory_mb` gating refuses hopeless configs
   explicitly.
5. No iOS 26+ APIs anywhere; deployment target 18.0.

## Consequences

* The iOS app is source-complete but unverifiable here; first macOS
  build must reconcile any Swift-version nits flagged in the subagent's
  review notes (documented in apps/ios/README.md).
* Vulkan/GLES3 assumptions from Android do NOT leak into iOS (backend
   enum carries Metal separately in capability cards).
