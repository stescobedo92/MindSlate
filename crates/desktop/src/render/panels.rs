use super::*;

impl Workbench {
    pub(super) fn panel_view(&self, c: &mut Canvas, p: Colors, x: f32, bottom: f32) {
        let w = self.layout.width - x;
        c.next();
        c.rect(x, TOP, w, bottom - TOP, p.chrome);
        c.rect(x, TOP, 1., bottom - TOP, p.edge);
        let title = match &self.panel {
            Panel::Preview(_) => "Markdown preview",
            Panel::Tree(_) => "Document tree",
            Panel::List(title, _) => title,
            panel if panel.source_control() => "Source Control",
            Panel::Code => "Language servers",
            Panel::Settings => "Project settings",
            Panel::Table(_) => "CSV table  ·  Click a cell to edit",
            _ => return,
        };
        c.label(
            [x + 17., TOP + 10., w - 60.],
            title,
            self.fonts.bold,
            14.,
            p.fg,
        );
        self.icon_button(
            c,
            [x + w - 36., TOP + 5., 30., 27.],
            ico::CLOSE,
            if self.panel.git_review() {
                Action::Git(crate::source_control::Control::Hide)
            } else {
                Action::Dismiss
            },
        );
        c.rect(x, TOP + 38., w, 1., p.edge);
        let y = TOP + 49.;
        let n = ((bottom - y) / 28.) as usize;
        match &self.panel {
            Panel::Tree(tree) => match &tree.content {
                None => c.label(
                    [x + 16., y, w - 32.],
                    "Updating tree…",
                    self.fonts.ui,
                    13.,
                    p.quiet,
                ),
                Some(Err(err)) => {
                    c.label(
                        [x + 16., y, w - 32.],
                        "Cannot display the current document",
                        self.fonts.bold,
                        13.,
                        p.orange,
                    );
                    c.label(
                        [x + 16., y + 24., w - 32.],
                        err.to_string(),
                        self.fonts.ui,
                        13.,
                        p.soft,
                    );
                }
                Some(Ok(rows)) => {
                    for (i, row) in rows.iter().skip(self.panel_top).take(n).enumerate() {
                        c.label(
                            [x + 16., y + 28. * i as f32, w - 32.],
                            row,
                            self.fonts.mono,
                            13.,
                            p.soft,
                        );
                    }
                }
            },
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
            panel if panel.source_control() => self.source_control(c, p, x, w, y, bottom),
            Panel::Code => self.language_list(c, p, x, w, y, bottom),
            Panel::Settings => {
                for (i, cmd) in [
                    Cmd::ColorTheme,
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
    pub(super) fn diff_view(&self, c: &mut Canvas, p: Colors, d: &Comparison, bottom: f32) {
        let x = self.layout.x;
        let w = self.layout.end - x;
        let a = self.layout.split - x;
        let b = w - a;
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
        self.icon_button(c, [x + 126., top, 36., 27.], ico::UP, Action::Hunk(-1));
        self.icon_button(c, [x + 165., top, 36., 27.], ico::DOWN, Action::Hunk(1));
        if matches!(d.source, Source::Batch) {
            let included = self.plan.0[self.file].included;
            self.icon_button(c, [x + 211., top, 43., 27.], ico::LEFT, Action::File(-1));
            c.label(
                [x + 253., top + 5., 111.],
                format!("File {} / {}", self.file + 1, self.plan.0.len()),
                self.fonts.ui,
                13.,
                p.soft,
            );
            self.icon_button(c, [x + 355., top, 35., 27.], ico::RIGHT, Action::File(1));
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
        } else if let Source::Changes { after, .. } = d.source {
            if w >= 365. {
                let (label, action) = if after == slate_services::git::Version::Deleted {
                    ("Changes", Action::Dismiss)
                } else {
                    (
                        "Open file",
                        Action::Git(crate::source_control::Control::Edit),
                    )
                };
                self.control(
                    c,
                    [x + 213., top, 111., 27.],
                    label,
                    Some(ico::FILE),
                    action,
                    true,
                );
            }
        } else if !matches!(d.source, Source::Semantic) {
            self.control(
                c,
                [x + 212., top, 119., 27.],
                "Copy to right",
                Some(ico::RIGHT),
                Action::Merge(true),
                true,
            );
            if matches!(d.source, Source::Tab(_)) {
                self.control(
                    c,
                    [x + 342., top, 119., 27.],
                    "Copy to left",
                    Some(ico::LEFT),
                    Action::Merge(false),
                    false,
                )
            }
        }
        if w >= 450. && matches!(d.source, Source::Changes { .. }) {
            for (dx, icon, by, tip) in [
                (110., ico::LEFT, -8, "Scroll left"),
                (76., ico::RIGHT, 8, "Scroll right"),
            ] {
                let bounds = [x + w - dx, top, 30., 27.];
                if c.hit(bounds, Action::Pan(by)) {
                    c.rounded(bounds, p.edge, 4.);
                    c.tooltip = Some((bounds, tip));
                }
                c.icon(bounds[0] + 7., top + 6., 16., icon, p.soft);
            }
        }
        self.icon_button(c, [x + w - 38., top, 31., 27.], ico::CLOSE, Action::Dismiss);
        let (left_title, right_title) = match d.source {
            Source::Changes { before, after } => (
                format!("{}  ·  {}", before.label(), d.label),
                format!("{}  ·  {}", after.label(), d.label),
            ),
            Source::Batch => (d.label.clone(), "Proposed changes".into()),
            _ => (d.label.clone(), self.doc().title().into()),
        };
        c.label(
            [x + 14., top + 35., a - 24.],
            left_title,
            self.fonts.bold,
            13.,
            p.red,
        );
        c.label(
            [self.layout.split + 14., top + 35., b - 25.],
            right_title,
            self.fonts.bold,
            13.,
            p.accent,
        );
        let y = top + 65.;
        let font = self.session.font_size as f32;
        let step = self.layout.step;
        for (side, text) in [&d.left, &d.right].iter().enumerate() {
            let (left, width) = if side == 0 {
                (x, a)
            } else {
                (self.layout.split, b)
            };
            let old = side == 0;
            for display in (self.panel_top..d.alignment.rows).take(((bottom - y) / step) as usize) {
                let top = y + (display - self.panel_top) as f32 * step;
                let Some((row, line, changed)) = d.alignment.line(side, display, text) else {
                    c.rect(left, top, width, step, p.chrome);
                    continue;
                };
                if let Some(i) = changed {
                    c.rect(left, top, width, step, if old { p.minus } else { p.plus });
                    if i == d.current {
                        c.rect(left, top, 3., step, if old { p.red } else { p.accent })
                    }
                }
                c.label(
                    [left + 7., top + 3., 39.],
                    format!("{:>4}", row + 1),
                    self.fonts.mono,
                    12.,
                    p.quiet,
                );
                if matches!(d.source, Source::Changes { .. }) {
                    let styled = &self.syntax.sides[side][display - self.panel_top];
                    c.put(
                        left + 48.,
                        top + 2.,
                        width - 54.,
                        step,
                        Text::new(styled.text.clone(), self.fonts.mono, font)
                            .soft_wrap(false)
                            .with_color(rgb(p.fg))
                            .with_highlights(styled.colors.clone())
                            .finish(),
                    );
                } else {
                    c.label(
                        [left + 48., top + 2., width - 54.],
                        line.replace('\t', "    ")
                            .chars()
                            .skip(d.column)
                            .take(self.layout.cols + 8)
                            .collect::<String>(),
                        self.fonts.mono,
                        font,
                        p.fg,
                    );
                }
            }
        }
    }
}
