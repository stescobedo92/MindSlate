//! Desktop chrome and editor viewport composed from native WarpUI elements.
mod panels;
mod popup;
use crate::{
    app::*,
    canvas::{Action, Canvas, rgb},
    commands::Cmd,
};
use syntect::easy::HighlightLines;
use unicode_width::UnicodeWidthStr;
use warpui::{
    Element,
    elements::{Highlight, HighlightedRange, Text},
};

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
fn file_icon(ext: &str, p: Colors) -> (&'static str, u32) {
    match ext {
        "rs" => ("RS", p.orange),
        "json" | "jsonl" => ("{}", p.orange),
        "py" => ("Py", p.blue),
        "js" | "ts" => ("JS", p.orange),
        "md" => ("M↓", p.blue),
        "csv" => ("▦", p.accent),
        "go" => ("Go", p.blue),
        "xml" | "html" => ("<>", p.red),
        "toml" | "yaml" | "yml" => ("≡", p.red),
        _ => ("¶", p.quiet),
    }
}
impl Workbench {
    fn button(&self, c: &mut Canvas, b: [f32; 4], name: &str, a: Action, active: bool) {
        let p = Colors::get(self.session.light);
        let [x, y, w, h] = b;
        let hover = c.hit(b, a);
        if active || hover {
            c.rounded(b, if active { p.tint } else { p.edge }, 5.)
        }
        c.label(
            [x + 9., y + (h - 18.) / 2., w - 12.],
            name,
            self.fonts.ui,
            13.,
            if active {
                p.accent
            } else if hover {
                p.fg
            } else {
                p.soft
            },
        );
    }
    pub fn draw(&mut self, c: &mut Canvas, w: f32, h: f32) {
        let p = Colors::get(self.session.light);
        let x = if self.sidebar && w >= 740. { 214. } else { 0. };
        let bottom = h - 28. - if self.show_term { 222. } else { 0. };
        let end = if matches!(self.panel, Panel::None | Panel::Diff(_)) {
            w
        } else {
            w - ((w - x) * 0.44).clamp(225., 540.)
        };
        let font = self.session.font_size as f32;
        let step = (font * 1.58).ceil();
        let cell = font * self.fonts.advance;
        let first = self.layout.width == 0.;
        self.layout = Layout {
            width: w,
            height: h,
            x,
            cell,
            step,
            rows: (((bottom - TOP) / step) as usize).max(1),
            cols: (((end - x - 78.) / cell) as usize).max(2),
        };
        if first {
            self.reveal()
        }
        c.hover = self.hover;
        c.rect(0., 0., w, h, p.bg);
        self.chrome(c, p);
        if x > 0. {
            self.sidebar_view(c, p, bottom)
        }
        if let Panel::Diff(diff) = &self.panel {
            self.diff_view(c, p, diff, bottom)
        } else {
            self.editor_view(c, p, end, bottom);
            if end < w {
                self.panel_view(c, p, end, bottom)
            }
        }
        if self.show_term {
            self.terminal_view(c, p, bottom)
        }
        self.footer(c, p);
        if let Some(prompt) = &self.prompt {
            self.popup(c, p, prompt)
        }
    }
    fn chrome(&self, c: &mut Canvas, p: Colors) {
        use Cmd::*;
        let w = self.layout.width;
        c.rect(0., 0., w, 41., p.chrome);
        let start = if cfg!(target_os = "macos") { 82. } else { 14. };
        c.rounded([start, 9., 24., 24.], p.accent, 6.);
        c.label([start + 3., 11., 23.], ">_", self.fonts.mono, 15., p.bg);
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
                Action::Menu(title),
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
        if !cfg!(target_os = "macos") {
            for (i, (text, action)) in [
                ("─", Action::Minimize),
                ("□", Action::Maximize),
                ("×", Action::Quit),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(
                    c,
                    [w - 113. + 38. * i as f32, 3., 35., 34.],
                    text,
                    action,
                    false,
                )
            }
        }
        c.rect(0., 41., w, 1., p.edge);
        c.rect(0., 42., w, 38., p.chrome);
        x = 9.;
        for (name, cmd, width) in [
            ("+  New", New, 69.),
            ("Open", Open, 55.),
            ("Save", Save, 51.),
            ("", Save, 17.),
            ("Undo", Undo, 56.),
            ("Redo", Redo, 56.),
            ("", Save, 17.),
            ("Find", Find, 49.),
            ("Replace", Replace, 68.),
            ("Compare", Compare, 75.),
            ("", Save, 17.),
            ("Format", Format, 63.),
            ("Preview", Markdown, 71.),
        ] {
            if x + width > w - 260. {
                break;
            }
            if name.is_empty() {
                c.rect(x + 8., 51., 1., 19., p.edge)
            } else {
                self.button(c, [x, 46., width, 29.], name, Action::Run(cmd), false)
            }
            x += width;
        }
        self.button(
            c,
            [w - 226., 46., 67., 28.],
            "▷  Run",
            Action::Run(RunFile),
            true,
        );
        self.button(
            c,
            [w - 153., 46., 90., 28.],
            ">_  Terminal",
            Action::Run(Shell),
            self.show_term,
        );
        self.button(
            c,
            [w - 59., 46., 52., 28.],
            if self.session.light { "Dark" } else { "Light" },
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
            let (icon, color) = file_icon(&d.extension(), p);
            c.label([x + 11., 92., 22.], icon, self.fonts.mono, 12., color);
            c.label(
                [x + 34., 90., 91.],
                d.title(),
                self.fonts.ui,
                13.,
                if active { p.fg } else { p.soft },
            );
            self.button(
                c,
                [x + 121., 86., 28., 26.],
                if d.dirty() { "●" } else { "×" },
                Action::Close(i),
                false,
            );
            x += 152.
        }
        self.button(c, [x + 3., 86., 31., 27.], "+", Action::Run(New), false);
    }
    fn sidebar_view(&self, c: &mut Canvas, p: Colors, bottom: f32) {
        let w = self.layout.x;
        c.rect(0., 81., w, bottom - 81., p.chrome);
        c.rect(w - 1., 81., 1., bottom - 81., p.edge);
        c.label([17., 93., 120.], "EXPLORER", self.fonts.bold, 11., p.quiet);
        self.button(
            c,
            [141., 86., 30., 26.],
            "R",
            Action::Run(Cmd::Refresh),
            false,
        );
        self.button(
            c,
            [171., 86., 36., 26.],
            "•••",
            Action::Run(Cmd::Folder),
            false,
        );
        let root = self
            .session
            .root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        c.label(
            [16., 126., 184.],
            format!("v   {root}"),
            self.fonts.bold,
            14.,
            p.fg,
        );
        c.hit([0., 119., w, 31.], Action::Run(Cmd::Folder));
        let n = ((bottom - 228.) / 27.) as usize;
        let mut y = 155.;
        for (i, path) in self
            .index
            .files
            .iter()
            .enumerate()
            .skip(self.side_top)
            .take(n)
        {
            let rel = path.strip_prefix(&self.session.root).unwrap_or(path);
            let (icon, fg) = file_icon(path.extension().and_then(|s| s.to_str()).unwrap_or(""), p);
            let active = self.doc().path.as_ref() == Some(path);
            let b = [7., y - 3., w - 14., 26.];
            let hover = c.hit(b, Action::Side(i));
            if active || hover {
                c.rounded(b, if active { p.tint } else { p.edge }, 5.)
            }
            c.label([24., y + 2., 23.], icon, self.fonts.mono, 12., fg);
            c.label(
                [49., y, w - 62.],
                rel.to_string_lossy().replace('\\', "/"),
                self.fonts.ui,
                13.,
                if active { p.accent } else { p.soft },
            );
            y += 27.;
        }
        if self.index.files.is_empty() {
            self.button(
                c,
                [16., 158., 168., 29.],
                if self.scan.is_some() {
                    "Indexing…"
                } else {
                    "Open folder…"
                },
                Action::Run(Cmd::Folder),
                true,
            )
        }
        c.rect(15., bottom - 72., w - 30., 1., p.edge);
        self.button(
            c,
            [9., bottom - 65., w - 18., 26.],
            &format!("{} files      Ctrl + P", self.index.files.len()),
            Action::Run(Cmd::Files),
            false,
        );
        self.button(
            c,
            [9., bottom - 35., w - 18., 26.],
            &format!("{} symbols      Ctrl + T", self.index.symbols.len()),
            Action::Run(Cmd::Symbols),
            false,
        );
    }
    fn footer(&self, c: &mut Canvas, p: Colors) {
        let w = self.layout.width;
        let y = self.layout.height - 28.;
        c.next();
        c.rect(0., y, w, 28., p.bar);
        c.rect(0., y, w, 1., p.edge);
        let d = self.doc();
        let server = if self.language.client.is_some() {
            format!("LSP · {}", self.language.errors.len())
        } else {
            "LSP off".into()
        };
        let encoding = match d.encoding() {
            slate_editor::Encoding::Utf8 => "UTF-8",
            slate_editor::Encoding::Utf8Bom => "UTF-8 BOM",
            slate_editor::Encoding::Utf16Le => "UTF-16 LE",
            slate_editor::Encoding::Utf16Be => "UTF-16 BE",
        };
        let mut x = w;
        for (label, width, cmd) in [
            (d.extension().to_uppercase(), 62., Cmd::Settings),
            (encoding.into(), 92., Cmd::Encoding),
            (if d.crlf() { "CRLF" } else { "LF" }.into(), 57., Cmd::Eol),
            (
                format!("Ln {}, Col {}", d.row() + 1, d.column() + 1),
                132.,
                Cmd::Goto,
            ),
            (server, 82., Cmd::Diagnostics),
        ] {
            x -= width;
            c.label([x, y + 6., width - 4.], label, self.fonts.ui, 12., p.soft);
            c.hit([x, y, width, 27.], Action::Run(cmd));
        }
        c.label(
            [13., y + 6., x - 22.],
            format!("●   {}", self.status),
            self.fonts.ui,
            12.,
            p.accent,
        );
    }
    fn editor_view(&self, c: &mut Canvas, p: Colors, end: f32, bottom: f32) {
        let m = &self.layout;
        let d = self.doc();
        let x = m.x;
        let px = self.session.font_size as f32;
        let syntax = self
            .syntax
            .find_syntax_by_extension(&d.extension())
            .unwrap_or_else(|| self.syntax.find_syntax_plain_text());
        let theme = &self.themes.themes[if self.session.light {
            "InspiredGitHub"
        } else {
            "base16-ocean.dark"
        }];
        let mut highlighter = HighlightLines::new(syntax, theme);
        let selected = d.selection();
        for row in d.top..(d.top + m.rows).min(d.lines()) {
            let y = TOP + (row - d.top) as f32 * m.step;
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
                c.label([x + 3., y + 3., 14.], "♦", self.fonts.ui, 13., p.orange)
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
            let mut text = line.replace('\t', "    ");
            text.push('\n');
            let mut ranges = Vec::new();
            if let Ok(spans) = highlighter.highlight_line(&text, &self.syntax) {
                let mut pos = 0;
                for (style, word) in spans {
                    let next = pos + word.trim_end_matches('\n').chars().count();
                    let fg = style.foreground;
                    if next > pos && Some(fg) != theme.settings.foreground {
                        ranges.push(HighlightedRange {
                            highlight: Highlight::new().with_foreground_color(
                                pathfinder_color::ColorU::new(fg.r, fg.g, fg.b, 255),
                            ),
                            highlight_indices: (pos..next).collect(),
                        });
                    }
                    pos = next;
                }
            }
            text.pop();
            if !text.is_empty() {
                c.put(
                    tx,
                    y + 2.,
                    end - tx - 6.,
                    m.step,
                    Text::new(text, self.fonts.mono, px)
                        .soft_wrap(false)
                        .with_color(rgb(p.fg))
                        .with_highlights(ranges)
                        .finish(),
                )
            }
            if active && !self.term_focus && d.column() >= d.left {
                c.rect(screen(d.column()), y + 2., 1.6, m.step - 4., p.accent);
            }
        }
        if d.lines() > m.rows {
            let track = bottom - TOP;
            let h = (track * m.rows as f32 / d.lines() as f32).max(16.);
            c.rounded(
                [
                    end - 6.,
                    TOP + (track - h) * d.top as f32 / d.lines() as f32,
                    4.,
                    h,
                ],
                p.edge,
                2.,
            );
        }
        if d.path.is_none() && d.is_empty() && end - x > 490. {
            let start = x + (end - x - 345.) / 2.;
            let y = TOP + (bottom - TOP - 174.).max(0.) / 2.;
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
