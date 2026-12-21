//! Source Control uses SVG tools with one hit target and tooltip per action.
use super::*;
use crate::source_control::{Control, Page};
use slate_services::git::{Operation as Op, Repository, Review};

fn execute(op: Op) -> Action {
    Action::Git(Control::Execute(op))
}
fn select(page: Page) -> Action {
    Action::Git(Control::Select(page))
}

mod toolbar;
use toolbar::{Tool, toolbar};

impl Workbench {
    pub(super) fn git_footer(&self, c: &mut Canvas, p: Colors, x: &mut f32, y: f32) {
        let Some(repo) = &self.source.repository else {
            let width = (*x - 8.).clamp(0., 37.);
            *x -= width;
            if width >= 28. {
                Tool::command(ico::BRANCH, Cmd::GitOpen).paint(
                    c,
                    p,
                    [*x, y, width - 3., 27.],
                    self.panel.source_control(),
                );
            }
            return;
        };
        let status = &repo.status;
        let count = self.source.change_count();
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
        if hot || self.panel.source_control() {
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
        let right = x + w - 9.;
        Tool {
            icon: ico::REFRESH,
            tip: "Refresh Source Control",
            action: select(state.page),
        }
        .paint(c, p, [x + w - 72., TOP + 5., 30., 27.], false);

        let Some(repo) = state.repository.as_ref() else {
            c.label(
                [x + 15., y, w - 28.],
                if state.busy {
                    "Working…"
                } else {
                    "No repository open"
                },
                self.fonts.bold,
                14.,
                p.fg,
            );
            toolbar(
                c,
                p,
                x + 108.,
                y + 30.,
                [
                    Tool::command(ico::CLONE, Cmd::GitClone),
                    Tool::command(ico::NEW_BRANCH, Cmd::GitInit),
                    Tool::command(ico::OPEN, Cmd::Folder),
                ],
            );
            if let Some(error) = &state.error {
                for (i, line) in error.lines().enumerate() {
                    let top = y + 66. + i as f32 * 21.;
                    if top + 20. > bottom {
                        break;
                    }
                    c.label([x + 15., top, w - 28.], line, self.fonts.ui, 12., p.red);
                }
            }
            return;
        };
        let s = &repo.status;
        let narrow = w < 302.;
        let actions = if repo.remotes.is_empty() {
            [
                (ico::REMOTE, Cmd::GitOrigin),
                (ico::NEW_BRANCH, Cmd::GitCreate),
                (ico::STASH_ADD, Cmd::GitStash),
            ]
        } else {
            [
                (ico::FETCH, Cmd::GitFetch),
                (ico::PULL, Cmd::GitPull),
                (ico::PUSH, Cmd::GitPush),
            ]
        };
        let tools_y = if narrow { y + 48. } else { y - 3. };
        let left = toolbar(
            c,
            p,
            right,
            tools_y,
            actions.map(|(icon, cmd)| Tool::command(icon, cmd)),
        );
        c.rect(left - 6., tools_y + 5., 1., 16., p.edge);
        Tool::command(ico::CLONE, Cmd::GitClone).paint(
            c,
            p,
            [left - 42., tools_y, 30., 26.],
            false,
        );
        c.icon(x + 15., y + 2., 18., ico::BRANCH, p.accent);
        c.label(
            [x + 41., y, if narrow { w - 52. } else { w - 195. }],
            &s.branch,
            self.fonts.bold,
            15.,
            p.fg,
        );
        if s.upstream.is_empty() {
            c.label(
                [x + 16., y + 25., w - 30.],
                "No upstream",
                self.fonts.ui,
                12.,
                p.quiet,
            );
        } else {
            c.label(
                [x + 16., y + 25., w - 113.],
                &s.upstream,
                self.fonts.ui,
                12.,
                p.soft,
            );
            for (dx, icon, count) in [(87., ico::PULL, s.behind), (42., ico::PUSH, s.ahead)] {
                c.icon(right - dx, y + 26., 14., icon, p.quiet);
                c.label(
                    [right - dx + 18., y + 25., 26.],
                    count.to_string(),
                    self.fonts.ui,
                    12.,
                    p.soft,
                );
            }
        }

        let mut top = y + if narrow { 82. } else { 51. };
        let tabs = [
            (Page::Changes, ico::CHANGES, "Changes"),
            (Page::Branches, ico::FORK, "Branches"),
            (Page::History, ico::HISTORY, "History"),
            (Page::Stashes, ico::STASH, "Stashes"),
        ];
        let col = (w - 20.) / 4.;
        let mut title = "Details";
        c.rect(x + 10., top + 34., w - 20., 1., p.edge);
        for (i, (page, icon, tip)) in tabs.into_iter().enumerate() {
            let active = page == state.page;
            let left = x + 10. + i as f32 * col;
            Tool {
                icon,
                tip,
                action: select(page),
            }
            .paint(c, p, [left, top, col - 2., 30.], active);
            if active {
                title = tip;
                c.rect(left, top + 33., col - 2., 2., p.accent);
            }
        }
        top += 43.;
        let mut controls = match state.page {
            Page::Changes => vec![
                Tool::command(ico::STAGE_ALL, Cmd::GitStage),
                Tool::command(ico::UNSTAGE_ALL, Cmd::GitUnstage),
                Tool::command(ico::COMMIT, Cmd::GitCommit),
            ],
            Page::Branches => vec![
                Tool::command(ico::NEW_BRANCH, Cmd::GitCreate),
                Tool::command(ico::PENCIL, Cmd::GitRename),
            ],
            Page::Stashes => vec![Tool::command(ico::STASH_ADD, Cmd::GitStash)],
            _ => Vec::new(),
        };
        if repo.merging {
            controls.push(Tool::command(ico::ABORT, Cmd::GitAbort));
        }
        let left = toolbar(c, p, right, top, controls);
        let checking = state.page == Page::Changes && state.len() == 0 && state.checking_changes();
        let heading = if state.review.is_some() {
            "Comparing…".to_owned()
        } else if checking || state.page == Page::Detail || left - x < 110. {
            title.to_owned()
        } else {
            format!("{title}   ·   {}", state.len())
        };
        c.label(
            [x + 15., top + 3., left - x - 16.],
            heading,
            self.fonts.bold,
            13.,
            p.fg,
        );
        top += 33.;
        let conflict = s.changes.iter().any(|f| f.conflict);
        let message = if state.busy {
            "Working…"
        } else if conflict {
            "Conflict · Resolve, save and stage each file"
        } else if state.page == Page::Detail {
            ""
        } else {
            state.error.as_deref().unwrap_or(&state.message)
        };
        if !message.is_empty() && top + 23. < bottom {
            let text = message.lines().next().unwrap_or_default();
            let text = if narrow {
                text.split_once(" · ").map_or(text, |(short, _)| short)
            } else {
                text
            };
            c.label(
                [x + 15., top, w - 26.],
                text,
                self.fonts.ui,
                12.,
                if conflict || state.error.is_some() {
                    p.orange
                } else {
                    p.accent
                },
            );
            top += 24.;
        }
        if state.len() == 0 && top + 24. <= bottom {
            let label = match state.page {
                Page::Changes if checking => "Checking for changes…",
                Page::Changes => "Working tree clean",
                Page::Branches => "No branches yet",
                Page::Stashes => "No stashed changes",
                Page::History => "No commits yet",
                Page::Detail => "No changes",
            };
            c.label([x + 15., top, w - 30.], label, self.fonts.ui, 13., p.quiet);
        }
        self.git_rows(c, p, repo, [x, w, top, bottom])
    }

    fn git_rows(&self, c: &mut Canvas, p: Colors, repo: &Repository, bounds: [f32; 4]) {
        let [x, w, mut y, bottom] = bounds;
        let right = x + w - 9.;
        let page = self.source.page;
        for i in self.source.top..self.source.len() {
            let compact = w < 285. || (page == Page::Changes && w < 350.);
            let h = match page {
                Page::Detail => 22.,
                Page::History => 59.,
                _ if compact => 61.,
                _ => 36.,
            };
            if y + h > bottom {
                break;
            }
            let top = y + if compact && h > 36. { 29. } else { 4. };
            let row_target = |c: &mut Canvas, action| {
                let area = [x + 8., y, w - 16., h - 2.];
                if c.hit(area, action) {
                    c.rounded(area, p.edge, 4.);
                }
            };
            let name_width = |left: f32| if compact { w - 54. } else { left - x - 48. };
            match page {
                Page::Changes => {
                    let Some(row) = self.source.change(i) else {
                        break;
                    };
                    let name = row.name;
                    let mut tools = Vec::new();
                    let compare = |staged| {
                        Action::Git(Control::Compare(Review::new(
                            name,
                            row.disk,
                            row.buffer.is_some(),
                            staged,
                        )))
                    };
                    if let Panel::Diff(diff) = &self.panel
                        && diff.label == name
                    {
                        c.rounded([x + 8., y, w - 16., h - 2.], p.tint, 4.);
                    }
                    row_target(c, compare(false));
                    if let Some(path) = row.buffer {
                        tools.push(Tool {
                            icon: ico::SAVE,
                            tip: "Save file",
                            action: Action::Git(Control::Save(path.clone())),
                        });
                    }
                    if let Some(change) = row.disk {
                        tools.push(Tool {
                            icon: ico::DIFF,
                            tip: if change.staged() {
                                "Compare staged changes"
                            } else {
                                "Compare changes"
                            },
                            action: compare(change.staged()),
                        });
                        if change.unstaged() && row.buffer.is_none() {
                            tools.push(Tool::operation(
                                ico::PLUS,
                                "Stage file",
                                Op::Stage(Some(name.into())),
                            ));
                        }
                        if change.staged() {
                            tools.push(Tool::operation(
                                ico::MINIMIZE,
                                "Unstage file",
                                Op::Unstage(Some(name.into())),
                            ));
                        }
                    }
                    let left = toolbar(c, p, right, top, tools);
                    let (icon, tint) = path_icon(std::path::Path::new(name), p);
                    c.icon(x + 15., y + 9., 16., icon, tint);
                    let mut edge = if compact { right } else { left - 3. };
                    if let Some(change) = row.disk {
                        let fg = if change.conflict {
                            p.red
                        } else if change.unstaged() {
                            p.orange
                        } else {
                            p.accent
                        };
                        edge -= 24.;
                        c.label(
                            [edge, y + 8., 24.],
                            change.xy.replace('.', ""),
                            self.fonts.mono,
                            12.,
                            fg,
                        );
                    }
                    if row.buffer.is_some() {
                        edge -= 72.;
                        c.rounded([edge, y + 6., 64., 22.], p.edge, 5.);
                        c.label(
                            [edge + 8., y + 8., 55.],
                            "Unsaved",
                            self.fonts.ui,
                            12.,
                            p.orange,
                        );
                    }
                    c.label(
                        [x + 39., y + 7., edge - x - 43.],
                        name,
                        self.fonts.ui,
                        13.,
                        p.fg,
                    );
                }
                Page::Branches => {
                    let branch = &repo.branches[i];
                    let current = !branch.remote && branch.name == repo.status.branch;
                    let tools = if current {
                        vec![Tool::command(ico::PENCIL, Cmd::GitRename)]
                    } else {
                        let mut tools = vec![
                            Tool::operation(
                                ico::SWITCH,
                                if branch.remote {
                                    "Track branch"
                                } else {
                                    "Switch branch"
                                },
                                Op::Switch(branch.clone()),
                            ),
                            Tool::operation(
                                ico::MERGE,
                                "Merge into current branch",
                                Op::Merge(branch.name.clone()),
                            ),
                        ];
                        if !branch.remote {
                            tools.push(Tool::operation(
                                ico::TRASH,
                                "Delete merged branch",
                                Op::Delete(branch.name.clone()),
                            ));
                        }
                        tools
                    };
                    let left = toolbar(c, p, right, top, tools);
                    let (icon, fg) = if current {
                        (ico::CHECK, p.accent)
                    } else if branch.remote {
                        (ico::FETCH, p.blue)
                    } else {
                        (ico::BRANCH, p.soft)
                    };
                    c.icon(x + 15., y + 9., 16., icon, fg);
                    c.label(
                        [x + 39., y + 7., name_width(left)],
                        &branch.name,
                        self.fonts.ui,
                        13.,
                        fg,
                    );
                }
                Page::History => {
                    let rev = &repo.history[i];
                    row_target(c, execute(Op::Show(rev.id.clone())));
                    let left = toolbar(
                        c,
                        p,
                        right,
                        top,
                        [
                            Tool::operation(ico::EYE, "Show commit", Op::Show(rev.id.clone())),
                            Tool::operation(
                                ico::CHERRY_PICK,
                                "Cherry-pick commit",
                                Op::CherryPick(rev.id.clone()),
                            ),
                            Tool::operation(ico::UNDO, "Revert commit", Op::Revert(rev.id.clone())),
                        ],
                    );
                    c.icon(x + 15., y + 8., 17., ico::COMMIT, p.accent);
                    c.label(
                        [x + 39., y + 7., name_width(left)],
                        &rev.subject,
                        self.fonts.ui,
                        13.,
                        p.fg,
                    );
                    c.label(
                        [
                            x + 39.,
                            y + 31.,
                            if compact { left - x - 41. } else { w - 51. },
                        ],
                        format!("{}   {}", &rev.id[..7], rev.detail),
                        self.fonts.mono,
                        11.,
                        p.quiet,
                    );
                }
                Page::Stashes => {
                    row_target(c, execute(Op::StashPatch(i)));
                    let left = toolbar(
                        c,
                        p,
                        right,
                        top,
                        [
                            Tool::operation(ico::EYE, "Show stash", Op::StashPatch(i)),
                            Tool::operation(ico::CHECK, "Apply stash", Op::ApplyStash(i)),
                            Tool::operation(ico::TRASH, "Drop stash", Op::DropStash(i)),
                        ],
                    );
                    c.icon(x + 15., y + 9., 16., ico::STASH, p.blue);
                    c.label(
                        [x + 39., y + 7., name_width(left)],
                        &repo.stashes[i],
                        self.fonts.ui,
                        13.,
                        p.fg,
                    );
                }
                Page::Detail => {
                    let line = &self.source.detail[i];
                    let color = if self.source.error.is_some() {
                        p.orange
                    } else if line.starts_with('+') {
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
