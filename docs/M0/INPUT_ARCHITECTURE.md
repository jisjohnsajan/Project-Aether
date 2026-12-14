# Input Architecture — one semantic model, engine-specific adapters

Updated: 2026-12-13 (session 2). Implemented in `crates/input-core` and
`crates/input-java`; unit-tested in the 135-test workspace suite.

## 1. Design (per the project spec)

Two strictly separate interfaces:

1. **Application interface** — launcher, versions, settings, worlds
   (the Kotlin/Compose app in session 1's layer).
2. **In-game interface** — transparent touch controls layered over the game
   surface, passing input to the engine without blocking rendering; game
   menus keep receiving normal events.

The shared layer is a **semantic input model** — no dependency on any
Minecraft version or LWJGL generation:

```
ButtonAction:  MoveForward | MoveBackward | MoveLeft | MoveRight | Jump |
               Sneak | Sprint | Attack | Interact | PickBlock |
               OpenInventory | OpenChat | Pause | ToggleDebugInfo
AnalogAction:  Look { dx, dy } | Joystick { x, y } | HotbarSelect { slot }
SemanticEvent: Button { action, Pressed/Released } | Analog(...)
```

Engine adapters translate semantics; nothing patches Minecraft's movement or
game logic — **the original game receives normal input events and processes
them itself.**

## 2. Java adapter (implemented, evidence in TEST_RESULTS §6)

Two eras, real key codes:

| Semantic action | LWJGL2 code (MC ≤ 1.12) | GLFW3 code (MC ≥ 1.13) |
| --- | --- | --- |
| Move forward | 17 (`KEY_W`) | 87 (`GLFW_KEY_W`) |
| Move backward | 31 | 83 |
| Move left | 30 | 65 |
| Move right | 32 | 68 |
| Jump | 57 (`KEY_SPACE`) | 32 |
| Sneak | 42 (`KEY_LSHIFT`) | 340 |
| Sprint | 29 (`KEY_LCONTROL`) | 341 |
| Attack / Interact / Pick | mouse 0 / 1 / 2 (both eras) | |
| Open inventory | 18 | 69 |
| Open chat | 20 | 84 |
| Pause / menu | 1 | 256 |
| Debug info (F3) | 61 | 292 |
| Hotbar slot 1–9 | 2–10 | 49–57 |

`translate_look(dx, dy, sensitivity)` produces relative mouse movement;
`translate_scroll(dy)` maps hotbar cycling; era selection is derived from
the version id (1.13+ / 17w43a+ snapshots → GLFW3). Run
`aether keymap <version>` to print the table for any version (TEST_RESULTS §6).

## 3. Layout & profile model (implemented, serialized as JSON)

* Normalized coordinates (0–1) → resolution/scale independent.
* Buttons (x, y, w, h, opacity), joystick zone (radius + **deadzone** +
  clamping to unit vector), look sensitivity, left/right-handedness with
  automatic mirroring (x → 1−x−w).
* Multiple saved profiles per layout; `default_profiles()` ships right- and
  left-handed defaults.
* Hit-testing and joystick math are pure functions — unit-tested (deadzone
  returns zero inside 15% of radius; full deflection clamps to 1.0).

## 4. Android injection path (next milestone)

On Android the platform layer (session 1's C ABI + the JNI host) will feed
these translated events into the JVM through the GLFW callback surface our
compatibility layer provides (the same seam PojavLauncher-style integrations
use). The semantic layer is deliberately engine-agnostic, so the native Rust
engine (Horizon adapter) and future engines reuse the same profiles and
translation tables — per the spec's requirement that the input system not
depend on a particular Minecraft version.
