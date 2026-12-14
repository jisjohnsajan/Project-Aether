//! input-java — translates the shared semantic input model into the
//! keyboard/mouse event vocabulary of original Java Minecraft.
//!
//! Two eras, two keymaps:
//! * **LWJGL 2** (`org.lwjgl.input.Keyboard` codes) — Minecraft 1.12.2 and
//!   older. Example: `KEY_W = 17`, `KEY_1 = 2`, `KEY_ESCAPE = 1`.
//! * **GLFW 3** (`GLFW_KEY_*` codes) — Minecraft 1.13 and newer. Example:
//!   `GLFW_KEY_W = 87`, `GLFW_KEY_1 = 49`, `GLFW_KEY_ESCAPE = 256`.
//!
//! The numeric constants are the public LWJGL/GLFW API values. On Android
//! these events are injected through the GLFW callback surface our platform
//! layer provides — Minecraft receives normal input events and processes
//! them itself; we never patch player movement or game logic.

use input_core::{ButtonAction, ButtonState};

/// Input era of a Minecraft version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McInputEra {
    /// org.lwjgl.input.Keyboard (MC <= 1.12).
    Lwjgl2,
    /// GLFW keycodes through LWJGL 3 (MC >= 1.13).
    Glfw3,
}

/// Era from a version id: 1.13+ and snapshots from 17w43a onward use LWJGL 3.
pub fn era_for_version(id: &str) -> McInputEra {
    // snapshot ids like "17w43a"
    let b = id.as_bytes();
    if b.len() >= 5 && b[2] == b'w' && b[0].is_ascii_digit() && b[1].is_ascii_digit() {
        let yy: u32 = id[0..2].parse().unwrap_or(0);
        let ww: u32 = id[3..5].parse().unwrap_or(0);
        return match yy {
            y if y > 17 => McInputEra::Glfw3,
            17 if ww >= 43 => McInputEra::Glfw3,
            _ => McInputEra::Lwjgl2,
        };
    }
    let parts: Vec<u64> = id.split('.').filter_map(|p| p.parse().ok()).collect();
    if parts.len() >= 2 && parts[0] == 1 && parts[1] >= 13 {
        McInputEra::Glfw3
    } else {
        McInputEra::Lwjgl2
    }
}

// ---------------------------------------------------------------------------
// Events the Java adapter emits
// ---------------------------------------------------------------------------

/// Java-side input event (consumed by the GLFW/LWJGL bridge on the platform).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JavaInputEvent {
    KeyPress { key: u32 },
    KeyRelease { key: u32 },
    MouseMove { dx: f64, dy: f64 },
    MouseButtonPress { button: u8 },
    MouseButtonRelease { button: u8 },
    Scroll { dy: f64 },
}

// ---------------------------------------------------------------------------
// Key tables
// ---------------------------------------------------------------------------

