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
        let rows = ((height - 42.) / 18.) as usize;
        for (i, line) in term.screen().lines().enumerate().take(rows) {
            let y = top + 40. + 18. * i as f32;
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
        if self.term_focus && !term.ended {
            let (row, col) = term.cursor();
            if (row as usize) < rows {
                c.rect(
                    18. + col as f32 * 13. * self.fonts.advance,
                    top + 41. + 18. * row as f32,
                    1.5,
                    16.,
                    p.accent,
                );
            }
        }
    }
}
