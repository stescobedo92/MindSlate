//! Source Control is available from the status bar even on an untitled tab.
use super::*;
use crate::source_control::{Control, Page};
use slate_services::git::{Operation as Op, Repository};

fn execute(op: Op) -> Action {
    Action::Git(Control::Execute(op))
}
fn select(page: Page) -> Action {
    Action::Git(Control::Select(page))
}

impl Workbench {
    pub(super) fn git_footer(&self, c: &mut Canvas, p: Colors, x: &mut f32, y: f32) {
        let Some(repo) = &self.source.repository else {
            let width = (*x - 8.).clamp(0., 119.);
            *x -= width;
            if width >= 55. {
                self.control(
                    c,
                    [*x, y, width - 3., 27.],
                    if width < 110. {
                        "Git"
                    } else {
                        "Git   ·   Open"
                    },
                    Some(ico::BRANCH),
                    Action::Run(Cmd::GitOpen),
                    matches!(self.panel, Panel::Git),
                );
            }
            return;
        };
        let status = &repo.status;
        let count = status.changes.len();
        let short = if count == 0 {
            String::new()
        } else {
            format!("  ·  {count}")
        };
        let label = format!("{}{short}", status.branch);
        let width = (*x - 8.).clamp(0., 235.);
        *x -= width;
        if width < 32. {
            return;
        }
        let b = [*x, y, width - 3., 27.];
        let hot = c.hit(b, Action::Run(Cmd::GitOpen));
        if hot || matches!(self.panel, Panel::Git) {
            c.rounded(b, p.tint, 3.)
        }
        c.icon(
            *x + 6.,
            y + 6.,
            15.,
            ico::BRANCH,
            if count > 0 { p.orange } else { p.accent },
        );
        let sync = width > 175. && !status.upstream.is_empty();
        c.label(
            [*x + 28., y + 6., width - if sync { 108. } else { 32. }],
            label,
            self.fonts.ui,
            12.,
            p.fg,
        );
        if sync {
            for (dx, icon, n) in [
                (78., ico::DOWN, status.behind),
                (41., ico::UP, status.ahead),
            ] {
                c.icon(*x + width - dx, y + 7., 14., icon, p.soft);
                c.label(
                    [*x + width - dx + 15., y + 6., 22.],
                    n.to_string(),
                    self.fonts.ui,
                    12.,
                    p.soft,
                );
            }
        }
    }