/// Keyboard code for a button action in the given era (None => mouse action).
pub fn key_for(action: ButtonAction, era: McInputEra) -> Option<u32> {
    let code = match (action, era) {
        (ButtonAction::MoveForward, McInputEra::Lwjgl2) => 17,      // KEY_W
        (ButtonAction::MoveForward, McInputEra::Glfw3) => 87,       // GLFW_KEY_W
        (ButtonAction::MoveBackward, McInputEra::Lwjgl2) => 31,     // KEY_S
        (ButtonAction::MoveBackward, McInputEra::Glfw3) => 83,      // GLFW_KEY_S
        (ButtonAction::MoveLeft, McInputEra::Lwjgl2) => 30,         // KEY_A
        (ButtonAction::MoveLeft, McInputEra::Glfw3) => 65,          // GLFW_KEY_A
        (ButtonAction::MoveRight, McInputEra::Lwjgl2) => 32,        // KEY_D
        (ButtonAction::MoveRight, McInputEra::Glfw3) => 68,        // GLFW_KEY_D
        (ButtonAction::Jump, McInputEra::Lwjgl2) => 57,             // KEY_SPACE
        (ButtonAction::Jump, McInputEra::Glfw3) => 32,              // GLFW_KEY_SPACE
        (ButtonAction::Sneak, McInputEra::Lwjgl2) => 42,            // KEY_LSHIFT
        (ButtonAction::Sneak, McInputEra::Glfw3) => 340,            // GLFW_KEY_LEFT_SHIFT
        (ButtonAction::Sprint, McInputEra::Lwjgl2) => 29,           // KEY_LCONTROL
        (ButtonAction::Sprint, McInputEra::Glfw3) => 341,          // GLFW_KEY_LEFT_CONTROL
        (ButtonAction::OpenInventory, McInputEra::Lwjgl2) => 18,    // KEY_E
        (ButtonAction::OpenInventory, McInputEra::Glfw3) => 69,      // GLFW_KEY_E
        (ButtonAction::OpenChat, McInputEra::Lwjgl2) => 20,         // KEY_T
        (ButtonAction::OpenChat, McInputEra::Glfw3) => 84,          // GLFW_KEY_T
        (ButtonAction::Pause, McInputEra::Lwjgl2) => 1,             // KEY_ESCAPE
        (ButtonAction::Pause, McInputEra::Glfw3) => 256,            // GLFW_KEY_ESCAPE
        (ButtonAction::ToggleDebugInfo, McInputEra::Lwjgl2) => 61,  // KEY_F3
        (ButtonAction::ToggleDebugInfo, McInputEra::Glfw3) => 292,  // GLFW_KEY_F3
        // mouse-mapped actions:
        (ButtonAction::Attack, _) | (ButtonAction::Interact, _) | (ButtonAction::PickBlock, _) => {
            return None
        }
    };
    Some(code)
}

/// Mouse button for mouse-mapped actions (GLFW button indices).
pub fn mouse_button_for(action: ButtonAction) -> Option<u8> {
    match action {
        ButtonAction::Attack => Some(0),
        ButtonAction::Interact => Some(1),
        ButtonAction::PickBlock => Some(2),
        _ => None,
    }
}

/// Hotbar slot 1..=9 -> digit key.
pub fn hotbar_key(slot: u8, era: McInputEra) -> Option<u32> {
    if !(1..=9).contains(&slot) {
        return None;
    }
    match era {
        McInputEra::Lwjgl2 => Some(1 + slot as u32),  // KEY_1 = 2 ... KEY_9 = 10
        McInputEra::Glfw3 => Some(48 + slot as u32),  // GLFW_KEY_1 = 49 ... GLFW_KEY_9 = 57
    }
}

/// Human-readable name (used by the CLI keymap table and the GUI editor).
pub fn action_name(action: ButtonAction) -> &'static str {
    match action {
        ButtonAction::MoveForward => "Move forward",
        ButtonAction::MoveBackward => "Move backward",
        ButtonAction::MoveLeft => "Move left",
        ButtonAction::MoveRight => "Move right",
        ButtonAction::Jump => "Jump",
        ButtonAction::Sneak => "Sneak",
        ButtonAction::Sprint => "Sprint",
        ButtonAction::Attack => "Attack (mouse left)",
        ButtonAction::Interact => "Interact (mouse right)",
        ButtonAction::PickBlock => "Pick block (mouse middle)",
        ButtonAction::OpenInventory => "Open inventory",
        ButtonAction::OpenChat => "Open chat",
        ButtonAction::Pause => "Pause / menu",
        ButtonAction::ToggleDebugInfo => "Debug info (F3)",
    }
}

// ---------------------------------------------------------------------------
// Translation
// ---------------------------------------------------------------------------

