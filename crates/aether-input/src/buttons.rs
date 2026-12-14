//! Virtual button state machine: press edges, release durations, long press.

use std::time::{Duration, Instant};

use aether_api::PlayerAction;

/// The result of feeding a button a new pressed state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonTransition {
    /// The button was just pressed.
    Pressed,
    /// The button was released after `duration_ms` milliseconds of holding;
    /// `long` is true when it exceeded the long-press threshold.
    Released { duration_ms: u128, long: bool },
    /// No edge: the state did not change.
    None,
}

/// A single virtual (on-screen) button.
#[derive(Debug)]
pub struct VirtualButton {
    pub action: PlayerAction,
    pressed: bool,
    pressed_at: Option<Instant>,
    long_press: Duration,
}

impl VirtualButton {
    pub fn new(action: PlayerAction, long_press: Duration) -> Self {
        VirtualButton {
            action,
            pressed: false,
            pressed_at: None,
            long_press,
        }
    }

    pub fn is_pressed(&self) -> bool {
        self.pressed
    }

    /// Feed the raw contact state and get the transition, if any.
    pub fn update(&mut self, pressed: bool) -> ButtonTransition {
        if pressed == self.pressed {
            return ButtonTransition::None;
        }
        if pressed {
            self.pressed = true;
            self.pressed_at = Some(Instant::now());
            ButtonTransition::Pressed
        } else {
            self.pressed = false;
            let held_ms = self
                .pressed_at
                .take()
                .map(|at| at.elapsed().as_millis())
                .unwrap_or(0);
            ButtonTransition::Released {
                duration_ms: held_ms,
                long: Duration::from_millis(held_ms as u64) >= self.long_press,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_and_long_press() {
        let mut btn = VirtualButton::new(PlayerAction::Attack, Duration::from_millis(500));
        assert_eq!(btn.update(false), ButtonTransition::None);
        assert_eq!(btn.update(true), ButtonTransition::Pressed);
        assert_eq!(btn.update(true), ButtonTransition::None);
        // simulate a long hold by rewinding the timestamp
        let at = btn.pressed_at.unwrap() - Duration::from_millis(700);
        btn.pressed_at = Some(at);
        match btn.update(false) {
            ButtonTransition::Released { duration_ms, long } => {
                assert!(duration_ms >= 700 || long, "duration recorded: {duration_ms}");
                assert!(long, "700ms >= 500ms threshold");
            }
            other => panic!("expected Released, got {other:?}"),
        }
    }

    #[test]
    fn short_press_is_not_long() {
        let mut btn = VirtualButton::new(PlayerAction::Interact, Duration::from_millis(500));
        btn.update(true);
        btn.pressed_at = Some(Instant::now());
        match btn.update(false) {
            ButtonTransition::Released { long, .. } => assert!(!long),
            other => panic!("expected Released, got {other:?}"),
        }
    }
}
