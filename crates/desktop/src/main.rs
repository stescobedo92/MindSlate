#![cfg_attr(windows, windows_subsystem = "windows")]
//! Native window host. WarpUI owns event delivery, shaping and GPU drawing.
mod app;
mod canvas;
mod commands;
mod completion;
mod icons;
mod languages;
#[cfg(test)]
mod lifecycle_tests;
mod panes;
mod render;
mod run;
mod source_control;
mod terminals;
mod themes;
mod tools;
use anyhow::{Result, bail};
use app::Workbench;
use canvas::{Action, Surface};
use pathfinder_geometry::vector::vec2f;
use std::{borrow::Cow, cell::RefCell, rc::Rc, time::Duration};
use warpui::platform::app::ApproveTerminateResult;
use warpui::{
    AppContext, AssetProvider, Element, Entity, TypedActionView, View, ViewContext, platform,
};

struct Assets;
impl AssetProvider for Assets {
    fn get(&self, path: &str) -> Result<Cow<'_, [u8]>> {
        match path {
            "mindslate.svg" => Ok(Cow::Borrowed(include_bytes!("../assets/mindslate.svg"))),
            _ => {
                if let Some(bytes) = icons::get(path) {
                    Ok(Cow::Borrowed(bytes))
                } else {
                    bail!("Unknown asset {path}")
                }
            }
        }
    }
}
struct Editor(Rc<RefCell<Workbench>>);
impl Entity for Editor {
    type Event = ();
}
impl View for Editor {
    fn ui_name() -> &'static str {
        "MindSlate"
    }
    fn render(&self, _: &AppContext) -> Box<dyn Element> {
        Surface::new(self.0.clone()).finish()
    }
}
impl TypedActionView for Editor {
    type Action = Action;
    fn handle_action(&mut self, action: &Action, ctx: &mut ViewContext<Self>) {
        match action {
            Action::Minimize => ctx.minimize_window(),
            Action::Maximize => ctx.toggle_maximized_window(),
            Action::Quit => ctx.close_window(),
            _ => {
                let mut app = self.0.borrow_mut();
                if let Err(e) = app.handle(action.clone()) {
                    app.report(format!("{e:#}"))
                }
                ctx.notify();
            }
        }
    }
}

fn poll(ctx: &mut ViewContext<Editor>) {
    ctx.spawn(
        futures_timer::Delay::new(Duration::from_millis(70)),
        |editor, _, ctx| {
            if editor.0.borrow_mut().tick() {
                ctx.notify();
            }
            poll(ctx);
        },
    );
}
fn approve(app: &AppContext, id: warpui::WindowId) -> ApproveTerminateResult {
    if let Some(view) = app.root_view::<Editor>(id) {
        return view.read(app, |editor, _| {
            let mut state = editor.0.borrow_mut();
            if state.can_close() {
                state.persist();
                ApproveTerminateResult::Terminate
            } else {
                ApproveTerminateResult::Cancel
            }
        });
    }
    ApproveTerminateResult::Terminate
}

fn app_callbacks() -> platform::AppCallbacks {
    platform::AppCallbacks {
        on_should_close_window: Some(Box::new(|id, app| approve(app, id))),
        // WarpUI removes the native window and releases its views only when
        // this callback is registered. It runs after the close was approved.
        on_window_will_close: Some(Box::new(|_, app| {
            if app.window_ids().next().is_none() {
                app.terminate_app(platform::TerminationMode::Cancellable, None);
            }
        })),
        on_should_terminate_app: Some(Box::new(|_, app| {
            for id in app.window_ids() {
                if matches!(approve(app, id), ApproveTerminateResult::Cancel) {
                    return ApproveTerminateResult::Cancel;
                }
            }
            ApproveTerminateResult::Terminate
        })),
        ..Default::default()
    }
}

fn main() -> Result<()> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("MindSlate {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    platform::AppBuilder::new(app_callbacks(), Box::new(Assets), None).run(|app| {
        app.add_window(
            warpui::AddWindowOptions {
                title: Some("MindSlate".into()),
                window_bounds: platform::WindowBounds::ExactSize(vec2f(1190., 760.)),
                ..Default::default()
            },
            |ctx| {
                ctx.focus_self();
                let state = Workbench::new(ctx);
                poll(ctx);
                Editor(Rc::new(RefCell::new(state)))
            },
        );
    })
}
