//! Virtual joystick: dead zone, clamping, normalization.

/// A virtual movement joystick.
///
/// Coordinates are *normalized screen offsets* (fractions of the joystick
/// radius area), so the same profile works at every resolution. The output
/// vector is clamped to the unit circle and dead-zoned.
#[derive(Debug, Clone, PartialEq)]
pub struct VirtualJoystick {
    /// Fraction of the radius below which input is ignored (0.0..=0.5).
    pub deadzone: f32,
}

impl Default for VirtualJoystick {
    fn default() -> Self {
        VirtualJoystick { deadzone: 0.15 }
    }
}

impl VirtualJoystick {
    pub fn new(deadzone: f32) -> Self {
        VirtualJoystick {
            deadzone: deadzone.clamp(0.0, 0.5),
        }
    }

    /// Convert a raw offset (in radius units) into the unit vector the
    /// engine consumes. Values inside the dead zone yield `(0.0, 0.0)`;
    /// magnitudes above 1 are clamped to the unit circle; between the dead
    /// zone edge and the rim the magnitude ramps linearly from 0 to 1.
    pub fn vector(&self, dx: f32, dy: f32) -> (f32, f32) {
        let len = (dx * dx + dy * dy).sqrt();
        if len <= self.deadzone || len == 0.0 {
            return (0.0, 0.0);
        }
        let clamped = len.min(1.0);
        let effective = (clamped - self.deadzone) / (1.0 - self.deadzone).max(1e-6);
        let (nx, ny) = (dx / len, dy / len);
        (nx * effective, ny * effective)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadzone_zeroes_small_input() {
        let stick = VirtualJoystick::new(0.2);
        assert_eq!(stick.vector(0.1, 0.0), (0.0, 0.0));
        assert_eq!(stick.vector(0.0, 0.19), (0.0, 0.0));
    }

    #[test]
    fn full_deflection_is_unit_length() {
        let stick = VirtualJoystick::default();
        let (x, y) = stick.vector(1.0, 0.0);
        assert!((x * x + y * y - 1.0).abs() < 1e-5);
        let (x, y) = stick.vector(0.7071, 0.7071);
        assert!((x * x + y * y - 1.0).abs() < 1e-3, "diagonal clamped to rim");
    }

    #[test]
    fn beyond_rim_is_clamped() {
        let stick = VirtualJoystick::default();
        let (x, y) = stick.vector(5.0, 0.0);
        assert!(x.abs() <= 1.0 + 1e-6 && y == 0.0);
    }

    #[test]
    fn deadzone_edge_maps_to_zero_and_mid_is_proportional() {
        let stick = VirtualJoystick::new(0.25);
        let (x, _) = stick.vector(0.26, 0.0);
        // just past the dead zone: a small but nonzero flick
        assert!(x.abs() < 0.02, "just past dead zone ~0, got {x}");
        let (x, _) = stick.vector(0.5, 0.0);
        assert!(x > 0.2 && x < 0.4, "halfway past dead zone maps mid {x}");
    }
}
