//! Platform-neutral input events (MTS-001 section 8).
//!
//! Touch coordinates are screen-normalized (0.0–1.0, origin top-left) so
//! layouts are resolution- and orientation-independent. The control layer
//! (`aether-controls` + `aether-input`) maps raw events onto
//! [`PlayerAction`]s.

use serde::{Deserialize, Serialize};

/// Touch phases. Wire discriminants match `aether_touch_phase` in aether.h.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TouchPhase {
    Start = 0,
    Move = 1,
    End = 2,
    Cancel = 3,
}

impl TryFrom<i32> for TouchPhase {
    type Error = ();
    fn try_from(v: i32) -> Result<Self, ()> {
        match v {
            0 => Ok(TouchPhase::Start),
            1 => Ok(TouchPhase::Move),
            2 => Ok(TouchPhase::End),
            3 => Ok(TouchPhase::Cancel),
            _ => Err(()),
        }
    }
}

/// A player action, shared by touch controls, gamepads and keyboards.
/// `Custom(u32)` is reserved for future mod-exposed action descriptors
/// (MTS-001 section 8.3): an engine or mod registers an action, the input
/// manager creates a configurable virtual button mapped to that id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayerAction {
    Move,
    Jump,
    Sneak,
    Sprint,
    Attack,
    Interact,
    Inventory,
    Chat,
    Pause,
    CameraLook,
    Custom(u32),
}

impl PlayerAction {
    pub fn key(&self) -> &'static str {
        match self {
            PlayerAction::Move => "move",
            PlayerAction::Jump => "jump",
            PlayerAction::Sneak => "sneak",
            PlayerAction::Sprint => "sprint",
            PlayerAction::Attack => "attack",
            PlayerAction::Interact => "interact",
            PlayerAction::Inventory => "inventory",
            PlayerAction::Chat => "chat",
            PlayerAction::Pause => "pause",
            PlayerAction::CameraLook => "camera_look",
            PlayerAction::Custom(_) => "custom",
        }
    }
}

/// Normalized input events flowing application -> engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputEvent {
    Touch {
        phase: TouchPhase,
        /// Screen-normalized x in [0,1], origin top-left.
        x: f32,
        /// Screen-normalized y in [0,1], origin top-left.
        y: f32,
        pointer: u64,
    },
    /// Logical key name ("Space", "Escape", "ShiftLeft", "KeyW", ...).
    Key {
        keycode: String,
        pressed: bool,
    },
    /// Camera look delta in normalized units.
    Look {
        dx: f32,
        dy: f32,
    },
    /// Virtual joystick vector, clamped to the unit circle.
    Move {
        x: f32,
        y: f32,
    },
    Text {
        text: String,
    },
}

impl InputEvent {
    pub fn touch_start(x: f32, y: f32, pointer: u64) -> InputEvent {
        InputEvent::Touch {
            phase: TouchPhase::Start,
            x,
            y,
            pointer,
        }
    }

    pub fn key(keycode: &str, pressed: bool) -> InputEvent {
        InputEvent::Key {
            keycode: keycode.to_owned(),
            pressed,
        }
    }

    pub fn look(dx: f32, dy: f32) -> InputEvent {
        InputEvent::Look { dx, dy }
    }

    pub fn move_vec(x: f32, y: f32) -> InputEvent {
        InputEvent::Move { x, y }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_phase_wire_discriminants() {
        assert_eq!(TouchPhase::Start as i32, 0);
        assert_eq!(TouchPhase::Move as i32, 1);
        assert_eq!(TouchPhase::End as i32, 2);
        assert_eq!(TouchPhase::Cancel as i32, 3);
        assert!(TouchPhase::try_from(3).is_ok());
        assert!(TouchPhase::try_from(4).is_err());
    }

    #[test]
    fn input_events_serialize_snake_case() {
        let ev = InputEvent::Touch {
            phase: TouchPhase::End,
            x: 0.5,
            y: 0.25,
            pointer: 7,
        };
        let json = serde_json::to_string(&ev).unwrap();
        assert!(json.contains("\"phase\""));
        assert!(json.contains("\"pointer\":7"));
    }
}
