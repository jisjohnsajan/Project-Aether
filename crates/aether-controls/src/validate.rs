//! Validation of control profiles: bounds, sizes, overlap, required actions.

use crate::model::{ButtonSpec, ControlProfile};
use aether_api::PlayerAction;
use thiserror::Error;

/// Actions every profile must provide (build prompt section 6: initial
/// controls list).
pub const REQUIRED_ACTIONS: &[PlayerAction] = &[
    PlayerAction::Jump,
    PlayerAction::Sneak,
    PlayerAction::Sprint,
    PlayerAction::Attack,
    PlayerAction::Interact,
    PlayerAction::Inventory,
    PlayerAction::Chat,
    PlayerAction::Pause,
];

#[derive(Debug, Error, PartialEq)]
pub enum ControlsError {
    #[error("value out of range: {0}")]
    OutOfRange(String),
    #[error("overlapping elements: {0}")]
    Overlap(String),
    #[error("missing required action: {0}")]
    MissingAction(String),
    #[error("invalid profile: {0}")]
    Invalid(String),
    #[error("deserialization: {0}")]
    Parse(String),
    #[error("io: {0}")]
    Io(String),
}

impl From<toml::de::Error> for ControlsError {
    fn from(e: toml::de::Error) -> Self {
        ControlsError::Parse(e.to_string())
    }
}

impl From<toml::ser::Error> for ControlsError {
    fn from(e: toml::ser::Error) -> Self {
        ControlsError::Parse(e.to_string())
    }
}

fn check_button(b: &ButtonSpec) -> Result<(), ControlsError> {
    let bad = |what: &str| ControlsError::OutOfRange(format!("{what} on {:?}", b.action));
    if !(0.0..=1.0).contains(&b.x) {
        return Err(bad("x"));
    }
    if !(0.0..=1.0).contains(&b.y) {
        return Err(bad("y"));
    }
    if !(0.05..=0.40).contains(&b.size) {
        return Err(bad("size"));
    }
    if !(0.05..=1.0).contains(&b.opacity) {
        return Err(bad("opacity"));
    }
    Ok(())
}

/// AABB of a button for overlap detection (size is a width fraction; treat
/// as square, generous for fingers, strict enough to catch true pile-ups).
fn half_extent(b: &ButtonSpec) -> f32 {
    b.size / 2.0
}

/// Validate a complete profile. Overlap detection is approximate (squares,
/// not circles) which is the right trade-off for a save-time check.
pub fn validate(profile: &ControlProfile) -> Result<(), ControlsError> {
    if !(0.1..=2.0).contains(&profile.sensitivity) {
        return Err(ControlsError::OutOfRange("sensitivity".into()));
    }
    let j = &profile.joystick;
    if !(0.0..=1.0).contains(&j.x) || !(0.0..=1.0).contains(&j.y) {
        return Err(ControlsError::OutOfRange("joystick position".into()));
    }
    if !(0.08..=0.40).contains(&j.size) {
        return Err(ControlsError::OutOfRange("joystick size".into()));
    }

    for b in &profile.buttons {
        check_button(b)?;
    }

    // required actions present?
    for action in REQUIRED_ACTIONS {
        if !profile
            .buttons
            .iter()
            .any(|b| &b.action == action)
        {
            return Err(ControlsError::MissingAction(action.key().into()));
        }
    }

    // overlap: buttons vs buttons and buttons vs joystick zone
    let buttons = &profile.buttons;
    for (i, a) in buttons.iter().enumerate() {
        for b in buttons.iter().skip(i + 1) {
            let dx = (a.x - b.x).abs();
            let dy = (a.y - b.y).abs();
            if dx < half_extent(a) + half_extent(b) && dy < half_extent(a) + half_extent(b) {
                return Err(ControlsError::Overlap(format!(
                    "{:?} and {:?} at ({:.2},{:.2})/({:.2},{:.2})",
                    a.action, b.action, a.x, a.y, b.x, b.y
                )));
            }
        }
        // joystick zone counts as its size square
        let jx = (a.x - profile.joystick.x).abs();
        let jy = (a.y - profile.joystick.y).abs();
        if jx < half_extent(a) + j.size / 2.0 && jy < half_extent(a) + j.size / 2.0 {
            return Err(ControlsError::Overlap(format!(
                "{:?} overlaps the joystick zone",
                a.action
            )));
        }
    }

    Ok(())
}
