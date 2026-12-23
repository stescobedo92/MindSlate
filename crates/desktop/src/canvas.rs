//! A viewport-sized WarpUI element. Only visible lines are laid out. Pointer
//! targets and drawing share the same coordinates on every resize.
use super::{
    app::Workbench,
    commands::{Cmd, shortcut},
};
use pathfinder_color::ColorU;
use pathfinder_geometry::{
    rect::RectF,
    vector::{Vector2F, vec2f},
};
use std::{cell::RefCell, rc::Rc};
use warpui::{
    ClipBounds, Element, elements::*, event::DispatchedEvent, fonts::FamilyId, keymap::Keystroke,
    scene::Radius,
};

mod wheel;
pub use wheel::Wheel;

#[derive(Debug, Clone)]
pub enum Action {
    Disabled,
    Quit,
    Maximize,
    Minimize,
    Run(Cmd),
    Menu(&'static str, f32),
    Context(f32, f32),
    RenameTab(usize),
    Resize(crate::panes::Divider, bool),
    Drag(f32, f32),
    Release,
    Tab(usize),
    Close(usize),
    Key(Keystroke),
    Text(String),
    Drop(Vec<String>),
    Pick(usize),
    Click(f32, f32, bool, u32),
    Scroll(f32, f32, isize),
    Zoom(i8),
    Pan(isize),
    Escape,
    Regex,
    Case,
    SavePattern,
    Search(slate_editor::SearchAction),
    Field(bool),
    SelectRow(usize),
    Accept(usize),
    Cell(usize, usize),
    Jump(usize),
    Hunk(isize),
    Merge(bool),
    Exclude,
    Apply,
    File(isize),
    ToggleServer(usize),
    Git(crate::source_control::Control),
    TerminalFocus,
    TerminalTab(usize),
    Stop(usize),
    TerminalLine(String),
    Task(usize),
    Side(std::path::PathBuf, bool),
    Dismiss,
    Hover(Option<usize>),
}
pub fn rgb(c: u32) -> ColorU {
    ColorU::new((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}
pub struct Fonts {
    pub ui: FamilyId,
    pub mono: FamilyId,
    pub terminal: FamilyId,
    pub terminal_advance: f32,
    pub nerd: bool,
    pub bold: FamilyId,
    pub advance: f32,
}
struct Item {
    offset: Vector2F,
    size: Vector2F,
    element: Box<dyn Element>,
    layer: usize,
}
#[derive(Default)]
pub struct Canvas {
    items: Vec<Item>,
    targets: Vec<(RectF, Action)>,
    layer: usize,
    pub hover: Option<usize>,
    pub tooltip: Option<([f32; 4], &'static str)>,
}
impl Canvas {
    pub fn icon(&mut self, x: f32, y: f32, side: f32, path: &'static str, color: u32) {
        self.put(x, y, side, side, Icon::new(path, rgb(color)).finish());
    }
    pub fn logo(&mut self, x: f32, y: f32, side: f32) {
        use warpui::assets::asset_cache::AssetSource;
        self.put(
            x,
            y,
            side,
            side,
            Image::new(
                AssetSource::Bundled {
                    path: "mindslate.svg",
                },
                CacheOption::BySize,
            )
            .finish(),
        );
    }
    pub fn next(&mut self) {
        self.layer += 1
    }
    pub fn put(&mut self, x: f32, y: f32, w: f32, h: f32, element: Box<dyn Element>) {
        if w > 0. && h > 0. {
            self.items.push(Item {
                offset: vec2f(x, y),
                size: vec2f(w, h),
                element,
                layer: self.layer,
            })
        }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.put(
            x,
            y,
            w,
            h,
            Rect::new().with_background_color(rgb(c)).finish(),
        );
    }
    pub fn rounded(&mut self, b: [f32; 4], c: u32, r: f32) {
        let [x, y, w, h] = b;
        self.put(
            x,
            y,
            w,
            h,
            Rect::new()
                .with_background_color(rgb(c))
                .with_corner_radius(CornerRadius::with_all(Radius::Pixels(r)))
                .finish(),
        );
    }
    pub fn label(&mut self, at: [f32; 3], s: impl Into<String>, face: FamilyId, px: f32, fg: u32) {
        let [x, y, w] = at;
        self.put(
            x,
            y,
            w,
            px * 1.55,
            Text::new(s.into(), face, px)
                .soft_wrap(false)
                .with_color(rgb(fg))
                .finish(),
        );
    }
    pub fn hit(&mut self, b: [f32; 4], a: Action) -> bool {
        let [x, y, w, h] = b;
        let index = self.targets.len();
        self.targets.push((RectF::new(vec2f(x, y), vec2f(w, h)), a));
        self.hover == Some(index)
    }
    fn target(&self, p: Vector2F) -> Option<usize> {
        self.targets.iter().rposition(|(r, _)| r.contains_point(p))
    }
    pub(crate) fn action_at(&self, point: Vector2F) -> Option<Action> {
        self.target(point).map(|i| self.targets[i].1.clone())
    }
}

pub struct Surface {
    state: Rc<RefCell<Workbench>>,
    canvas: Canvas,
    size: Option<Vector2F>,
    origin: Option<Point>,
}
impl Surface {
    pub fn new(state: Rc<RefCell<Workbench>>) -> Self {
        wheel::install_hook();
        Self {
            state,
            canvas: Canvas::default(),
            size: None,
            origin: None,
        }
    }
}
impl Element for Surface {
    fn layout(&mut self, c: SizeConstraint, ctx: &mut LayoutContext, app: &AppContext) -> Vector2F {
        self.size = Some(c.max);
        self.canvas = Canvas::default();
        self.state
            .borrow_mut()
            .draw(&mut self.canvas, c.max.x(), c.max.y());
        for item in &mut self.canvas.items {
            let size = item.size;
            item.element.layout(
                SizeConstraint {
                    min: vec2f(0., 0.),
                    max: size,
                },
                ctx,
                app,
            );
        }
        c.max
    }
    fn after_layout(&mut self, ctx: &mut AfterLayoutContext, app: &AppContext) {
        for item in &mut self.canvas.items {
            item.element.after_layout(ctx, app)
        }
    }
    fn paint(&mut self, origin: Vector2F, ctx: &mut PaintContext, app: &AppContext) {
        self.origin = Some(Point::from_vec2f(origin, ctx.scene.z_index()));
        let mut layer = 0;
        for item in &mut self.canvas.items {
            if item.layer != layer {
                if layer > 0 {
                    ctx.scene.stop_layer();
                }
                ctx.scene.start_layer(ClipBounds::ActiveLayer);
                layer = item.layer;
            }
            item.element.paint(origin + item.offset, ctx, app)
        }
        if layer > 0 {
            ctx.scene.stop_layer();
        }
    }
    fn size(&self) -> Option<Vector2F> {
        self.size
    }
    fn origin(&self) -> Option<Point> {
        self.origin
    }
    fn dispatch_event(
        &mut self,
        event: &DispatchedEvent,
        ctx: &mut EventContext,
        _: &AppContext,
    ) -> bool {
        let origin = self.origin.map_or_else(|| vec2f(0., 0.), |p| p.xy());
        let action = match event.raw_event() {
            Event::KeyDown {
                keystroke: k,
                is_composing: false,
                ..
            } => {
                if k.alt && k.ctrl && shortcut(k).is_none() {
                    return false;
                }
                if !k.cmd && !k.ctrl && !k.alt && k.key.chars().count() == 1 {
                    return false;
                }
                Action::Key(k.clone())
            }
            Event::TypedCharacters { chars } => Action::Text(chars.clone()),
            Event::DragAndDropFiles { paths, .. } => Action::Drop(paths.clone()),
            Event::LeftMouseDown {
                position,
                modifiers,
                click_count,
                ..
            } => {
                let p = *position - origin;
                let hit = self.canvas.action_at(p).unwrap_or(Action::Click(
                    p.x(),
                    p.y(),
                    modifiers.shift,
                    *click_count,
                ));
                match hit {
                    Action::Tab(i) if *click_count >= 2 => Action::RenameTab(i),
                    Action::Resize(d, _) => Action::Resize(d, *click_count >= 2),
                    other => other,
                }
            }
            Event::RightMouseDown { position, .. } => {
                let p = *position - origin;
                let state = self.state.borrow();
                let m = &state.layout;
                if p.x() < m.x
                    || p.x() >= m.end
                    || p.y() < crate::app::TOP
                    || p.y() >= m.bottom
                    || matches!(state.panel, crate::app::Panel::Diff(_))
                {
                    return false;
                }
                Action::Context(p.x(), p.y())
            }
            Event::LeftMouseUp { .. } => {
                let state = self.state.borrow();
                if !state.panes.selecting && state.panes.dragging.is_none() {
                    return false;
                }
                Action::Release
            }
            Event::LeftMouseDragged { position, .. } => {
                let p = *position - origin;
                Action::Drag(p.x(), p.y())
            }
            Event::MouseMoved {
                position,
                is_synthetic: false,
                ..
            } => {
                let i = self.canvas.target(*position - origin);
                if i == self.canvas.hover {
                    return false;
                }
                Action::Hover(i)
            }
            Event::ScrollWheel {
                position,
                delta,
                precise,
                modifiers,
            } => {
                let Some(action) = self.state.borrow_mut().wheel.action(
                    *position - origin,
                    delta.y(),
                    *precise,
                    wheel::control_pressed(modifiers.ctrl),
                ) else {
                    return false;
                };
                action
            }
            _ => return false,
        };
        ctx.dispatch_typed_action(action);
        true
    }
}
