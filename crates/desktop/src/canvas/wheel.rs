//! Translate WarpUI's line and logical pixel deltas without changing focus.
use super::{Action, Vector2F};

#[cfg(windows)]
mod win32 {
    use std::{cell::Cell, ptr::null_mut, time::Instant};
    use windows_sys::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::{SystemServices::MK_CONTROL, Threading::GetCurrentThreadId},
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, GetKeyState, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_RMENU,
            },
            WindowsAndMessaging::{
                CWPSTRUCT, CallNextHookEx, MSG, PM_REMOVE, SetWindowsHookExW, WH_CALLWNDPROC,
                WH_GETMESSAGE, WM_MOUSEWHEEL,
            },
        },
    };

    thread_local! {
        static HOOKED: Cell<bool> = const { Cell::new(false) };
        static WHEEL_CTRL: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
    }

    pub(super) fn record_wheel(message: u32, wparam: WPARAM) {
        if message == WM_MOUSEWHEEL {
            let mk_ctrl = (wparam & (MK_CONTROL as usize)) != 0;
            WHEEL_CTRL.with(|cell| cell.set(Some((Instant::now(), mk_ctrl))));
        }
    }

    unsafe extern "system" fn on_get_message(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && (wparam as u32 & PM_REMOVE) != 0 && lparam != 0 {
            // SAFETY: For WH_GETMESSAGE with code >= 0, lparam points to the dequeued MSG.
            let msg = unsafe { &*(lparam as *const MSG) };
            record_wheel(msg.message, msg.wParam);
        }
        // SAFETY: Passing null HHOOK forwards to the next hook in the current thread's chain.
        unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
    }

    unsafe extern "system" fn on_call_wnd_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 && lparam != 0 {
            // SAFETY: For WH_CALLWNDPROC with code >= 0, lparam points to a CWPSTRUCT.
            let cwp = unsafe { &*(lparam as *const CWPSTRUCT) };
            record_wheel(cwp.message, cwp.wParam);
        }
        // SAFETY: Passing null HHOOK forwards to the next hook in the current thread's chain.
        unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
    }

    pub(super) fn install_hook() {
        HOOKED.with(|hooked| {
            if !hooked.replace(true) {
                // SAFETY: Installing thread-scoped hooks on the current UI thread requires no DLL.
                unsafe {
                    let tid = GetCurrentThreadId();
                    SetWindowsHookExW(WH_GETMESSAGE, Some(on_get_message), null_mut(), tid);
                    SetWindowsHookExW(WH_CALLWNDPROC, Some(on_call_wnd_proc), null_mut(), tid);
                }
            }
        });
    }

    pub(super) fn control_pressed(reported: bool) -> bool {
        install_hook();
        let mk_ctrl = WHEEL_CTRL
            .with(|cell| cell.take())
            .is_some_and(|(at, ctrl)| ctrl && at.elapsed().as_millis() < 200);
        // SAFETY: GetKeyState and GetAsyncKeyState read only virtual-key bitmasks.
        let down = |key: u16| unsafe {
            let vk = i32::from(key);
            GetKeyState(vk) < 0 || GetAsyncKeyState(vk) < 0
        };
        // Preserve AltGr (synthetic Left Ctrl + Right Alt) on international layouts.
        let alt_gr = down(VK_RMENU) && !down(VK_RCONTROL);
        !alt_gr
            && (reported || mk_ctrl || down(VK_RCONTROL) || down(VK_LCONTROL) || down(VK_CONTROL))
    }
}

pub(super) fn install_hook() {
    #[cfg(windows)]
    win32::install_hook();
}

/// Winit drops `MK_CONTROL` from `WM_MOUSEWHEEL` and only queries the focused
/// queue's `GetKeyState`, missing hover-wheel zoom, pre-held `Ctrl`, and
/// synthesized `MK_CONTROL` wheel gestures on Windows.
pub(super) fn control_pressed(reported: bool) -> bool {
    #[cfg(windows)]
    {
        win32::control_pressed(reported)
    }
    #[cfg(not(windows))]
    {
        reported
    }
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
        // A physical wheel sends lines (or high-resolution fractions of 120).
        // A trackpad can send many small pixel deltas within a single gesture.
        const PIXELS_PER_STEP: f32 = 40.;
        const EPSILON: f32 = 1e-4;
        let delta = if precise {
            vertical / PIXELS_PER_STEP
        } else {
            vertical
        };
        if self.fraction != 0. && self.fraction.signum() != delta.signum() {
            self.fraction = 0.;
        }
        let total = self.fraction + delta;
        let steps = (total + total.signum() * EPSILON) as i8;
        if steps == 0 {
            self.fraction = total;
            return None;
        }
        let remainder = total - f32::from(steps);
        self.fraction = if remainder.signum() == total.signum() {
            remainder
        } else {
            0.
        };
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

    #[test]
    fn high_resolution_wheel_fractions_complete_zoom_in_and_out_on_one_detent() {
        let mut wheel = Wheel::default();
        let p = vec2f(120., 300.);
        for subdivisions in [3_usize, 6, 8, 10, 12, 15, 24] {
            let step = (120. / subdivisions as f32) / 120.;
            for _ in 0..subdivisions - 1 {
                assert!(wheel.action(p, step, false, true).is_none());
            }
            assert!(
                matches!(wheel.action(p, step, false, true), Some(Action::Zoom(1))),
                "zoom in failed for 1/{subdivisions} detent"
            );
            for _ in 0..subdivisions - 1 {
                assert!(wheel.action(p, -step, false, true).is_none());
            }
            assert!(
                matches!(wheel.action(p, -step, false, true), Some(Action::Zoom(-1))),
                "zoom out failed for 1/{subdivisions} detent"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn win32_wheel_mk_control_flag_is_consumed_once_per_wheel_message() {
        use windows_sys::Win32::{
            System::SystemServices::MK_CONTROL, UI::WindowsAndMessaging::WM_MOUSEWHEEL,
        };
        win32::record_wheel(WM_MOUSEWHEEL, (120usize << 16) | (MK_CONTROL as usize));
        assert!(control_pressed(false));
        // A subsequent plain wheel event without MK_CONTROL must not reuse the consumed flag.
        win32::record_wheel(WM_MOUSEWHEEL, 120usize << 16);
        assert!(control_pressed(true));
    }
}
