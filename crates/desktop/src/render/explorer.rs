use super::*;

impl Workbench {
    pub(super) fn sidebar_view(&self, c: &mut Canvas, p: Colors, bottom: f32) {
        let w = self.layout.x;
        c.rect(0., 81., w, bottom - 81., p.chrome);
        c.label(
            [15., 93., w - 85.],
            "EXPLORER",
            self.fonts.bold,
            11.,
            p.quiet,
        );
        self.icon_button(
            c,
            [w - 65., 86., 28., 26.],
            ico::REFRESH,
            Action::Run(Cmd::Refresh),
        );
        self.icon_button(
            c,
            [w - 35., 86., 28., 26.],
            ico::OPEN,
            Action::Run(Cmd::Folder),
        );
        let Some(tree) = &self.explorer else {
            self.control(
                c,
                [12., 136., w - 24., 32.],
                "Open folder",
                Some(ico::FOLDER),
                Action::Run(Cmd::Folder),
                true,
            );
            return;
        };
        let root = &self.session.root;
        c.hit([0., 119., w, 30.], Action::Side(root.clone(), true));
        c.icon(
            11.,
            126.,
            15.,
            if tree.root_open() {
                ico::DOWN
            } else {
                ico::RIGHT
            },
            p.soft,
        );
        c.label(
            [33., 124., w - 66.],
            root.file_name().unwrap_or_default().to_string_lossy(),
            self.fonts.bold,
            14.,
            p.fg,
        );
        self.icon_button(
            c,
            [w - 35., 120., 28., 26.],
            ico::CLOSE,
            Action::Run(Cmd::CloseFolder),
        );
        let n = ((bottom - 225.) / 27.) as usize;
        for (i, row) in tree.rows.iter().skip(self.side_top).take(n).enumerate() {
            let path = &row.entry.path;
            let y = 152. + 27. * i as f32;
            let left = (14. + 15. * row.depth as f32).min(w - 102.);
            let dir = row.entry.directory;
            let active = self.doc().path.as_deref() == Some(path.as_path());
            let b = [7., y, w - 14., 26.];
            let hover = c.hit(b, Action::Side(path.clone(), dir));
            if active || hover {
                c.rounded(b, if active { p.tint } else { p.edge }, 4.)
            }
            let (icon, color) = if dir {
                c.icon(
                    left,
                    y + 6.,
                    14.,
                    if row.expanded { ico::DOWN } else { ico::RIGHT },
                    p.soft,
                );
                (if row.expanded { ico::OPEN } else { ico::FOLDER }, p.orange)
            } else {
                path_icon(path, p)
            };
            c.icon(left + 18., y + 5., 16., icon, color);
            c.label(
                [left + 41., y + 3., w - left - 54.],
                path.file_name().unwrap_or_default().to_string_lossy(),
                self.fonts.ui,
                13.,
                if active { p.accent } else { p.soft },
            );
        }
        if tree.rows.is_empty() && tree.root_open() {
            c.label(
                [20., 158., w - 36.],
                if tree.loading() {
                    "Reading folder…"
                } else {
                    "Empty folder"
                },
                self.fonts.ui,
                13.,
                p.quiet,
            );
        }
        c.rect(15., bottom - 72., w - 30., 1., p.edge);
        let names = if self.scan.as_ref().is_some_and(|s| !s.names_ready) {
            "Finding files…".into()
        } else {
            let count = self.index.files.len();
            let unit = if count == 1 { "file" } else { "files" };
            format!("{count} {unit}      Ctrl + P")
        };
        self.button(
            c,
            [9., bottom - 65., w - 18., 26.],
            &names,
            Action::Run(Cmd::Files),
            false,
        );
        let symbols = if self.scan.is_some() {
            "Indexing symbols…".into()
        } else {
            let count = self.index.symbols.len();
            let unit = if count == 1 { "symbol" } else { "symbols" };
            format!("{count} {unit}      Ctrl + T")
        };
        self.button(
            c,
            [9., bottom - 35., w - 18., 26.],
            &symbols,
            Action::Run(Cmd::Symbols),
            false,
        );
    }
}
