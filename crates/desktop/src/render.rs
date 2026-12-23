//! Desktop chrome and editor viewport composed from native WarpUI elements.
mod completion;
mod explorer;
mod find;
mod git;
mod languages;
mod panels;
mod popup;
pub(crate) mod syntax;
mod terminal;
#[cfg(test)]
mod tests;
use crate::{
    app::*,
    canvas::{Action, Canvas, rgb},
    commands::Cmd,
};
use slate_editor::ColorScheme;
use unicode_width::UnicodeWidthStr;
use warpui::{Element, elements::Text};

#[derive(Clone, Copy)]
struct Colors {
    bg: u32,
    chrome: u32,
    bar: u32,
    edge: u32,
    fg: u32,
    soft: u32,
    quiet: u32,
    accent: u32,
    tint: u32,
    selection: u32,
    highlight: u32,
    red: u32,
    minus: u32,
    plus: u32,
    orange: u32,
    blue: u32,
}
impl Colors {
    fn themed(scheme: ColorScheme, light: bool) -> Self {
        let base = Self::get(light);
        use ColorScheme::*;
        match (scheme, light) {
            (MindSlate, _) => base,
            (Darcula, false) => Self {
                bg: 0x2b2b2b,
                fg: 0xa9b7c6,
                highlight: 0x323232,
                selection: 0x214283,
                chrome: 0x3c3f41,
                bar: 0x353739,
                edge: 0x515658,
                accent: 0x90c7ff,
                tint: 0x365880,
                ..base
            },
            (Darcula, true) => Self {
                fg: 0x080808,
                highlight: 0xfffae3,
                selection: 0xa6d2ff,
                accent: 0x235bba,
                tint: 0xddeaff,
                ..base
            },
            (VsCode, false) => Self {
                bg: 0x1e1e1e,
                fg: 0xd4d4d4,
                highlight: 0x282828,
                selection: 0x264f78,
                chrome: 0x252526,
                bar: 0x2d2d2d,
                edge: 0x404040,
                accent: 0x75beff,
                tint: 0x163c5c,
                ..base
            },
            (VsCode, true) => Self {
                fg: 0x000000,
                selection: 0xadd6ff,
                highlight: 0xf5f5f5,
                chrome: 0xf3f3f3,
                bar: 0xececec,
                accent: 0x005fb8,
                tint: 0xdcecff,
                ..base
            },
            (VisualStudio, false) => Self {
                bg: 0x1e1e1e,
                fg: 0xdcdcdc,
                highlight: 0x292931,
                selection: 0x304b66,
                chrome: 0x2d2d30,
                bar: 0x252526,
                edge: 0x45454c,
                accent: 0xc9b1ff,
                tint: 0x473c67,
                ..base
            },
            (VisualStudio, true) => Self {
                fg: 0x000000,
                selection: 0xadd6ff,
                highlight: 0xf5f5f9,
                chrome: 0xf5f5fa,
                bar: 0xe9e9f2,
                accent: 0x614197,
                tint: 0xe9e1fb,
                ..base
            },
        }
    }
    fn get(light: bool) -> Self {
        if light {
            Self {
                bg: 0xffffff,
                chrome: 0xf2f5f8,
                bar: 0xe7edf1,
                edge: 0xd3dce4,
                fg: 0x213241,
                soft: 0x44586a,
                quiet: 0x637686,
                accent: 0x047962,
                tint: 0xd1eee6,
                selection: 0xb6d9f8,
                highlight: 0xf1f6fa,
                red: 0xb32948,
                minus: 0xffe0e2,
                plus: 0xd9f6e7,
                orange: 0xa45b12,
                blue: 0x315aad,
            }
        } else {
            Self {
                bg: 0x12171f,
                chrome: 0x181f29,
                bar: 0x1e2733,
                edge: 0x2b3542,
                fg: 0xe6edf5,
                soft: 0xb6c3d3,
                quiet: 0x8999ad,
                accent: 0x5ce1bb,
                tint: 0x1d403f,
                selection: 0x304d65,
                highlight: 0x1c2632,
                red: 0xff8895,
                minus: 0x412832,
                plus: 0x17382f,
                orange: 0xffbf78,
                blue: 0x89b8ff,
            }
        }
    }
}

