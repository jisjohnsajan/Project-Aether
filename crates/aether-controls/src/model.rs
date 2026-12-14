//! Control profile model: normalized layouts for a mobile-first control
//! surface (MTS-001 section 8.1/8.2).

use aether_api::PlayerAction;
use serde::{Deserialize, Serialize};

/// Stick mode for movement: analog stick (default) or D-pad.
/// Wire: variant names ("Stick", "Dpad"); the D-pad variant is offered
/// for players who prefer Bedrock-style taps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
/// Wire: variant names ("Stick", "Dpad").
pub enum MoveMode {
    #[default]
    Stick,
    Dpad,
}

/// Handedness flips the whole layout across the vertical center line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Wire: variant names ("Right", "Left").
pub enum Handedness {
    Right,
    Left,
}

impl Default for Handedness {
    fn default() -> Self {
        Handedness::Right
    }
}

/// Button shape hint for the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Wire: variant names ("Circle", "Rect").
pub enum Shape {
    Circle,
    Rect,
}

/// One virtual button. Coordinates are the *center* in normalized
/// viewport units; `size` is the fraction of viewport width (0.05–0.40).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ButtonSpec {
    pub action: PlayerAction,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// 0.05–1.0; translucent controls are a customization requirement.
    pub opacity: f32,
    pub shape: Shape,
    /// Optional display label; defaults to the action key.
    #[serde(default)]
    pub label: Option<String>,
}

/// The movement joystick zone.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct JoystickSpec {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub opacity: f32,
    #[serde(default)]
    pub mode: MoveMode,
}

/// A complete, named control layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ControlProfile {
    pub name: String,
    pub handedness: Handedness,
    /// Look sensitivity multiplier, 0.1–2.0.
    pub sensitivity: f32,
    pub joystick: JoystickSpec,
    pub buttons: Vec<ButtonSpec>,
    /// Bumped whenever fields change meaning; loaders tolerate older files.
    pub layout_version: u32,
}

impl Default for ControlProfile {
    fn default() -> Self {
        ControlProfile::default_profile()
    }
}

impl ControlProfile {
    /// Right-handed default per MTS-001 section 8.1 plus the build prompt's
    /// sprint and pause buttons. Positions follow mobile-first conventions:
    /// stick lower-left, action cluster lower-right, top corners reserved
    /// for UI. Coordinates are centers, normalized.
    pub fn default_profile() -> ControlProfile {
        let button = |action: PlayerAction, x: f32, y: f32, label: Option<&str>| ButtonSpec {
            action,
            x,
            y,
            size: 0.11,
            opacity: 0.7,
            shape: Shape::Circle,
            label: label.map(str::to_owned),
        };
        ControlProfile {
            name: "default".into(),
            handedness: Handedness::Right,
            sensitivity: 1.0,
            joystick: JoystickSpec {
                x: 0.22,
                y: 0.72,
                size: 0.22,
                opacity: 0.55,
                mode: MoveMode::Stick,
            },
            buttons: vec![
                button(PlayerAction::Jump, 0.70, 0.66, None),
                button(PlayerAction::Sneak, 0.58, 0.80, None),
                button(PlayerAction::Sprint, 0.83, 0.52, None),
                button(PlayerAction::Attack, 0.88, 0.68, None),
                button(PlayerAction::Interact, 0.76, 0.82, None),
                button(PlayerAction::Inventory, 0.88, 0.20, None),
                button(PlayerAction::Chat, 0.07, 0.18, None),
                button(PlayerAction::Pause, 0.93, 0.06, None),
            ],
            layout_version: 1,
        }
    }

    /// Mirror every x coordinate (x -> 1 - x) for left-handed play.
    pub fn default_left_handed() -> ControlProfile {
        let mut p = ControlProfile::default_profile();
        p.name = "left-handed".into();
        p.handedness = Handedness::Left;
        p.joystick.x = 1.0 - p.joystick.x;
        for b in &mut p.buttons {
            b.x = 1.0 - b.x;
        }
        p
    }

    /// Mirror this profile in place (used by the editor's handedness toggle).
    pub fn mirror(&mut self) {
        self.handedness = match self.handedness {
            Handedness::Right => Handedness::Left,
            Handedness::Left => Handedness::Right,
        };
        self.joystick.x = 1.0 - self.joystick.x;
        for b in &mut self.buttons {
            b.x = 1.0 - b.x;
        }
    }
}
