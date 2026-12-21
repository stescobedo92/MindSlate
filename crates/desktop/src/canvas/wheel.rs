//! Translate WarpUI's line and logical pixel deltas without changing focus.
use super::{Action, Vector2F};

/// Some Windows keyboards report a side-specific Control key before the
/// generic modifier changes. Read the UI thread's state for this wheel event.
pub(super) fn control_pressed(reported: bool) -> bool {
    #[cfg(windows)]
    if !reported {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetKeyState, VK_LCONTROL, VK_RCONTROL, VK_RMENU,
        };
        // SAFETY: GetKeyState takes only a virtual key code. A negative
        // value means the key was down when this input message was read.
        let down = |key: u16| unsafe { GetKeyState(i32::from(key)) < 0 };
        // Preserve AltGr on international keyboard layouts.
        return down(VK_RCONTROL) || (down(VK_LCONTROL) && !down(VK_RMENU));
    }
    reported
}

#[derive(Default)]
pub struct Wheel {
    fraction: f32,
    pub anchor: Option<f32>,
}

impl Wheel {
    /// Keep the row beneath the pointer in place even when the caret
    /// is outside the scrolled viewport.
    pub fn anchored_top(top: usize, distance: f32, old_step: f32, step: f32) -> usize {
        let before = (distance / old_step.max(1.)) as usize;
        let after = (distance / step.max(1.)) as usize;
        top.saturating_add(before).saturating_sub(after)
    }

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
        if steps == 0 {
            return None;
        }
        self.anchor = Some(point.y());
        Some(Action::Zoom(steps))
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
    fn zoom_preserves_the_row_under_the_pointer_and_clamps_at_the_top() {
        assert_eq!(Wheel::anchored_top(120, 240., 24., 30.), 122);
        assert_eq!(Wheel::anchored_top(122, 240., 30., 24.), 120);
        assert_eq!(Wheel::anchored_top(0, 200., 30., 18.), 0);
        assert_eq!(Wheel::anchored_top(32, 0., 31., 24.), 32);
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