use crate::{icons as ico, panes::Divider};
fn path_icon(path: &std::path::Path, p: Colors) -> (&'static str, u32) {
    if path
        .file_name()
        .is_some_and(|file| file.eq_ignore_ascii_case(std::ffi::OsStr::new("CMakeLists.txt")))
    {
        return (ico::PROJECT, p.accent);
    }
    let suffix = path
        .extension()
        .or_else(|| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    file_icon(suffix.trim_start_matches('.'), p)
}
fn file_icon(ext: &str, p: Colors) -> (&'static str, u32) {
    if let Some(s) = slate_services::lsp::for_extension(ext) {
        match s.id {
            "csharp" => {
                return (
                    ico::CSHARP,
                    if p.bg == 0xffffff { 0x7736b6 } else { 0xc198ff },
                );
            }
            "python" => return (ico::PYTHON, p.blue),
            "javascript" => return (ico::JAVASCRIPT, p.orange),
            "typescript" => return (ico::TYPESCRIPT, p.blue),
            "json" => return (ico::JSON, p.orange),
            "cpp" => {
                let header = matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "hh" | "hpp" | "hxx" | "h++" | "ipp" | "tpp" | "inl"
                );
                return (ico::CPP, if header { p.accent } else { p.blue });
            }
            "c" => {
                return (
                    ico::C_LANG,
                    if ext.eq_ignore_ascii_case("h") {
                        p.accent
                    } else {
                        p.blue
                    },
                );
            }
            "php" => return (ico::CODE, p.blue),
            _ => {}
        }
    }
    match ext.to_ascii_lowercase().as_str() {
        "sln" | "slnx" => (
            ico::SOLUTION,
            if p.bg == 0xffffff { 0x7736b6 } else { 0xc198ff },
        ),
        "csproj" | "vbproj" | "fsproj" | "vcxproj" | "props" | "targets" | "gradle" | "mod"
        | "lock" | "cmake" => (ico::PROJECT, p.accent),
        "gitignore" | "gitattributes" | "gitmodules" => (ico::BRANCH, p.orange),
        "rs" => (ico::RUST, p.orange),
        "go" => (ico::GO, p.blue),
        "json" | "jsonl" => (ico::JSON, p.orange),
        "md" | "mdx" => (ico::MARKDOWN, p.blue),
        "csv" | "tsv" => (ico::TABLE, p.accent),
        "toml" | "yaml" | "yml" | "ini" => (ico::CONFIG, p.red),
        "sql" => (ico::DATABASE, p.orange),
        "xml" | "html" | "css" | "svg" => (ico::CODE, p.red),
        "java" | "kt" | "swift" | "dart" | "fs" | "vb" => (ico::CODE, p.blue),
        "vue" | "svelte" | "razor" | "cshtml" => (ico::CODE, p.accent),
        "sh" | "ps1" | "bat" => (ico::TERMINAL, p.accent),
        _ => (ico::FILE, p.soft),
    }
}
impl Workbench {
    fn button(&self, c: &mut Canvas, b: [f32; 4], name: &str, a: Action, active: bool) {
        self.control(c, b, name, None, a, active)
    }
    fn icon_button(&self, c: &mut Canvas, b: [f32; 4], icon: &'static str, a: Action) {
        self.control(c, b, "", Some(icon), a, false)
    }
    fn control(
        &self,
        c: &mut Canvas,
        b: [f32; 4],
        name: &str,
        icon: Option<&'static str>,
        a: Action,
        active: bool,
    ) {
        let p = Colors::themed(self.session.scheme, self.session.light);
        let [x, y, w, h] = b;
        let hover = c.hit(b, a);
        if active || hover {
            c.rounded(b, if active { p.tint } else { p.edge }, 5.)
        }
        let fg = if active {
            p.accent
        } else if hover {
            p.fg
        } else {
            p.soft
        };
        let offset = if let Some(icon) = icon {
            let left = if name.is_empty() { (w - 16.) / 2. } else { 8. };
            c.icon(x + left, y + (h - 16.) / 2., 16., icon, fg);
            29.
        } else {
            9.
        };
        if !name.is_empty() {
            c.label(
                [x + offset, y + (h - 18.) / 2., w - offset - 2.],
                name,
                self.fonts.ui,
                13.,
                fg,
            )
        }
    }
    fn divider(&self, c: &mut Canvas, p: Colors, line: [f32; 4], id: Divider) {
        let [x, y, w, h] = line;
        let area = if h > w {
            [x - 4., y, 9., h]
        } else {
            [x, y - 4., w, 9.]
        };
        let hot = c.hit(area, Action::Resize(id, false)) || self.panes.dragging == Some(id);
        let thick = if hot { 3. } else { 1. };
        c.rect(
            x,
            y,
            if h > w { thick } else { w },
            if w > h { thick } else { h },
            if hot { p.accent } else { p.edge },
        );
        if !hot {
            if h > w {
                c.rounded([x - 1., y + h * 0.5 - 15., 3., 30.], p.quiet, 1.5);
            } else {
                c.rounded([x + w * 0.5 - 15., y - 1., 30., 3.], p.quiet, 1.5);
            }
        }
    }
    pub fn draw(&mut self, c: &mut Canvas, w: f32, h: f32) {
        let p = Colors::themed(self.session.scheme, self.session.light);
        let search = self
            .prompt
            .as_ref()
            .filter(|p| p.local())
            .map(Prompt::double);
        let editor_top = TOP + search.map_or(0., |double| if double { 90. } else { 50. });
        let mut inspect = search.is_none() && !matches!(self.panel, Panel::None | Panel::Diff(_));
        let mut bounds = self
            .panes
            .bounds(w, h, self.sidebar, inspect, self.show_term);
        if self.panel.git_review() && search.is_none() && !self.source.hide_in_review {
            inspect = self.panes.fit_review(&mut bounds, w);
        }
        if search.is_some() {
            if w - bounds.left < 546. {
                bounds.left = 0.;
            }
            bounds.bottom = bounds.bottom.max((editor_top + 60.).min(h - 28.));
        }
        let (x, end, bottom) = (bounds.left, bounds.right, bounds.bottom);
        let font = self.session.font_size as f32;
        let step = (font * 1.58).ceil();
        let cell = font * self.fonts.advance;
        let old_step = self.layout.step;
        let resized = old_step != step
            || self.layout.editor_top != editor_top
            || self.layout.width != w
            || self.layout.height != h
            || self.layout.end != end
            || self.layout.x != x
            || self.layout.bottom != bottom;
        self.layout = Layout {
            editor_top,
            width: w,
            height: h,
            end,
            bottom,
            split: bounds.split,
            x,
            cell,
            step,
            rows: (((bottom - editor_top) / step) as usize).max(1),
            cols: (((end - x - 78.) / cell) as usize).max(2),
        };
        if let Some(y) = self.wheel.anchor.take() {
            use crate::canvas::Wheel;
            if matches!(self.panel, Panel::Diff(_)) {
                self.panel_top = Wheel::anchored_top(self.panel_top, y - TOP - 70., old_step, step);
            } else if old_step != step {
                let top =
                    Wheel::anchored_top(self.doc().top, y.min(bottom) - editor_top, old_step, step);
                self.doc_mut().top = top.min(self.doc().lines().saturating_sub(self.layout.rows));
            }
        } else if resized {
            self.reveal();
        }
        c.hover = self.hover;
        c.rect(0., 0., w, h, p.bg);
        self.chrome(c, p);
        if x > 0. {
            self.sidebar_view(c, p, bottom)
        }
        if let Panel::Diff(diff) = &self.panel
            && search.is_none()
        {
            let rows = ((bottom - TOP - 70.) / step) as usize;
            self.panel_top = self
                .panel_top
                .min(diff.alignment.rows.saturating_sub(rows.max(1)));
            if self.panel.git_review() {
                self.syntax.review(
                    diff,
                    self.panel_top,
                    [rows, self.layout.cols + 8],
                    (self.session.scheme, self.session.light),
                    p.fg,
                );
            }
            self.diff_view(c, p, diff, bottom)
        } else {
            self.editor_view(c, p, end, bottom);
        }
        if inspect {
            self.panel_view(c, p, end, bottom)
        }
        if self.show_term {
            self.terminal_view(c, p, bottom)
        }
        c.next();
        if x > 0. {
            self.divider(c, p, [x - 1., 81., 1., bottom - 81.], Divider::Explorer);
        }
        if inspect {
            self.divider(c, p, [end, TOP, 1., bottom - TOP], Divider::Inspector);
        }
        if matches!(self.panel, Panel::Diff(_)) && search.is_none() {
            self.divider(
                c,
                p,
                [bounds.split, TOP + 34., 1., bottom - TOP - 34.],
                Divider::Compare,
            );
        }
        if self.show_term {
            self.divider(c, p, [0., bottom, w, 1.], Divider::Terminal);
        }
        self.footer(c, p);
        self.suggestions(c, p);
        if let Some(([x, y, width, height], label)) = c.tooltip
            && self.prompt.is_none()
        {
            let size = (label.width() as f32 * 7.3 + 18.).min(w - 8.);
            let left = (x + (width - size) * 0.5).min(w - size - 4.).max(4.);
            let top = if y + height + 37. < h {
                y + height + 4.
            } else {
                y - 32.
            };
            c.next();
            c.rounded([left - 1., top - 1., size + 2., 29.], p.quiet, 5.);
            c.rounded([left, top, size, 27.], p.bg, 4.);
            c.label(
                [left + 9., top + 5., size - 13.],
                label,
                self.fonts.ui,
                12.,
                p.fg,
            );
        }
        if let Some((message, _)) = &self.notice
            && self.prompt.is_none()
        {
            let size = (message.chars().count() as f32 * 7.6 + 38.)
                .clamp(200., 620.)
                .min(w - 28.);
            c.next();
            c.rounded([w - size - 14., h - 80., size, 39.], p.edge, 7.);
            c.rect(w - size - 14., h - 75., 3., 29., p.accent);
            c.label(
                [w - size, h - 70., size - 22.],
                message.lines().next().unwrap_or_default(),
                self.fonts.ui,
                13.,
                p.fg,
            );
        }
        if let Some(prompt) = &self.prompt {
            self.popup(c, p, prompt);
        }
        if !cfg!(target_os = "macos") {
            self.window_controls(c);
        }
    }

