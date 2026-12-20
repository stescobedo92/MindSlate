use super::*;

impl Workbench {
    pub(super) fn popup(&self, c: &mut Canvas, p: Colors, prompt: &Prompt) {
        let m = &self.layout;
        let choices = self.choices(prompt);
        let title = match prompt.mode {
            Mode::Command(cmd) => cmd.info().1,
            Mode::Menu(group) => group,
            Mode::Cell(_, _) => "Edit cell",
            Mode::Encoding => "Text encoding",
        };
        let search = prompt.search();
        let n = (((m.height - 223.) / 35.) as usize)
            .clamp(1, 11)
            .min(choices.len());
        let double = prompt.double();
        let y = 54.;
        let w = 610_f32.min(m.width - 24.);
        let x = (m.width - w) / 2.;
        let h =
            117. + n as f32 * 35. + if double { 44. } else { 0. } + if search { 74. } else { 0. };
        c.next();
        c.put(
            0.,
            0.,
            m.width,
            m.height,
            warpui::elements::Rect::new()
                .with_background_color(pathfinder_color::ColorU::new(3, 10, 17, 110))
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
        let hint = if double {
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
