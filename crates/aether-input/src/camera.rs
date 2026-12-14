//! Camera look filter: sensitivity and inversion applied to drag deltas.

/// Converts raw drag deltas into engine look deltas.
///
/// Frontends report deltas in *normalized* units (fraction of screen width
/// per event). The filter applies sensitivity and optional Y inversion;
/// defaults mirror the mobile-first defaults of MTS-001 section 9 (smooth,
/// predictable, not desktop-twitchy).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookFilter {
    /// 1.0 = identity. Valid range 0.1..=2.0 (validated by settings).
    pub sensitivity: f32,
    /// Touch screens: invert Y is unusual but some players want it.
    pub invert_y: bool,
}

impl Default for LookFilter {
    fn default() -> Self {
        LookFilter {
            sensitivity: 1.0,
            invert_y: false,
        }
    }
}

impl LookFilter {
    pub fn new(sensitivity: f32, invert_y: bool) -> Self {
        LookFilter {
            sensitivity: sensitivity.clamp(0.1, 2.0),
            invert_y,
        }
    }

    /// Apply the filter. Screen-space y grows downward, engines usually
    /// expect "look up = positive y", so the sign is flipped once here.
    pub fn delta(&self, dx: f32, dy: f32) -> (f32, f32) {
        let dy = if self.invert_y { dy } else { -dy };
        (dx * self.sensitivity, dy * self.sensitivity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_flips_y_and_keeps_scale() {
        let f = LookFilter::default();
        let (dx, dy) = f.delta(0.5, 0.2);
        assert_eq!(dx, 0.5);
        assert_eq!(dy, -0.2);
    }

    #[test]
    fn invert_y_keeps_screen_orientation() {
        let f = LookFilter::new(1.0, true);
        let (_, dy) = f.delta(0.0, 0.2);
        assert_eq!(dy, 0.2);
    }

    #[test]
    fn sensitivity_scales_and_clamps() {
        let f = LookFilter::new(9.0, false); // clamped to 2.0
        let (dx, _) = f.delta(1.0, 0.0);
        assert_eq!(dx, 2.0);
    }
}
