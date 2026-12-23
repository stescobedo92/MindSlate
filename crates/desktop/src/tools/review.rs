use crate::{app::*, canvas::Action, commands::Cmd};
use anyhow::{Context, Result, bail, ensure};
use slate_editor::{Batch, Document, merge};
use std::path::PathBuf;

impl Workbench {
    pub fn panel_len(&self) -> usize {
        match &self.panel {
            Panel::List(_, rows) => rows.len(),
            Panel::Tree(tree) => tree.len(),
            Panel::Git => self.source.len(),
            Panel::Code => slate_services::lsp::SERVERS.len(),
            Panel::Table(rows) => rows.len(),
            Panel::Diff(diff) => diff.alignment.rows,
            _ => 0,
        }
    }
    pub fn compare(&mut self, cmd: Cmd) -> Result<()> {
        let mut right = self.doc().text();
        let (left, source, label) = match cmd {
            Cmd::Clipboard => (
                self.clip()?.get_text()?.replace("\r\n", "\n"),
                Source::Clipboard,
                "Clipboard".into(),
            ),
            Cmd::GitDiff | Cmd::Revert => (
                self.base.clone().context("No HEAD revision")?,
                Source::Git,
                "HEAD".into(),
            ),
            _ => {
                ensure!(self.docs.len() >= 2, "Open another document first");
                let i = (self.active + self.docs.len() - 1) % self.docs.len();
                let d = &self.docs[i];
                if cmd == Cmd::Semantic {
                    let ext = self.doc().extension();
                    right = slate_formats::canonical(&right, &ext)?;
                    (
                        slate_formats::canonical(&d.text(), &ext)?,
                        Source::Semantic,
                        "Semantic · read only".into(),
                    )
                } else {
                    (d.text(), Source::Tab(i), d.title().to_owned())
                }
            }
        };
        let mut diff = Comparison::new(left, right, label, source);
        if cmd == Cmd::Revert {
            diff.current = diff
                .blocks
                .iter()
                .position(|b| b.new.contains(&self.doc().row()) || b.new.start == self.doc().row())
                .context("Place cursor on a change")?;
        }
        self.panel = Panel::Diff(diff);
        self.position_diff();
        if cmd == Cmd::Revert {
            self.review_action(Action::Merge(true))?;
            self.panel = Panel::None
        }
        Ok(())
    }
    pub fn dirty_paths(&self) -> Vec<PathBuf> {
        self.docs
            .iter()
            .filter(|d| d.dirty())
            .filter_map(|d| d.path.clone())
            .collect()
    }
    pub fn reload_batch(&mut self, plan: &Batch) -> Result<()> {
        for c in &plan.0 {
            if let Some(d) = self
                .docs
                .iter_mut()
                .find(|d| d.path.as_ref() == Some(&c.path))
            {
                let pos = d.cursor();
                let mut fresh = Document::open(&c.path)?;
                fresh.label = d.label.take();
                *d = fresh;
                d.go(pos, false)
            }
        }
        self.activate(self.active);
        self.git_refresh();
        self.rescan();
        Ok(())
    }
    pub fn show_batch(&mut self, plan: Batch) {
        self.plan = plan;
        self.file = 0;
        if self.plan.0.is_empty() {
            self.status = "No changes".into();
            self.panel = Panel::None;
            return;
        }
        self.status = format!("Review {} files", self.plan.0.len());
        self.show_file();
    }
    fn show_file(&mut self) {
        let c = &self.plan.0[self.file];
        let label = c
            .path
            .strip_prefix(&self.session.root)
            .unwrap_or(&c.path)
            .display()
            .to_string();
        self.panel = Panel::Diff(Comparison::new(
            c.before.clone(),
            c.after.clone(),
            label,
            Source::Batch,
        ));
        self.position_diff()
    }
    pub(crate) fn pan_review(&mut self, by: isize) {
        let Panel::Diff(diff) = &mut self.panel else {
            return;
        };
        let available =
            (self.layout.split - self.layout.x).min(self.layout.end - self.layout.split) - 54.;
        let columns = (available / self.layout.cell.max(1.)) as usize;
        // Bound work by the visible rows even when the file is very large.
        let mut limit = 0;
        for (side, text) in [&diff.left, &diff.right].into_iter().enumerate() {
            for row in self.panel_top..(self.panel_top + self.layout.rows).min(diff.alignment.rows)
            {
                if let Some((_, line, _)) = diff.alignment.line(side, row, text) {
                    limit = limit.max(
                        line.chars()
                            .take(diff.column + columns + 16)
                            .map(|ch| if ch == '\t' { 4usize } else { 1 })
                            .sum::<usize>(),
                    );
                }
            }
        }
        diff.column = diff
            .column
            .saturating_add_signed(by)
            .min(limit.saturating_sub(columns));
    }

    pub(crate) fn position_diff(&mut self) {
        if let Panel::Diff(diff) = &mut self.panel {
            diff.column = 0;
            self.panel_top = diff.alignment.start(diff.current).saturating_sub(4)
        }
    }
    pub fn review_action(&mut self, action: Action) -> Result<()> {
        let Panel::Diff(diff) = &mut self.panel else {
            return Ok(());
        };
        if matches!(action, Action::File(_) | Action::Exclude | Action::Apply) {
            ensure!(
                matches!(diff.source, Source::Batch) && self.file < self.plan.0.len(),
                "Reopen the replacement preview"
            );
        }
        match action {
            Action::Hunk(by) => {
                diff.current = cycle(diff.current, by, diff.blocks.len());
                self.position_diff();
            }
            Action::File(by) => {
                self.file = cycle(self.file, by, self.plan.0.len());
                self.show_file()
            }
            Action::Exclude => {
                let c = &mut self.plan.0[self.file];
                c.included = !c.included;
            }
            Action::Apply => {
                let count = self.plan.0.iter().filter(|c| c.included).count();
                ensure!(count != 0, "No files selected");
                if !Self::ask(&format!("Apply reviewed changes to {count} files on disk?")) {
                    return Ok(());
                }
                let inverse = self.plan.apply(&self.session.root, &self.dirty_paths())?;
                self.inverse = Some(inverse);
                let plan = std::mem::take(&mut self.plan);
                // Reload can fail if a file disappears after the write.
                self.panel = Panel::None;
                let changes = Batch(plan.0.into_iter().filter(|c| c.included).collect());
                self.reload_batch(&changes)?;
                self.status = format!("Updated {count} files · Undo last batch available")
            }
            Action::Merge(right) => {
                let b = diff.blocks.get(diff.current).context("No changes")?;
                ensure!(
                    !matches!(
                        diff.source,
                        Source::Semantic | Source::Batch | Source::Changes { .. }
                    ),
                    "Review only"
                );
                if right {
                    let next = merge(&diff.right, b.new.clone(), &diff.left, b.old.clone());
                    self.docs[self.active].replace(&next);
                    diff.right = next;
                } else if let Source::Tab(i) = diff.source {
                    let next = merge(&diff.left, b.old.clone(), &diff.right, b.new.clone());
                    self.docs[i].replace(&next);
                    diff.left = next;
                } else {
                    bail!("Source is read only")
                }
                diff.blocks = slate_editor::blocks(&diff.left, &diff.right);
                diff.alignment =
                    slate_editor::Alignment::new(&diff.left, &diff.right, &diff.blocks);
                diff.current = diff.current.min(diff.blocks.len().saturating_sub(1));
                self.position_diff();
            }
            _ => {}
        }
        Ok(())
    }
}
fn cycle(index: usize, by: isize, len: usize) -> usize {
    (index as isize + by).rem_euclid(len.max(1) as isize) as usize
}
