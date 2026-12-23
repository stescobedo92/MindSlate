use super::*;
use slate_services::lsp::SERVERS;

impl Workbench {
    pub(super) fn language_list(
        &self,
        c: &mut Canvas,
        p: Colors,
        x: f32,
        w: f32,
        y: f32,
        bottom: f32,
    ) {
        let target = self.server_target();
        let paused = self.session.lsp_paused;
        if self.catalog.blocked {
            c.label(
                [x + 16., y + 6., w - 82.],
                "LSP disabled by MINDSLATE_DISABLE_LSP",
                self.fonts.ui,
                12.,
                p.orange,
            );
        } else {
            self.button(
                c,
                [x + 10., y, w - 90., 28.],
                if paused {
                    "Resume automatic LSP"
                } else {
                    "Automatic LSP  ·  Pause"
                },
                Action::Run(Cmd::AutoLsp),
                !paused,
            );
        }
        self.icon_button(
            c,
            [x + w - 68., y, 32., 28.],
            ico::REFRESH,
            Action::Run(Cmd::RetryServer),
        );
        let mut top = y + 36.;
        c.label(
            [x + 16., top, w - 28.],
            self.lsp_label(),
            self.fonts.bold,
            14.,
            p.fg,
        );
        top += 25.;
        if self
            .language
            .client
            .as_ref()
            .is_some_and(|client| client.stable_fallback)
        {
            c.label(
                [x + 16., top, w - 28.],
                "Using rust-analyzer from stable",
                self.fonts.ui,
                12.,
                p.soft,
            );
            top += 23.;
        }
        if let Some(reason) = &self.language.failure {
            let width = w - 28.;
            let cols = (width / (self.fonts.advance * 12.)).max(1.) as usize;
            let height = 18. * (reason.width().div_ceil(cols).clamp(1, 6) as f32);
            c.put(
                x + 16.,
                top,
                width,
                height,
                Text::new(reason.clone(), self.fonts.mono, 12.)
                    .soft_wrap(true)
                    .with_color(rgb(p.orange))
                    .finish(),
            );
            top += height + 5.;
        } else if self.language.client.is_some() && !self.language.project_only {
            self.button(
                c,
                [x + 9., top, w - 18., 26.],
                "Show diagnostics",
                Action::Run(Cmd::Diagnostics),
                false,
            );
            top += 31.;
        }
        c.label(
            [x + 16., top, w - 26.],
            "Click a language to enable or disable automatic startup.",
            self.fonts.ui,
            12.,
            p.quiet,
        );
        top += 24.;
        let active = target.as_ref().map(|t| t.server);
        let mut entries = SERVERS.iter().enumerate().collect::<Vec<_>>();
        entries.sort_by_key(|(_, s)| (Some(*s) != active, !self.catalog.tools.contains_key(s.id)));
        for (i, s) in entries.into_iter().skip(self.panel_top) {
            if top + 43. > bottom {
                break;
            }
            let selected = Some(s) == active;
            let enabled = self.enabled(s);
            let state = if !enabled {
                "Off"
            } else if self.catalog.scanning() {
                "Checking"
            } else if !self.catalog.tools.contains_key(s.id) {
                "Missing"
            } else if selected && self.language.failure.is_some() {
                "Error"
            } else if selected && self.language.client.as_ref().is_some_and(|c| c.ready) {
                "Ready"
            } else {
                "Auto"
            };
            let b = [x + 8., top, w - 16., 42.];
            let hover = c.hit(b, Action::ToggleServer(i));
            if selected || hover {
                c.rounded(b, if hover { p.edge } else { p.tint }, 5.);
            }
            let (icon, fg) = file_icon(s.extensions[0], p);
            c.icon(x + 16., top + 12., 18., icon, fg);
            c.label(
                [x + 44., top + 2., w - 126.],
                s.name,
                self.fonts.bold,
                13.,
                p.fg,
            );
            c.label(
                [x + 44., top + 21., w - 56.],
                s.program,
                self.fonts.mono,
                11.,
                p.soft,
            );
            c.label(
                [x + w - 74., top + 4., 65.],
                state,
                self.fonts.ui,
                12.,
                match state {
                    "Missing" | "Error" => p.orange,
                    "Off" => p.quiet,
                    _ => p.accent,
                },
            );
            top += 44.;
        }
    }
}
