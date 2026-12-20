use super::*;

impl Workbench {
    pub(super) fn panel_view(&self, c: &mut Canvas, p: Colors, x: f32, bottom: f32) {
        let w = self.layout.width - x;
        c.next();
        c.rect(x, TOP, w, bottom - TOP, p.chrome);
        c.rect(x, TOP, 1., bottom - TOP, p.edge);
        let title = match &self.panel {
            Panel::Preview(_) => "Markdown preview",
            Panel::List(title, _) => title,
            Panel::Settings => "Project settings",
            Panel::Table(_) => "CSV table  ·  Click a cell to edit",
            Panel::Complete(_) => "Completion suggestions",
            _ => return,
        };
        c.label(
            [x + 17., TOP + 10., w - 60.],
            title,
            self.fonts.bold,
            14.,
            p.fg,
        );
        self.button(
            c,
            [x + w - 36., TOP + 5., 30., 27.],
            "×",
            Action::Dismiss,
            false,
        );
        c.rect(x, TOP + 38., w, 1., p.edge);
        let y = TOP + 49.;
        let n = ((bottom - y) / 28.) as usize;
        match &self.panel {
            Panel::List(_, rows) => {
                if rows.is_empty() {
                    c.label(
                        [x + 17., y, w - 30.],
                        "No results",
                        self.fonts.ui,
                        14.,
                        p.quiet,
                    )
                }
                let mut top = y;
                for (i, item) in rows.iter().enumerate().skip(self.panel_top) {
                    let target = item.row != usize::MAX;
                    let h = if target { 47. } else { 27. };
                    if top + h > bottom {
                        break;
                    }
                    let b = [x + 7., top - 2., w - 14., h - 1.];
                    if target && c.hit(b, Action::SelectRow(i)) {
                        c.rounded(b, p.edge, 4.)
                    }
                    if target {
                        let name = item.path.file_name().unwrap_or_default().to_string_lossy();
                        c.label(
                            [x + 16., top, w - 32.],
                            format!("{name}    ·    {}", item.row + 1),
                            self.fonts.ui,
                            12.,
                            p.accent,
                        );
                    }
                    c.label(
                        [x + 16., top + if target { 18. } else { 0. }, w - 32.],
                        item.label.replace('\n', " "),
                        self.fonts.mono,
                        13.,
                        p.soft,
                    );
                    top += h;
                }
            }
            Panel::Preview(rows) => {
                let mut top = y;
                for (row, line) in rows.iter().enumerate().skip(self.doc().top) {
                    if top + 25. > bottom {
                        break;
                    }
                    let (font, px, color) = if line.heading {
                        (self.fonts.bold, 20., p.fg)
                    } else if line.code {
                        (self.fonts.mono, 13., p.blue)
                    } else {
                        (
                            self.fonts.ui,
                            15.,
                            if line.task == Some(true) {
                                p.accent
                            } else {
                                p.soft
                            },
                        )
                    };
                    let h = if line.heading {
                        35.
                    } else if line.text.is_empty() {
                        14.
                    } else {
                        26.
                    };
                    let b = [x + 9., top, w - 18., h];
                    if c.hit(
                        b,
                        if line.task.is_some() {
                            Action::Task(row)
                        } else {
                            Action::Jump(row)
                        },
                    ) || line.code
                    {
                        c.rounded(b, p.bar, 4.)
                    }
                    c.label([x + 20., top, w - 37.], &line.text, font, px, color);
                    top += h
                }
            }
            Panel::Table(table) => {
                for (i, row) in table.iter().enumerate().skip(self.panel_top).take(n) {
                    let top = y + (i - self.panel_top) as f32 * 28.;
                    let cell = (w - 22.) / row.len().max(1) as f32;
                    for (j, value) in row.iter().enumerate() {
                        let left = x + 11. + j as f32 * cell;
                        let b = [left, top, cell - 1., 27.];
                        let hover = c.hit(b, Action::Cell(i, j));
                        c.rounded(
                            b,
                            if i == 0 {
                                p.tint
                            } else if hover {
                                p.edge
                            } else {
                                p.bg
                            },
                            2.,
                        );
                        c.label(
                            [left + 6., top + 5., cell - 11.],
                            value.replace('\n', " "),
                            self.fonts.ui,
                            13.,
                            if i == 0 { p.accent } else { p.fg },
                        );
                    }
                }
            }
            Panel::Complete(items) => {
                for (i, item) in items.iter().enumerate().skip(self.panel_top).take(n) {
                    self.button(
                        c,
                        [x + 8., y + (i - self.panel_top) as f32 * 28., w - 16., 27.],
                        item["label"].as_str().unwrap_or(""),
                        Action::SelectRow(i),
                        false,
                    )
                }
            }
            Panel::Settings => {
                for (i, cmd) in [
                    Cmd::Theme,
                    Cmd::Bigger,
                    Cmd::Smaller,
                    Cmd::Sidebar,
                    Cmd::Encoding,
                    Cmd::Eol,
                    Cmd::Lsp,
                    Cmd::Refresh,
                ]
                .into_iter()
                .enumerate()
                {
                    self.button(
                        c,
                        [x + 11., y + i as f32 * 34., w - 22., 31.],
                        cmd.info().1,
                        Action::Run(cmd),
                        false,
                    );
                }
            }
            _ => {}
        }
    }
    pub(super) fn terminal_view(&self, c: &mut Canvas, p: Colors, top: f32) {
        c.next();
        let w = self.layout.width;
        c.rect(0., top, w, 222., p.bg);
        c.rect(0., top, w, 1., p.edge);
        c.hit([0., top, w, 222.], Action::TerminalFocus);
        c.label(
            [17., top + 9., 140.],
            "TERMINAL",
            self.fonts.bold,
            12.,
            if self.term_focus { p.accent } else { p.soft },
        );
        let Some(term) = &self.term else { return };
        c.label(
            [117., top + 8., w - 233.],
            if term.ended {
                "Process exited"
            } else {
                "Active session  ·  Esc to return to the editor"
            },
            self.fonts.ui,
            12.,
            p.quiet,
        );
        self.button(
            c,
            [w - 100., top + 4., 51., 25.],
            "Stop",
            Action::Stop,
            false,
        );
        self.button(
            c,
            [w - 42., top + 4., 32., 25.],
            "─",
            Action::Run(Cmd::Shell),
            false,
        );
        for (i, line) in term.screen().lines().enumerate().take(10) {
            let y = top + 32. + 18. * i as f32;
            let link = slate_services::terminal::source_location(line).is_some();
            if link {
                c.hit([0., y, w, 18.], Action::TerminalLine(line.into()));
            }
            c.label(
                [18., y, w - 36.],
                line,
                self.fonts.mono,
                13.,
                if link { p.blue } else { p.soft },
            );
        }
    }
    pub(super) fn diff_view(&self, c: &mut Canvas, p: Colors, d: &Comparison, bottom: f32) {
        let x = self.layout.x;
        let w = self.layout.width - x;
        let top = TOP + 5.;
        c.rect(x, TOP, w, 70., p.chrome);
        let count = d.blocks.len();
        c.label(
            [x + 14., top + 5., 117.],
            if count == 0 {
                "Identical".into()
            } else {
                format!("Change {} / {count}", d.current + 1)
            },
            self.fonts.bold,
            13.,
            p.accent,
        );
        self.button(c, [x + 126., top, 36., 27.], "↑", Action::Hunk(-1), false);
        self.button(c, [x + 165., top, 36., 27.], "↓", Action::Hunk(1), false);
        if matches!(d.source, Source::Batch) {
            let included = self.plan.0[self.file].included;
            self.button(c, [x + 211., top, 43., 27.], "‹", Action::File(-1), false);
            c.label(
                [x + 253., top + 5., 111.],
                format!("File {} / {}", self.file + 1, self.plan.0.len()),
                self.fonts.ui,
                13.,
                p.soft,
            );
            self.button(c, [x + 355., top, 35., 27.], "›", Action::File(1), false);
            self.button(
                c,
                [x + 395., top, 80., 27.],
                if included { "Exclude" } else { "Include" },
                Action::Exclude,
                !included,
            );
            self.button(
                c,
                [x + 483., top, 120., 27.],
                "Apply selected",
                Action::Apply,
                true,
            );
        } else if !matches!(d.source, Source::Semantic) {
            self.button(
                c,
                [x + 212., top, 119., 27.],
                "Copy to right →",
                Action::Merge(true),
                true,
            );
            if matches!(d.source, Source::Tab(_)) {
                self.button(
                    c,
                    [x + 342., top, 119., 27.],
                    "← Copy to left",
                    Action::Merge(false),
                    false,
                )
            }
        }
        self.button(c, [x + w - 38., top, 31., 27.], "×", Action::Dismiss, false);
        c.label(
            [x + 14., top + 35., w / 2. - 24.],
            &d.label,
            self.fonts.bold,
            13.,
            p.red,
        );
        c.label(
            [x + w / 2. + 14., top + 35., w / 2. - 25.],
            if matches!(d.source, Source::Batch) {
                "Proposed changes"
            } else {
                self.doc().title()
            },
            self.fonts.bold,
            13.,
            p.accent,
        );
        let y = top + 65.;
        for (side, text) in [&d.left, &d.right].iter().enumerate() {
            let left = x + side as f32 * w / 2.;
            let old = side == 0;
            for (row, line) in text
                .lines()
                .enumerate()
                .skip(self.panel_top)
                .take(((bottom - y) / 24.) as usize)
            {
                let top = y + (row - self.panel_top) as f32 * 24.;
                let changed = d.blocks.iter().enumerate().find(|(_, b)| {
                    if old {
                        b.old.contains(&row)
                    } else {
                        b.new.contains(&row)
                    }
                });
                if let Some((i, _)) = changed {
                    c.rect(left, top, w / 2., 24., if old { p.minus } else { p.plus });
                    if i == d.current {
                        c.rect(left, top, 3., 24., if old { p.red } else { p.accent })
                    }
                }
                c.label(
                    [left + 7., top + 3., 39.],
                    format!("{:>4}", row + 1),
                    self.fonts.mono,
                    12.,
                    p.quiet,
                );
                c.label(
                    [left + 48., top + 2., w / 2. - 54.],
                    line.replace('\t', "    "),
                    self.fonts.mono,
                    14.,
                    p.fg,
                );
            }
        }
        c.rect(x + w / 2., top + 32., 1., bottom - top - 32., p.edge);
    }
}