    pub(super) fn source_control(
        &self,
        c: &mut Canvas,
        p: Colors,
        x: f32,
        w: f32,
        y: f32,
        bottom: f32,
    ) {
        let state = &self.source;
        self.icon_button(
            c,
            [x + w - 72., TOP + 5., 30., 27.],
            ico::REFRESH,
            select(state.page),
        );
        let Some(repo) = state.repository.as_ref() else {
            c.label(
                [x + 15., y, w - 28.],
                if state.busy {
                    "Working…"
                } else {
                    "Open or create a Git repository"
                },
                self.fonts.bold,
                14.,
                p.fg,
            );
            for (i, cmd) in [Cmd::GitClone, Cmd::GitInit, Cmd::Folder]
                .into_iter()
                .enumerate()
            {
                self.button(
                    c,
                    [x + 12., y + 35. + i as f32 * 36., w - 24., 30.],
                    cmd.info().1,
                    Action::Run(cmd),
                    i == 0,
                );
            }
            if let Some(e) = &state.error {
                c.label([x + 15., y + 150., w - 28.], e, self.fonts.ui, 12., p.red);
            }
            return;
        };
        let s = &repo.status;
        c.icon(x + 15., y + 3., 17., ico::BRANCH, p.accent);
        c.label(
            [x + 39., y, w - 135.],
            &s.branch,
            self.fonts.bold,
            15.,
            p.fg,
        );
        self.button(
            c,
            [x + w - 96., y - 2., 85., 26.],
            "Clone",
            Action::Run(Cmd::GitClone),
            false,
        );
        let tracking = if s.upstream.is_empty() {
            format!("{} changes   ·   No upstream", s.changes.len())
        } else {
            format!(
                "{}   ·   {} incoming    {} outgoing",
                s.upstream, s.behind, s.ahead
            )
        };
        c.label(
            [x + 16., y + 26., w - 30.],
            tracking,
            self.fonts.ui,
            12.,
            p.soft,
        );
        let mut top = y + 52.;
        let actions = if repo.remotes.is_empty() {
            [
                ("Add origin", Cmd::GitOrigin),
                ("New branch", Cmd::GitCreate),
                ("Stash", Cmd::GitStash),
            ]
        } else {
            [
                ("Fetch", Cmd::GitFetch),
                ("Pull", Cmd::GitPull),
                ("Push", Cmd::GitPush),
            ]
        };
        for (i, (name, cmd)) in actions.into_iter().enumerate() {
            let col = (w - 22.) / 3.;
            self.button(
                c,
                [x + 11. + i as f32 * col, top, col - 2., 27.],
                name,
                Action::Run(cmd),
                false,
            );
        }
        top += 34.;
        let tabs = [
            ("Changes", Page::Changes),
            ("Branches", Page::Branches),
            ("History", Page::History),
            ("Stashes", Page::Stashes),
        ];
        let narrow = w < 335.;
        let cols = if narrow { 2 } else { 4 };
        for (i, (name, page)) in tabs.into_iter().enumerate() {
            let col = (w - 20.) / cols as f32;
            self.button(
                c,
                [
                    x + 10. + (i % cols) as f32 * col,
                    top + (i / cols) as f32 * 30.,
                    col - 1.,
                    28.,
                ],
                name,
                select(page),
                page == state.page,
            );
        }
        top += if narrow { 66. } else { 36. };
        if repo.merging {
            self.button(
                c,
                [x + 12., top, w - 24., 28.],
                "Abort merge",
                Action::Run(Cmd::GitAbort),
                true,
            );
            top += 33.;
        }
        let message = if state.busy {
            "Working…"
        } else if s.changes.iter().any(|f| f.conflict) {
            "Conflict · Open each file, resolve, save and stage"
        } else {
            state.error.as_deref().unwrap_or(&state.message)
        };
        if !message.is_empty() {
            c.label(
                [x + 16., top + 1., w - 32.],
                message.lines().next().unwrap_or_default(),
                self.fonts.ui,
                12.,
                if state.error.is_some() {
                    p.orange
                } else {
                    p.accent
                },
            );
            top += 24.;
        }
        let controls: &[(&str, Cmd)] = match state.page {
            Page::Changes => &[
                ("Stage all", Cmd::GitStage),
                ("Unstage all", Cmd::GitUnstage),
                ("Commit", Cmd::GitCommit),
            ],
            Page::Branches => &[
                ("New branch", Cmd::GitCreate),
                ("Rename current", Cmd::GitRename),
            ],
            Page::Stashes => &[("Stash changes", Cmd::GitStash)],
            _ => &[],
        };
        for (i, (label, cmd)) in controls.iter().enumerate() {
            let col = (w - 22.) / controls.len() as f32;
            self.button(
                c,
                [x + 11. + i as f32 * col, top, col - 2., 28.],
                label,
                Action::Run(*cmd),
                *cmd == Cmd::GitCommit,
            );
        }
        if !controls.is_empty() {
            top += 35.;
        }
        c.rect(x + 12., top, w - 24., 1., p.edge);
        top += 8.;
        if state.len() == 0 {
            let label = match state.page {
                Page::Changes => "Working tree clean",
                Page::Branches => "No branches yet",
                Page::Stashes => "No stashed changes",
                Page::History => "No commits yet",
                Page::Detail => "No changes",
            };
            c.label([x + 16., top, w - 30.], label, self.fonts.ui, 13., p.quiet);
        }
        self.git_rows(c, p, repo, [x, w, top, bottom])
    }

