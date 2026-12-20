use super::*;

impl Workbench {
    pub(super) fn terminal_view(&self, c: &mut Canvas, p: Colors, top: f32) {
        let w = self.layout.width;
        let height = self.layout.height - top - 28.;
        let Some(term) = self.terminals.current() else {
            return;
        };
        c.next();
        c.rect(0., top, w, height, p.bg);
        c.hit([0., top, w, height], Action::TerminalFocus);
        c.rect(0., top, w, 36., p.chrome);
        c.label(
            [14., top + 10., 75.],
            "TERMINAL",
            self.fonts.bold,
            11.,
            if self.term_focus { p.accent } else { p.soft },
        );
        let count = self.terminals.tabs.len();
        let visible = (((w - 243.) / 160.) as usize).max(1);
        let start = (self.terminals.active + 1).saturating_sub(visible);
        let mut x = 92.;
        for (i, tab) in self
            .terminals
            .tabs
            .iter()
            .enumerate()
            .skip(start)
            .take(visible)
        {
            let active = i == self.terminals.active;
            let area = [x, top + 2., 159., 34.];
            let hover = c.hit(area, Action::TerminalTab(i));
            if active || hover {
                c.rect(x, top + 2., 159., 34., if active { p.bg } else { p.edge });
            }
            if active {
                c.rect(x, top + 2., 159., 2., p.accent);
            }
            let fg = if active { p.fg } else { p.soft };
            let icon = if tab.process.ended {
                ico::STOP
            } else {
                ico::TERMINAL
            };
            c.icon(
                x + 8.,
                top + 11.,
                15.,
                icon,
                if tab.process.ended { p.quiet } else { p.accent },
            );
            c.label([x + 30., top + 9., 98.], &tab.title, self.fonts.ui, 13., fg);
            self.icon_button(
                c,
                [x + 130., top + 6., 25., 25.],
                ico::CLOSE,
                Action::Stop(i),
            );
            x += 160.;
        }
        self.icon_button(
            c,
            [x + 3., top + 6., 26., 25.],
            ico::PLUS,
            Action::Run(Cmd::NewTerminal),
        );
        if count > visible {
            self.icon_button(
                c,
                [w - 105., top + 6., 28., 25.],
                ico::LEFT,
                Action::Run(Cmd::PreviousTerminal),
            );
            self.icon_button(
                c,
                [w - 75., top + 6., 28., 25.],
                ico::RIGHT,
                Action::Run(Cmd::NextTerminal),
            );
        } else if x + 36. <= w - 175. {
            let state = if term.ended {
                "Exited"
            } else if self.term_focus {
                "Esc to focus editor"
            } else {
                "Running"
            };
            c.label(
                [w - 175., top + 10., 135.],
                state,
                self.fonts.ui,
                12.,
                p.quiet,
            );
        }
        self.icon_button(
            c,
            [w - 36., top + 5., 28., 26.],
            ico::MINIMIZE,
            Action::Run(Cmd::Shell),
        );
        let rows = (((height - 42.) / 18.) as usize).min(term.rows() as usize);
        let cell = 13. * self.fonts.terminal_advance;
        let plain = term.screen();
        let mut lines = plain.lines();
        for i in 0..rows {
            let y = top + 39. + 18. * i as f32;
            let line = lines.next().unwrap_or_default();
            let link = slate_services::terminal::source_location(line).is_some();
            if link {
                c.hit([0., y, w, 18.], Action::TerminalLine(line.into()));
            }
            let runs = term.styled_row(i as u16, if link { p.blue } else { p.soft }, p.bg);
            for run in &runs {
                let x = 18. + run.column as f32 * cell;
                let width = run.cells as f32 * cell;
                if run.style.bg != p.bg {
                    c.rect(
                        x.floor(),
                        y,
                        (x + width).ceil() - x.floor(),
                        18.,
                        run.style.bg,
                    );
                }
                if run.style.underline {
                    c.rect(x, y + 16., width, 1., run.style.fg);
                }
            }
            for run in runs {
                let x = 18. + run.column as f32 * cell;
                let text = if self.fonts.nerd {
                    run.text
                } else {
                    run.text.chars().map(fallback_symbol).collect()
                };
                c.label(
                    [x, y - 1., w - x - 8.],
                    text,
                    self.fonts.terminal,
                    13.,
                    run.style.fg,
                );
            }
        }
        if self.term_focus && !term.ended && term.cursor_visible() {
            let (row, col) = term.cursor();
            if (row as usize) < rows {
                c.rect(
                    18. + col as f32 * cell,
                    top + 41. + 18. * row as f32,
                    1.5,
                    16.,
                    p.accent,
                );
            }
        }
    }
}

fn fallback_symbol(c: char) -> char {
    match c {
        '\u{e0b0}'..='\u{e0b1}' | '\u{e0b4}'..='\u{e0b5}' => '▶',
        '\u{e0b2}'..='\u{e0b3}' | '\u{e0b6}'..='\u{e0b7}' => '◀',
        '\u{e0a0}' => '⑂',
        '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10fffd}' => '•',
        _ => c,
    }
}