    // Hit testing visits the last controls first. Keep the title bar buttons
    // above modal backdrops and extend Close to the maximized window's corner.
    fn window_controls(&self, c: &mut Canvas) {
        const WIDTH: f32 = 38.;
        c.next();
        for (i, (icon, action)) in [
            (ico::CLOSE, Action::Quit),
            (ico::MAXIMIZE, Action::Maximize),
            (ico::MINIMIZE, Action::Minimize),
        ]
        .into_iter()
        .enumerate()
        {
            let x = self.layout.width - WIDTH * (i + 1) as f32;
            self.icon_button(c, [x, 0., WIDTH, 41.], icon, action);
        }
    }

    fn chrome(&self, c: &mut Canvas, p: Colors) {
        use Cmd::*;
        let w = self.layout.width;
        c.rect(0., 0., w, 41., p.chrome);
        let start = if cfg!(target_os = "macos") { 82. } else { 14. };
        c.logo(start, 6., 29.);
        c.label(
            [start + 34., 10., 92.],
            "MindSlate",
            self.fonts.bold,
            15.,
            p.fg,
        );
        let mut x = start + 125.;
        for (title, width) in [
            ("File", 39.),
            ("Edit", 41.),
            ("Search", 58.),
            ("View", 48.),
            ("Data", 45.),
            ("Notes", 53.),
            ("Git", 36.),
            ("Code", 49.),
            ("Run", 42.),
        ] {
            if x + width > w - 136. {
                break;
            }
            self.button(
                c,
                [x, 6., width, 29.],
                title,
                Action::Menu(title, x),
                matches!(&self.prompt,Some(pr) if pr.mode==Mode::Menu(title)),
            );
            x += width + 1.;
        }
        if x < w - 365. {
            let size = (w - x - 155.).min(302.);
            self.button(
                c,
                [w - size - 148., 7., size, 27.],
                ">   Commands         Ctrl + Shift + P",
                Action::Run(Palette),
                false,
            );
        }
        c.rect(0., 41., w, 1., p.edge);
        c.rect(0., 42., w, 38., p.chrome);
        x = 9.;
        for (name, cmd, width, icon) in [
            ("New", New, 65., ico::NEW),
            ("Open", Open, 69., ico::OPEN),
            ("Save", Save, 63., ico::SAVE),
            ("Undo", Undo, 67., ico::UNDO),
            ("Redo", Redo, 67., ico::REDO),
            ("Find", Find, 61., ico::SEARCH),
            ("Replace", Replace, 82., ico::REPLACE),
            ("Compare", Compare, 89., ico::SPLIT),
            ("Format", Format, 81., ico::FORMAT),
            ("Preview", Markdown, 84., ico::EYE),
        ] {
            if x + width > w - 277. {
                break;
            }
            self.control(
                c,
                [x, 46., width, 29.],
                name,
                Some(icon),
                Action::Run(cmd),
                self.prompt
                    .as_ref()
                    .is_some_and(|p| p.local() && p.mode == Mode::Command(cmd)),
            );
            x += width;
            if matches!(cmd, Save | Redo | Compare) {
                c.rect(x + 4., 51., 1., 19., p.edge);
                x += 10.;
            }
        }
        let run = [w - 250., 46., 66., 28.];
        if let Some(reason) = self.run_disabled() {
            if c.hit(run, Action::Disabled) {
                c.tooltip = Some((run, reason));
            }
            c.icon(run[0] + 8., 52., 16., ico::PLAY, p.quiet);
            c.label([run[0] + 29., 51., 35.], "Run", self.fonts.ui, 13., p.quiet);
        } else {
            self.control(c, run, "Run", Some(ico::PLAY), Action::Run(RunFile), true);
        }
        self.control(
            c,
            [w - 177., 46., 94., 28.],
            "Terminal",
            Some(ico::TERMINAL),
            Action::Run(Shell),
            self.show_term,
        );
        let (label, icon) = if self.session.light {
            ("Dark", ico::MOON)
        } else {
            ("Light", ico::SUN)
        };
        self.control(
            c,
            [w - 79., 46., 73., 28.],
            label,
            Some(icon),
            Action::Run(Theme),
            false,
        );
        c.rect(0., 80., w, 39., p.bar);
        c.rect(0., 80., w, 1., p.edge);
        c.rect(0., 118., w, 1., p.edge);
        x = self.layout.x;
        let capacity = (((w - x - 40.) / 152.) as usize).max(1);
        let first = (self.active + 1).saturating_sub(capacity);
        for (i, d) in self.docs.iter().enumerate().skip(first).take(capacity) {
            let active = i == self.active;
            let hover = c.hit([x, 81., 151., 37.], Action::Tab(i));
            c.rect(
                x,
                81.,
                151.,
                if active { 38. } else { 37. },
                if active {
                    p.bg
                } else if hover {
                    p.edge
                } else {
                    p.chrome
                },
            );
            if active {
                c.rect(x, 81., 151., 2., p.accent)
            }
            let (icon, color) = path_icon(
                d.path
                    .as_deref()
                    .unwrap_or_else(|| std::path::Path::new(d.title())),
                p,
            );
            c.icon(x + 10., 91., 17., icon, color);
            c.label(
                [x + 34., 90., 91.],
                d.title(),
                self.fonts.ui,
                13.,
                if active { p.fg } else { p.soft },
            );
            if d.dirty() {
                let hover = c.hit([x + 121., 86., 28., 26.], Action::Close(i));
                if hover {
                    c.icon(x + 127., 91., 16., ico::CLOSE, p.fg);
                } else {
                    c.rounded([x + 131., 95., 8., 8.], p.accent, 4.);
                }
            } else {
                self.icon_button(c, [x + 121., 86., 28., 26.], ico::CLOSE, Action::Close(i));
            }
            x += 152.;
        }
        self.icon_button(c, [x + 3., 86., 31., 27.], ico::PLUS, Action::Run(New));
    }
    fn footer(&self, c: &mut Canvas, p: Colors) {
        let w = self.layout.width;
        let y = self.layout.height - 28.;
        c.next();
        c.rect(0., y, w, 28., p.bar);
        c.rect(0., y, w, 1., p.edge);
        let d = self.doc();
        let server = self.lsp_label();
        let encoding = match d.encoding() {
            slate_editor::Encoding::Utf8 => "UTF-8",
            slate_editor::Encoding::Utf8Bom => "UTF-8 BOM",
            slate_editor::Encoding::Utf16Le => "UTF-16 LE",
            slate_editor::Encoding::Utf16Be => "UTF-16 BE",
        };
        let mut x = w;
        for (label, width, cmd, min_width) in [
            (
                slate_services::lsp::for_extension(&d.extension())
                    .map_or_else(|| d.extension().to_uppercase(), |s| s.name.into()),
                91.,
                Cmd::ServerSetup,
                500.,
            ),
            (encoding.into(), 92., Cmd::Encoding, 820.),
            (
                if d.crlf() { "CRLF" } else { "LF" }.into(),
                57.,
                Cmd::Eol,
                820.,
            ),
            (
                format!("Ln {}, Col {}", d.row() + 1, d.column() + 1),
                132.,
                Cmd::Goto,
                640.,
            ),
            (server, 159., Cmd::ServerSetup, 0.),
        ] {
            if w < min_width || x < width {
                continue;
            }
            x -= width;
            c.label([x, y + 6., width - 4.], label, self.fonts.ui, 12., p.soft);
            c.hit([x, y, width, 27.], Action::Run(cmd));
        }
        if x >= 370. {
            x -= 58.;
            let zoom = [x, y, 54., 27.];
            if c.hit(zoom, Action::Run(Cmd::ResetZoom)) {
                c.rounded(zoom, p.tint, 3.);
                c.tooltip = Some((zoom, "Ctrl + wheel to zoom · Click to reset"));
            }
            let percent = (f32::from(self.session.font_size) * 100.
                / f32::from(slate_editor::Session::DEFAULT_FONT_SIZE))
            .round();
            c.label(
                [x + 9., y + 6., 44.],
                format!("{percent}%"),
                self.fonts.ui,
                12.,
                p.soft,
            );
        }
        self.git_footer(c, p, &mut x, y);
        if x < 48. {
            return;
        }
        c.label(
            [13., y + 6., x - 22.],
            format!("●   {}", self.status),
            self.fonts.ui,
            12.,
            p.accent,
        );
    }
    fn editor_view(&mut self, c: &mut Canvas, p: Colors, end: f32, bottom: f32) {
        let m = &self.layout;
        let d = &self.docs[self.active];
        let x = m.x;
        let px = self.session.font_size as f32;
        let colors = self.syntax.visible(
            d,
            m.rows,
            m.cols,
            (self.session.scheme, self.session.light),
            p.fg,
        );
        let selected = d.selection();
        for row in d.top..(d.top + m.rows).min(d.lines()) {
            let y = m.editor_top + (row - d.top) as f32 * m.step;
            let active = row == d.row();
            if active {
                c.rect(x, y, end - x, m.step, p.highlight)
            }
            let line = d.segment(row, d.left, m.cols);
            let start = d.offset(row, 0);
            let width = |col: usize| {
                line.chars()
                    .take(col.saturating_sub(d.left))
                    .collect::<String>()
                    .replace('\t', "    ")
                    .width() as f32
            };

            let tx = x + 66.;
            let screen = |n: usize| tx + width(n) * m.cell;
            if let Some(prompt) = &self.prompt
                && prompt.local()
            {
                let first = start + d.left;
                let last = first + line.chars().count();
                for hit in prompt.matches.visible(first, last) {
                    let left = screen(hit.start.saturating_sub(start)).max(tx);
                    let right = screen(hit.end.saturating_sub(start)).min(end);
                    c.rect(
                        left,
                        y,
                        (right - left).max(2.),
                        m.step,
                        if *hit == selected { p.accent } else { p.tint },
                    );
                    c.rect(left, y + m.step - 2., (right - left).max(2.), 2., p.orange);
                }
            }
            if !selected.is_empty()
                && selected.end > start
                && selected.start < start.saturating_add(d.left).saturating_add(m.cols)
                && selected.start <= d.offset(row, usize::MAX)
                && selected.end > start + d.left
            {
                let from = screen(selected.start.saturating_sub(start)).max(tx);
                let to = screen(selected.end - start).min(end);
                c.rect(from, y, (to - from).max(2.), m.step, p.selection);
            }
            c.label(
                [x + 12., y + 3., 44.],
                format!("{:>5}", row + 1),
                self.fonts.mono,
                px.min(14.) - 1.,
                if active { p.accent } else { p.quiet },
            );
            if d.bookmarks.contains(&row) {
                c.icon(x + 3., y + 4., 14., ico::BOOKMARK, p.orange)
            }
            if self.language.errors.iter().any(|l| l.row == row) {
                c.rect(x + 4., y + 4., 5., m.step - 8., p.red)
            }
            if let Some(block) = self
                .git_blocks
                .iter()
                .find(|b| b.new.contains(&row) || b.new.is_empty() && b.new.start == row)
            {
                c.rect(
                    x + 55.,
                    y,
                    3.,
                    m.step,
                    if block.new.is_empty() {
                        p.red
                    } else if block.old.is_empty() {
                        p.accent
                    } else {
                        p.blue
                    },
                )
            }
            let text = line.replace('\t', "    ");
            if !text.is_empty() {
                c.put(
                    tx,
                    y + 2.,
                    end - tx - 6.,
                    m.step,
                    Text::new(text, self.fonts.mono, px)
                        .soft_wrap(false)
                        .with_color(rgb(p.fg))
                        .with_highlights(colors[row - d.top].clone())
                        .finish(),
                )
            }
            if active && !self.term_focus && d.column() >= d.left {
                c.rect(screen(d.column()), y + 2., 1.6, m.step - 4., p.accent);
            }
        }
        if d.lines() > m.rows {
            let track = bottom - m.editor_top;
            let h = (track * m.rows as f32 / d.lines() as f32).max(16.);
            c.rounded(
                [
                    end - 6.,
                    m.editor_top + (track - h) * d.top as f32 / d.lines() as f32,
                    4.,
                    h,
                ],
                p.edge,
                2.,
            );
        }
        if d.path.is_none() && d.is_empty() && end - x > 490. {
            let start = x + (end - x - 345.) / 2.;
            let y = m.editor_top + (bottom - m.editor_top - 174.).max(0.) / 2.;
            c.label(
                [start, y, 336.],
                "Start typing or open a file",
                self.fonts.bold,
                22.,
                p.soft,
            );
            for (i, (label, cmd)) in [
                ("Open folder", Cmd::Folder),
                ("Find a file", Cmd::Files),
                ("Command palette", Cmd::Palette),
            ]
            .into_iter()
            .enumerate()
            {
                let top = y + 48. + i as f32 * 36.;
                self.button(
                    c,
                    [start - 8., top, 335., 30.],
                    label,
                    Action::Run(cmd),
                    false,
                );
                c.label(
                    [start + 200., top + 7., 130.],
                    cmd.info().2,
                    self.fonts.mono,
                    12.,
                    p.quiet,
                );
            }
        }
    }
}