/// Translate a semantic button event into a Java input event.
pub fn translate_button(
    action: ButtonAction,
    state: ButtonState,
    era: McInputEra,
) -> Option<JavaInputEvent> {
    if let Some(key) = key_for(action, era) {
        return Some(match state {
            ButtonState::Pressed => JavaInputEvent::KeyPress { key },
            ButtonState::Released => JavaInputEvent::KeyRelease { key },
        });
    }
    if let Some(button) = mouse_button_for(action) {
        return Some(match state {
            ButtonState::Pressed => JavaInputEvent::MouseButtonPress { button },
            ButtonState::Released => JavaInputEvent::MouseButtonRelease { button },
        });
    }
    None
}

/// Translate a camera-look delta (from touch drag or joystick) into a
/// relative mouse movement event, scaled by sensitivity.
pub fn translate_look(dx: f32, dy: f32, sensitivity: f32) -> JavaInputEvent {
    JavaInputEvent::MouseMove {
        dx: (dx * sensitivity) as f64,
        dy: (dy * sensitivity) as f64,
    }
}

/// Hotbar slot selection -> digit key press.
pub fn translate_hotbar(slot: u8, era: McInputEra) -> Option<JavaInputEvent> {
    hotbar_key(slot, era).map(|key| JavaInputEvent::KeyPress { key })
}

/// Scroll wheel (hotbar cycling in-game).
pub fn translate_scroll(dy: f64) -> JavaInputEvent {
    JavaInputEvent::Scroll { dy }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eras_per_version() {
        assert_eq!(era_for_version("1.8.9"), McInputEra::Lwjgl2);
        assert_eq!(era_for_version("1.12.2"), McInputEra::Lwjgl2);
        assert_eq!(era_for_version("1.13"), McInputEra::Glfw3);
        assert_eq!(era_for_version("1.20.4"), McInputEra::Glfw3);
        assert_eq!(era_for_version("1.21.1"), McInputEra::Glfw3);
        assert_eq!(era_for_version("17w43a"), McInputEra::Glfw3);
        assert_eq!(era_for_version("17w31a"), McInputEra::Lwjgl2);
        assert_eq!(era_for_version("18w31a"), McInputEra::Glfw3);
    }

    #[test]
    fn forward_maps_differently_per_era() {
        assert_eq!(key_for(ButtonAction::MoveForward, McInputEra::Lwjgl2), Some(17));
        assert_eq!(key_for(ButtonAction::MoveForward, McInputEra::Glfw3), Some(87));
        // the numeric ranges must never overlap by accident for core keys
        assert_ne!(key_for(ButtonAction::Jump, McInputEra::Lwjgl2), key_for(ButtonAction::Jump, McInputEra::Glfw3));
    }

    #[test]
    fn mouse_actions_map_to_buttons() {
        assert_eq!(mouse_button_for(ButtonAction::Attack), Some(0));
        assert_eq!(mouse_button_for(ButtonAction::Interact), Some(1));
        assert_eq!(mouse_button_for(ButtonAction::PickBlock), Some(2));
        assert!(key_for(ButtonAction::Attack, McInputEra::Glfw3).is_none());
        assert_eq!(
            translate_button(ButtonAction::Attack, ButtonState::Pressed, McInputEra::Glfw3),
            Some(JavaInputEvent::MouseButtonPress { button: 0 })
        );
    }

    #[test]
    fn hotbar_slots() {
        assert_eq!(hotbar_key(1, McInputEra::Lwjgl2), Some(2));
        assert_eq!(hotbar_key(1, McInputEra::Glfw3), Some(49));
        assert_eq!(hotbar_key(9, McInputEra::Glfw3), Some(57));
        assert!(hotbar_key(10, McInputEra::Glfw3).is_none());
        assert!(hotbar_key(0, McInputEra::Lwjgl2).is_none());
    }

    #[test]
    fn look_translation_scales_by_sensitivity() {
        match translate_look(10.0, 4.0, 0.5) {
            JavaInputEvent::MouseMove { dx, dy } => {
                assert!((dx - 5.0).abs() < 1e-9);
                assert!((dy - 2.0).abs() < 1e-9);
            }
            _ => panic!("expected mouse move"),
        }
    }
}
