//! # aether-input
//!
//! Normalizes physical and virtual input into engine events (MTS-001
//! section 8, P5: designed for touchscreens, not adapted desktop layouts).
//!
//! - [`VirtualJoystick`]: raw touch offsets -> clamped, dead-zoned unit
//!   vector.
//! - [`VirtualButton`]: press/release edges with long-press detection.
//! - [`LookFilter`]: camera drag deltas with sensitivity and Y inversion.
//! - [`gamepad_action`]: physical controller key -> [`PlayerAction`].
//!
//! All math is pure and unit-tested; the platform layer only supplies raw
//! coordinates.

pub mod buttons;
pub mod camera;
pub mod joystick;

pub use buttons::{ButtonTransition, VirtualButton};
pub use camera::LookFilter;
pub use joystick::VirtualJoystick;

use aether_api::PlayerAction;

/// Maps a physical gamepad/keyboard key name onto a player action.
/// The table mirrors the defaults Minecraft players expect (space jump,
/// left shift sneak, left control sprint) and stays small and documented —
/// remapping lives in control profiles, not here.
pub fn gamepad_action(key: &str) -> Option<PlayerAction> {
    match key {
        "Space" => Some(PlayerAction::Jump),
        "ShiftLeft" | "ShiftRight" => Some(PlayerAction::Sneak),
        "ControlLeft" | "ControlRight" => Some(PlayerAction::Sprint),
        "KeyE" => Some(PlayerAction::Inventory),
        "KeyT" => Some(PlayerAction::Chat),
        "Escape" => Some(PlayerAction::Pause),
        "MouseLeft" => Some(PlayerAction::Attack),
        "MouseRight" => Some(PlayerAction::Interact),
        _ => None,
    }
}