    fn git_rows(&self, c: &mut Canvas, p: Colors, repo: &Repository, bounds: [f32; 4]) {
        let [x, w, mut y, bottom] = bounds;
        let page = self.source.page;
        for i in self.panel_top..self.source.len() {
            let h = match page {
                Page::Detail => 22.,
                Page::History => 82.,
                _ => 61.,
            };
            if y + h > bottom {
                break;
            }
            let b = [x + 9., y, w - 18., h - 3.];
            let label = |c: &mut Canvas, text: &str, action: Action, fg| {
                if c.hit(b, action) {
                    c.rounded(b, p.edge, 4.);
                }
                c.label([x + 17., y + 2., w - 34.], text, self.fonts.ui, 13., fg);
            };
            let commands = |c: &mut Canvas, options: Vec<(&str, Op)>| {
                let width = ((w - 22.) / options.len().max(1) as f32).min(124.);
                for (j, (name, op)) in options.into_iter().enumerate() {
                    self.button(
                        c,
                        [x + 10. + j as f32 * width, y + h - 31., width - 1., 25.],
                        name,
                        execute(op),
                        false,
                    );
                }
            };
            match page {
                Page::Changes => {
                    let change = &repo.status.changes[i];
                    let name = &change.path;
                    let fg = if change.conflict {
                        p.red
                    } else if change.unstaged() {
                        p.orange
                    } else {
                        p.accent
                    };
                    let action = if change.xy.contains('D') {
                        execute(Op::Patch(name.clone(), change.staged()))
                    } else {
                        Action::Git(Control::Open(name.clone()))
                    };
                    label(c, &format!("{}   {}", change.xy, name), action, fg);
                    let mut options = vec![];
                    if change.unstaged() {
                        options.push(("Stage", Op::Stage(Some(name.clone()))));
                    }
                    if change.staged() {
                        options.push(("Unstage", Op::Unstage(Some(name.clone()))));
                    }
                    if change.xy != "??" {
                        options.push(("Diff", Op::Patch(name.clone(), !change.unstaged())));
                    }
                    commands(c, options)
                }
                Page::Branches => {
                    let branch = &repo.branches[i];
                    let current = !branch.remote && branch.name == repo.status.branch;
                    let prefix = if current {
                        "Current"
                    } else if branch.remote {
                        "Remote"
                    } else {
                        "Local"
                    };
                    c.label(
                        [x + 17., y + 1., w - 32.],
                        format!("{prefix}  ·  {}", branch.name),
                        self.fonts.ui,
                        13.,
                        if current { p.accent } else { p.fg },
                    );
                    if !current {
                        let mut options = vec![
                            (
                                if branch.remote { "Track" } else { "Switch" },
                                Op::Switch(branch.clone()),
                            ),
                            ("Merge", Op::Merge(branch.name.clone())),
                        ];
                        if !branch.remote {
                            options.push(("Delete", Op::Delete(branch.name.clone())))
                        }
                        commands(c, options)
                    } else {
                        self.button(
                            c,
                            [x + 10., y + 28., 148., 26.],
                            "Rename branch",
                            Action::Run(Cmd::GitRename),
                            false,
                        );
                    }
                }
                Page::History => {
                    let rev = &repo.history[i];
                    label(c, &rev.subject, execute(Op::Show(rev.id.clone())), p.fg);
                    c.label(
                        [x + 17., y + 23., w - 32.],
                        format!("{}   {}", &rev.id[..7], rev.detail),
                        self.fonts.mono,
                        11.,
                        p.soft,
                    );
                    commands(
                        c,
                        vec![
                            ("Show", Op::Show(rev.id.clone())),
                            ("Cherry-pick", Op::CherryPick(rev.id.clone())),
                            ("Revert", Op::Revert(rev.id.clone())),
                        ],
                    )
                }
                Page::Stashes => {
                    label(c, &repo.stashes[i], execute(Op::StashPatch(i)), p.fg);
                    commands(
                        c,
                        vec![
                            ("Show", Op::StashPatch(i)),
                            ("Apply", Op::ApplyStash(i)),
                            ("Drop", Op::DropStash(i)),
                        ],
                    );
                }
                Page::Detail => {
                    let line = &self.source.detail[i];
                    let color = if line.starts_with('+') {
                        p.accent
                    } else if line.starts_with('-') {
                        p.red
                    } else if line.starts_with("@@") {
                        p.blue
                    } else {
                        p.fg
                    };
                    c.label([x + 15., y, w - 29.], line, self.fonts.mono, 12., color);
                }
            }
            y += h;
        }
    }
}
