# ADR-013 — gl4es as the first graphics compatibility layer (bundled, compilation ≠ rendering)

**Status:** Accepted & implemented (session 4; on-device rendering remains
open). Evidence: `docs/build-logs/2026-12-14-session4.md`, `upstream-pin.toml`.

## Context

Minecraft Java Edition targets desktop OpenGL; Android GPUs expose OpenGL ES
(+Vulkan). The renderer selection policy (docs/M0/GRAPHICS_COMPATIBILITY.md,
implemented in `graphics-core`) picks gl4es (MIT) for the desktop-GL→GLES
translation of the 1.13–1.20.1 era with partial 3.x coverage, and LTW as the
1.17+ core-profile path. The user directive for M2: integrate the actual
compatibility layer — and never report compatibility from compilation alone.

## Decision

1. **gl4es vendored and built for all four ABIs** at pinned upstream commit
   `806c8089e60c2a266588f2580a4a3d90452c7b6d` (ptitSeb/gl4es, MIT; source
   fetched by `tools/build/fetch-gl4es.sh`, not committed). Built via the
   NDK's CMake toolchain file per ABI, output `libgl4es.so` per ABI in the
   universal APK. Two build bugs were found and fixed by the verification
   gate: (a) configuring without the NDK toolchain file silently defaults
   to one ABI; (b) reconfiguring a cached build dir for a different ABI
   produces wrong-machine binaries — the script now uses a fresh dir per ABI
   and every packaged .so is machine-checked inside the APK.
2. **Honesty rule**: shipping and compiling gl4es is NOT a rendering
   claim. The open work is the *live surface bridge*: the game's LWJGL/GLFW
   must call into our layer with an ANativeWindow-backed EGL surface and
   receive input through the callback bridge (the PojavLauncher-style
   GLFW shim). Until a device run shows the vanilla title screen, graphics
   remains "bundled, unverified on-device" in STATUS.md.
3. **LTW** stays the documented 1.17+ path (per the selection model); it is
   NOT vendored this session. Vulkan claims stay out of EngineInfo until a
   Vulkan-capable path is actually bundled and verified.

## Consequences

* The APK now carries a genuine desktop-GL translation layer for every ABI
  (including both 32-bit ABIs).
* The remaining M2 device work is precisely scoped: surface bridge + GLFW
  callback shim + on-device runbook execution.
