//! Translate WarpUI's line and logical pixel deltas without changing focus.
use super::{Action, Vector2F};

#[derive(Default)]
pub struct Wheel {
    fraction: f32,
}

impl Wheel {
    pub(super) fn action(
        &mut self,
        point: Vector2F,
        vertical: f32,
        precise: bool,
        ctrl: bool,
    ) -> Option<Action> {
        if !vertical.is_finite() || vertical == 0. {
            return None;
        }
        if !ctrl {
            self.fraction = 0.;
            let lines = if vertical > 0. { -3 } else { 3 };
            return Some(Action::Scroll(point.x(), point.y(), lines));
        }
        // A physical wheel sends lines. A trackpad can send many small
        // pixel deltas for a single gesture, even within one frame.
        const PIXELS_PER_STEP: f32 = 40.;
        let delta = if precise {
            vertical / PIXELS_PER_STEP
        } else {
            vertical
        };
        if self.fraction.signum() != delta.signum() {
            self.fraction = 0.;
        }
        let total = self.fraction + delta;
        self.fraction = total.fract();
        let steps = total as i8;
        (steps != 0).then_some(Action::Zoom(steps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pathfinder_geometry::vector::vec2f;

    #[test]
    fn control_zooms_both_ways_and_plain_wheel_keeps_the_pointer_target() {
        let mut wheel = Wheel::default();
        let p = vec2f(79., 253.);
        for (delta, steps, lines) in [(1., 1, -3), (-1., -1, 3)] {
            assert!(
                matches!(wheel.action(p, delta, false, true), Some(Action::Zoom(n)) if n == steps)
            );
            assert!(
                matches!(wheel.action(p, delta, false, false), Some(Action::Scroll(x, y, l)) if (x, y, l) == (p.x(), p.y(), lines))
            );
        }
        for ctrl in [true, false] {
            assert!(wheel.action(p, 0., false, ctrl).is_none());
        }
    }

    #[test]
    fn fine_motion_accumulates_until_direction_or_modifier_changes() {
        let mut wheel = Wheel::default();
        let p = vec2f(0., 0.);
        assert!(wheel.action(p, 30., true, true).is_none());
        assert!(wheel.action(p, -20., true, true).is_none());
        assert!(matches!(
            wheel.action(p, -20., true, true),
            Some(Action::Zoom(-1))
        ));
        assert!(wheel.action(p, 0.5, false, true).is_none());
        assert!(matches!(
            wheel.action(p, 1., false, false),
            Some(Action::Scroll(..))
        ));
        assert!(wheel.action(p, 0.5, false, true).is_none());
        assert!(matches!(
            wheel.action(p, 0.5, false, true),
            Some(Action::Zoom(1))
        ));
    }
}
