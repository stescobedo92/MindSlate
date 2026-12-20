//! Exercise the native callback dispatcher without a display or a user's session.
use super::*;
use warpui::{
    App,
    elements::Empty,
    platform::{WindowStyle, app::AppCallbackDispatcher},
};

struct Probe;

impl Entity for Probe {
    type Event = ();
}

impl View for Probe {
    fn ui_name() -> &'static str {
        "WindowCloseProbe"
    }

    fn render(&self, _: &AppContext) -> Box<dyn Element> {
        Empty::new().finish()
    }
}

impl TypedActionView for Probe {
    type Action = ();
}

#[test]
fn approved_close_releases_only_the_requested_window() {
    App::test((), |mut app| async move {
        let (first, _first_view) = app.add_window(WindowStyle::NotStealFocus, |_| Probe);
        let (second, _second_view) = app.add_window(WindowStyle::NotStealFocus, |_| Probe);
        let mut events = AppCallbackDispatcher::new(app_callbacks(), app.clone());

        assert!(matches!(
            events.should_close_window(first),
            ApproveTerminateResult::Terminate
        ));
        events.window_will_close(first);
        assert_eq!(app.window_ids(), vec![second]);

        events.window_will_close(second);
        assert!(app.window_ids().is_empty());
    });
}
