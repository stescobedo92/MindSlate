use super::*;

impl Workbench {
    /// Menu rows stay under the clicked heading. Keep the heading bar interactive
    /// so switching menus never requires an extra click outside the current one.
    fn menu(&self, c: &mut Canvas, p: Colors, prompt: &Prompt) {
        let choices = self.choices(prompt);
        let m = &self.layout;
        let w = if prompt.mode == Mode::Context {
            274.0_f32
        } else {
            384.0_f32
        }
        .min(m.width - 12.);
        let count = choices.len();
        let n = (((m.height - 79.) / 30.) as usize).max(1).min(count);
        let selected = prompt.selected.min(count.saturating_sub(1));
        let first = (selected + 1).saturating_sub(n);
        let offset = if prompt.query.is_empty() { 6. } else { 31. };
        let h = offset + 30. * n.max(1) as f32 + 6.;
        let x = prompt.origin.0.min(m.width - w - 6.).max(4.);
        let y = prompt.origin.1.min(m.height - h - 6.).max(40.);
        c.next();
        c.hit([0., 40., m.width, m.height - 40.], Action::Escape);
        c.rounded([x + 2., y + 4., w, h], p.bar, 8.);
        c.rounded([x - 1., y - 1., w + 2., h + 2.], p.quiet, 8.);
        c.rounded([x, y, w, h], p.chrome, 7.);
        if !prompt.query.is_empty() {
            c.label(
                [x + 14., y + 6., w - 28.],
                &prompt.query,
                self.fonts.mono,
                13.,
                p.accent,
            );
        }
        if choices.is_empty() {
            c.label(
                [x + 14., y + offset + 5., w - 26.],
                "No matching actions",
                self.fonts.ui,
                13.,
                p.quiet,
            );
        }
        for (i, item) in choices.iter().enumerate().skip(first).take(n) {
            let top = y + offset + (i - first) as f32 * 30.;
            let area = [x + 5., top, w - 10., 29.];
            let hover = c.hit(area, Action::Pick(item.index));
            if hover || selected == i {
                c.rounded(area, if hover { p.edge } else { p.tint }, 4.);
            }
            let (_, _, binding) = Cmd::ALL[item.index].info();
            let keys = if binding.is_empty() {
                0.
            } else if w < 320. {
                74.
            } else {
                119.
            };
            c.label(
                [x + 14., top + 5., w - 22. - keys],
                &item.name,
                self.fonts.ui,
                13.,
                if selected == i { p.accent } else { p.fg },
            );
            if keys > 0. {
                c.label(
                    [x + w - keys, top + 6., keys - 6.],
                    binding,
                    self.fonts.mono,
                    12.,
                    p.quiet,
                );
            }
        }
    }
    pub(super) fn popup(&self, c: &mut Canvas, p: Colors, prompt: &Prompt) {
        let m = &self.layout;
        let choices = self.choices(prompt);
        let local = prompt.local();
        let title = match prompt.mode {
            Mode::Command(cmd) => cmd.info().1,
            Mode::Menu(_) | Mode::Context => return self.menu(c, p, prompt),
            Mode::TabName => "Rename tab",
            Mode::Cell(_, _) => "Edit cell",
            Mode::Encoding => "Text encoding",
        };
        let search = prompt.search();
        let n = (((m.height - 223.) / 35.) as usize)
            .clamp(1, 11)
            .min(choices.len());
        let double = prompt.double();
        let y = if local { TOP + 5. } else { 54. };
        let w = 610_f32.min(m.width - 24.);
        let x = if local {
            (m.width - w - 19.).max(5.)
        } else {
            (m.width - w) / 2.
        };
        let h = 117.
            + n as f32 * 35.
            + if double { 44. } else { 0. }
            + if local {
                109.
            } else if search {
                74.
            } else {
                0.
            };
        c.next();
        c.put(
            0.,
            0.,
            m.width,
            m.height,
            warpui::elements::Rect::new()
                .with_background_color(pathfinder_color::ColorU::new(
                    3,
                    10,
                    17,
                    if local { 0 } else { 110 },
                ))
                .finish(),
        );
        c.hit([0., 0., m.width, m.height], Action::Escape);
        c.next();
        c.rounded([x - 1., y - 1., w + 2., h + 2.], p.quiet, 11.);
        c.rounded([x, y, w, h], p.chrome, 10.);
        c.label(
            [x + 18., y + 11., w - 106.],
            title,
            self.fonts.bold,
            14.,
            p.fg,
        );
        self.button(
            c,
            [x + w - 57., y + 7., 48., 25.],
            "Esc",
            Action::Escape,
            false,
        );
        for i in 0..if double { 2 } else { 1 } {
            let val = if i == 0 {
                &prompt.query
            } else {
                &prompt.replacement
            };
            let hint = if i == 1 {
                "Replace with…"
            } else if search {
                "Find…"
            } else if prompt.mode == Mode::TabName {
                "Leave blank to use the file name"
            } else if matches!(prompt.mode, Mode::Cell(_, _)) {
                "Cell value"
            } else if prompt.mode == Mode::Command(Cmd::Extract) {
                "$.field or /field"
            } else {
                "Type to search…"
            };
            let active = prompt.second == (i == 1);
            let top = y + 41. + i as f32 * 44.;
            c.rounded(
                [x + 16., top, w - 32., 38.],
                if active { p.accent } else { p.edge },
                6.,
            );
            c.rounded([x + 17., top + 1., w - 34., 36.], p.bg, 5.);
            c.hit([x + 16., top, w - 32., 38.], Action::Field(i == 1));
            if active && prompt.select_all {
                c.rect(
                    x + 28.,
                    top + 7.,
                    (val.width() as f32 * 15. * self.fonts.advance).min(w - 56.),
                    23.,
                    p.selection,
                );
            }
            c.label(
                [x + 29., top + 8., w - 60.],
                if val.is_empty() { hint } else { val },
                self.fonts.mono,
                15.,
                if val.is_empty() { p.quiet } else { p.fg },
            );
            if active {
                c.rect(
                    x + 27. + val.width() as f32 * 15. * self.fonts.advance,
                    top + 9.,
                    1.5,
                    20.,
                    p.accent,
                )
            }
        }
        if search {
            let top = y + 87. + if double { 44. } else { 0. };
            self.button(
                c,
                [x + 16., top, 84., 26.],
                ".*  Regex",
                Action::Regex,
                self.regex,
            );
            self.button(
                c,
                [x + 105., top, 100., 26.],
                "Aa  Match case",
                Action::Case,
                self.case,
            );
            self.button(
                c,
                [x + 222., top, 104., 26.],
                "Save pattern",
                Action::SavePattern,
                false,
            );
            if local {
                use slate_editor::SearchAction::*;
                let m = &prompt.matches;
                let count = m.ranges.len();
                let msg = m.error.clone().unwrap_or_else(|| {
                    if count == 0 {
                        "No matches".into()
                    } else {
                        format!("{} of {}", m.current + 1, count)
                    }
                });
                c.label(
                    [x + 19., top + 43., w - 316.],
                    msg,
                    self.fonts.ui,
                    13.,
                    if count == 0 { p.orange } else { p.accent },
                );
                let start = x + w - 261.;
                self.control(
                    c,
                    [start, top, 118., 27.],
                    "Previous",
                    Some(ico::UP),
                    Action::Search(Previous),
                    false,
                );
                self.control(
                    c,
                    [start + 122., top, 120., 27.],
                    "Next",
                    Some(ico::DOWN),
                    Action::Search(Next),
                    false,
                );
                if double {
                    self.button(
                        c,
                        [start, top + 37., 118., 30.],
                        "Replace",
                        Action::Search(Replace),
                        true,
                    );
                    self.button(
                        c,
                        [start + 122., top + 37., 120., 30.],
                        "Replace all",
                        Action::Search(All),
                        false,
                    );
                }
            } else {
                self.button(
                    c,
                    [x + w - 130., top, 114., 26.],
                    if prompt.mode == Mode::Command(Cmd::Batch) {
                        "Review edits"
                    } else {
                        "Run"
                    },
                    Action::Pick(0),
                    true,
                );
                let (msg, fg) = match slate_editor::pattern(&prompt.query, self.regex, self.case) {
                    Ok(re) => {
                        let count = re.find_iter(&self.doc().text()).take(10001).count();
                        let mut help = Vec::new();
                        if self.regex {
                            for (token, label) in [
                                (r"\d", "digit"),
                                (r"\s", "space"),
                                ("+", "one or more"),
                                ("*", "zero or more"),
                                ("^", "line start"),
                                ("$", "line end"),
                                ("(", "group"),
                                ("[", "character class"),
                            ] {
                                if prompt.query.contains(token) {
                                    help.push(label)
                                }
                            }
                        }
                        (
                            format!("{count} matches in tab    {}", help.join("  ·  ")),
                            p.soft,
                        )
                    }
                    Err(e) => (
                        e.to_string().lines().last().unwrap_or_default().into(),
                        p.red,
                    ),
                };
                c.label([x + 20., top + 36., w - 40.], msg, self.fonts.ui, 13., fg);
            }
        }
        let selected = prompt.selected.min(choices.len().saturating_sub(1));
        let first = (selected + 1).saturating_sub(n);
        for (i, item) in choices.iter().enumerate().skip(first).take(n) {
            let top = y + 87. + (i - first) as f32 * 35.;
            let b = [x + 10., top, w - 20., 34.];
            let hover = c.hit(b, Action::Pick(item.index));
            if i == selected || hover {
                c.rounded(b, if i == selected { p.tint } else { p.edge }, 5.)
            }
            c.label(
                [x + 24., top + 7., w - 217.],
                &item.name,
                self.fonts.ui,
                14.,
                if i == selected { p.accent } else { p.fg },
            );
            c.label(
                [x + w - 182., top + 8., 163.],
                &item.hint,
                self.fonts.mono,
                12.,
                p.quiet,
            );
        }
        let hint = if prompt.mode == Mode::TabName {
            "Tab label only     Enter   Rename     Esc   Cancel     Clear to reset"
        } else if prompt.mode == Mode::Command(Cmd::Extract) {
            "Use $.field, $.rows[0].field or /rows/0/field      Enter   Extract"
        } else if local && double {
            "F3   Next      Shift+F3   Previous      Enter in replacement   Replace      Ctrl+Alt+Enter   All"
        } else if local {
            "Enter   Next      Shift+Enter   Previous      Esc   Close"
        } else if double {
            "Tab   Switch field          Enter   Confirm          Esc   Cancel"
        } else {
            "↑ ↓   Navigate          Enter   Confirm          Esc   Cancel"
        };
        c.label(
            [x + 19., y + h - 25., w - 38.],
            hint,
            self.fonts.ui,
            12.,
            p.quiet,
        );
    }
}
