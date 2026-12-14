# Graphics Compatibility — renderer selection model for desktop GL on mobile GPUs

Updated: 2026-12-13 (session 2). Facts below are from the M0 audit
(docs/M0/SOURCE_AUDIT.md) and cited public sources; the selection policy is
implemented and unit-tested in `crates/graphics-core`.

## 1. The problem, stated honestly

Minecraft Java Edition targets **desktop OpenGL**:

| MC generation | GL expectation | LWJGL |
| --- | --- | --- |
| ≤ 1.12.2 | fixed-function / GL 1.x–2.x | LWJGL 2 |
| 1.13 – 1.16.5 | GL 2.1-era + core use | LWJGL 3 (GLFW) |
| 1.17+ | **desktop GL 3.2 core profile** | LWJGL 3 (GLFW) |
| 26.x era | vanilla is migrating toward a Vulkan renderer (announced by Mojang, 2026) | — |

Mobile GPUs expose **OpenGL ES** (and Vulkan). Desktop GL calls are **not**
automatically available on ES; a translation layer is mandatory, and each
layer covers a specific GL range:

* **gl4es** (ptitSeb, MIT): translates desktop **OpenGL 1.x–2.1** (plus parts
  of 3.x) onto **GLES 2.0/1.1**. Proven for the ≤ 1.12.2 era; GL 3.2-core
  content is beyond its design range.
* **LTW — "Large Thin Wrapper"** (MojoLauncher/LTW, used via the FCL
  renderer-plugin ecosystem): a thin **OpenGL core-profile → OpenGL ES**
  wrapper intended primarily for Minecraft; the practical path for MC 1.17+
  on GLES-only devices.
* **Vulkan**: vanilla's own renderer migration makes Vulkan-capable devices
  the forward-looking target (MoltenVK on iOS likewise).

## 2. Selection policy (implemented in graphics-core)

```
select_renderer(device_caps, mc_version, arch) -> RendererSelection {
    renderer:    Gl4Es | LtwVulkan | NativeGles | Headless,
    warnings:    Vec<String>,       // explicit, user-visible
    unsupported: Vec<String>,       // features known to be out of range
}
```

Rules (unit-tested):

1. No GLES and no Vulkan surface → **Headless** with an explicit warning
   (this is the desktop CI case; never silently assumed).
2. GL 3.2-core era (1.17+) on a Vulkan-capable device → **LtwVulkan**, with
   the caveat that GL 4.x features used by shader mods are reported
   unsupported, not hidden.
3. GL 3.2-core era on GLES-only devices → **Gl4Es** with a mandatory
   warning that 3.x coverage is partial; GLES2-only devices get an extra
   "may fail to run" warning; low `max texture size` warns about
   resource packs.
4. Older generations → **Gl4Es** (its verified range), no core-profile
   warning.

The backend **reports unsupported features rather than silently failing** —
per the project spec, a missing capability must surface in diagnostics, not
appear as a mysterious crash later.

## 3. Evidence status

* Unit tests: 5 renderer-selection scenarios pass (135-test workspace suite).
* Desktop smoke (this session): 1.20.4 reached GLFW init on the original jar
  and failed exactly at window creation (`GLFW error [0x1000E] Failed to
  detect any supported platform`) — i.e. the game itself confirmed there is
  no display/GL surface, matching the model's Headless outcome.
* On-device rendering (gl4es/LTW on Android) is milestone M5/M6 work and is
  **not claimed to work yet**; no device was available in this sandbox.

## 4. Android bridge plan (next milestone)

1. Surface acquired via ANativeWindow (Kotlin app → C ABI → engine layer).
2. gl4es (or LTW plugin, per the selection model) provides the desktop GL
   surface over GLES; GLFW callbacks are served from our input layer.
3. OpenAL soft via the same compatibility stack for audio.
4. Per-device capability detection (GLES version, max texture size, Vulkan
   availability) feeds `select_renderer` before the JVM is started, so the
   user gets the compatibility verdict **before** a 80 MB download completes.
