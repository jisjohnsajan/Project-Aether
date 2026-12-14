//! input-core — the engine-independent **semantic input model** and the
//! on-screen control layout / profile model.
//!
//! This is the shared input architecture required by Project Aether: the
//! mobile GUI produces semantic actions; engine-specific adapters
//! (`input-java` for Java Minecraft, future `input-native` for Rust engines)
//! translate them into whatever the active engine expects. The model never
//! depends on a Minecraft version or a particular LWJGL generation.
//!
//! Coordinates are normalized (0.0..1.0) against the control surface, so the
//! same layout works at any resolution and scale.

use aether_foundation::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

// ---------------------------------------------------------------------------
// Semantic actions
// ---------------------------------------------------------------------------

/// Button-like actions (press / release).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ButtonAction {
    MoveForward,
    MoveBackward,
    MoveLeft,
    MoveRight,
    Jump,
    Sneak,
    Sprint,
    Attack,
    Interact,
    PickBlock,
    OpenInventory,
    OpenChat,
    Pause,
    ToggleDebugInfo,
}

/// Analog actions (continuous values).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnalogAction {
    /// Camera look delta.
    Look { dx: f32, dy: f32 },
    /// Movement joystick vector, each component in -1.0..1.0.
    Joystick { x: f32, y: f32 },
    /// Hotbar slot selection (1..=9).
    HotbarSelect { slot: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonState {
    Pressed,
    Released,
}

/// All button actions, stable order (used to render keymap tables).
pub const ALL_BUTTON_ACTIONS: &[ButtonAction] = &[
    ButtonAction::MoveForward,
    ButtonAction::MoveBackward,
    ButtonAction::MoveLeft,
    ButtonAction::MoveRight,
    ButtonAction::Jump,
    ButtonAction::Sneak,
    ButtonAction::Sprint,
    ButtonAction::Attack,
    ButtonAction::Interact,
    ButtonAction::PickBlock,
    ButtonAction::OpenInventory,
    ButtonAction::OpenChat,
    ButtonAction::Pause,
    ButtonAction::ToggleDebugInfo,
];

#[derive(Debug, Clone, PartialEq)]
pub enum SemanticEvent {
    Button { action: ButtonAction, state: ButtonState },
    Analog(AnalogAction),
}

// ---------------------------------------------------------------------------
// Layout model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Handedness {
    Left,
    Right,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlButton {
    pub action: ButtonAction,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoystickZone {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// Deadzone as a fraction of radius.
    pub deadzone: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub handedness: Handedness,
    pub buttons: Vec<ControlButton>,
    pub joystick: JoystickZone,
    pub look_sensitivity: f32,
}

fn button(action: ButtonAction, x: f32, y: f32, w: f32, h: f32) -> ControlButton {
    ControlButton { action, x, y, w, h, opacity: 0.7 }
}

impl Layout {
    /// Right-handed default: joystick lower-left, action cluster lower-right,
    /// hotbar/transport top.
    pub fn default_right_handed() -> Self {
        Layout {
            name: "right-default".into(),
            handedness: Handedness::Right,
            buttons: vec![
                button(ButtonAction::Jump, 0.30, 0.66, 0.10, 0.10),
                button(ButtonAction::Sneak, 0.07, 0.62, 0.09, 0.09),
                button(ButtonAction::Sprint, 0.30, 0.53, 0.09, 0.09),
                button(ButtonAction::Attack, 0.86, 0.64, 0.11, 0.11),
                button(ButtonAction::Interact, 0.72, 0.72, 0.11, 0.11),
                button(ButtonAction::PickBlock, 0.86, 0.47, 0.09, 0.09),
                button(ButtonAction::OpenInventory, 0.88, 0.79, 0.09, 0.09),
                button(ButtonAction::OpenChat, 0.72, 0.87, 0.09, 0.09),
                button(ButtonAction::Pause, 0.93, 0.05, 0.07, 0.07),
                button(ButtonAction::ToggleDebugInfo, 0.85, 0.05, 0.07, 0.07),
            ],
            joystick: JoystickZone { x: 0.18, y: 0.76, radius: 0.10, deadzone: 0.15 },
            look_sensitivity: 1.0,
        }
    }

    /// Mirror for left-handed users (every x becomes 1 - x - w).
    pub fn mirrored(&self) -> Layout {
        let buttons = self
            .buttons
            .iter()
            .map(|b| {
                let mut b = b.clone();
                b.x = 1.0 - b.x - b.w;
                b
            })
            .collect();
        let joystick = JoystickZone {
            x: 1.0 - self.joystick.x,
            y: self.joystick.y,
            radius: self.joystick.radius,
            deadzone: self.joystick.deadzone,
        };
        Layout {
            name: format!("{}-left", self.name),
            handedness: Handedness::Left,
            buttons,
            joystick,
            look_sensitivity: self.look_sensitivity,
        }
    }
}

/// Buttons under a touch point (all overlapping hits, in layout order).
pub fn hit_test(layout: &Layout, x: f32, y: f32) -> Vec<ButtonAction> {
    layout
        .buttons
        .iter()
        .filter(|b| x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h)
        .map(|b| b.action)
        .collect()
}

/// Movement vector from a touch inside a joystick zone, in -1.0..1.0,
/// with deadzone and radius clamping applied.
pub fn joystick_vector(zone: &JoystickZone, x: f32, y: f32) -> (f32, f32) {
    let dx = x - zone.x;
    let dy = y - zone.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= zone.deadzone * zone.radius || len == 0.0 {
        return (0.0, 0.0);
    }
    let clamped = len.min(zone.radius);
    let mag = clamped / zone.radius;
    ((dx / len) * mag, (dy / len) * mag)
}

// ---------------------------------------------------------------------------
// Profiles
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputProfile {
    pub name: String,
    pub layout: Layout,
    pub sensitivity: f32,
    pub scale: f32,
    pub opacity: f32,
}

pub fn default_profiles() -> Vec<InputProfile> {
    let right = Layout::default_right_handed();
    vec![
        InputProfile { name: "default-right".into(), layout: right.clone(), sensitivity: 1.0, scale: 1.0, opacity: 0.7 },
        InputProfile { name: "default-left".into(), layout: right.mirrored(), sensitivity: 1.0, scale: 1.0, opacity: 0.7 },
    ]
}

pub fn save_profiles(path: &Path, profiles: &[InputProfile]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_vec_pretty(profiles)?)?;
    Ok(())
}

pub fn load_profiles(path: &Path) -> Result<Vec<InputProfile>> {
    let s = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&s)?)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_finds_button_by_center() {
        let layout = Layout::default_right_handed();
        let hits = hit_test(&layout, 0.35, 0.71); // inside Jump (0.30..0.40, 0.66..0.76)
        assert!(hits.contains(&ButtonAction::Jump));
        assert!(hit_test(&layout, 0.5, 0.5).is_empty());
    }

    #[test]
    fn joystick_deadzone_and_clamp() {
        let zone = JoystickZone { x: 0.5, y: 0.5, radius: 0.10, deadzone: 0.15 };
        // deadzone -> zero
        assert_eq!(joystick_vector(&zone, 0.505, 0.5), (0.0, 0.0));
        // full right -> (1, 0)
        let (x, y) = joystick_vector(&zone, 0.65, 0.5);
        assert!((x - 1.0).abs() < 1e-6 && y.abs() < 1e-6);
        // beyond radius clamps to 1
        let (x, _) = joystick_vector(&zone, 0.95, 0.5);
        assert!((x - 1.0).abs() < 1e-6);
        // inside: proportional
        let (x, _) = joystick_vector(&zone, 0.55, 0.5); // half radius -> 0.5
        assert!((x - 0.5).abs() < 1e-6);
    }

    #[test]
    fn mirror_swaps_sides() {
        let right = Layout::default_right_handed();
        let left = right.mirrored();
        assert_eq!(left.handedness, Handedness::Left);
        let rj = &right.joystick;
        let lj = &left.joystick;
        assert!((lj.x - (1.0 - rj.x)).abs() < 1e-6);
        for (rb, lb) in right.buttons.iter().zip(left.buttons.iter()) {
            assert!((lb.x + lb.w + rb.x - 1.0).abs() < 1e-5);
            assert_eq!(rb.action, lb.action);
        }
        // mirrored layout is still usable: attack cluster now on the left
        let attack_left = left.buttons.iter().find(|b| b.action == ButtonAction::Attack).unwrap();
        assert!(attack_left.x < 0.5);
    }

    #[test]
    fn profile_roundtrip() {
        let dir = std::env::temp_dir().join(format!("input-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let profiles = default_profiles();
        save_profiles(&dir.join("profiles.json"), &profiles).unwrap();
        let loaded = load_profiles(&dir.join("profiles.json")).unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].layout.buttons.len(), profiles[0].layout.buttons.len());
        assert_eq!(loaded[1].layout.handedness, Handedness::Left);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
