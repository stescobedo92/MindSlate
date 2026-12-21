//! Git work runs outside the window thread. Each result belongs to one
//! folder. Only explicit UI actions may change refs, the index or files.
mod changes;
mod review;

use crate::{
    app::{Mode, Panel, Prompt, Workbench},
    commands::Cmd,
};
use anyhow::{Context, Result, ensure};
use slate_editor::Document;
use slate_services::git::{Operation, Repository, Review, Status};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Changes,
    Branches,
    History,
    Stashes,
    Detail,
}

#[derive(Clone, Debug)]
pub enum Control {
    Select(Page),
    Execute(Operation),
    Compare(Review),
    Edit,
    Hide,
    Save(PathBuf),
}

struct Response {
    repo: Result<Repository>,
    files: Result<BTreeMap<PathBuf, String>>,
    operation: Option<(Operation, Result<String>)>,
}
#[derive(Default)]
pub struct SourceControl {
    pub folder: PathBuf,
    pub repository: Option<Repository>,
    pub page: Page,
    pub top: usize,
    pub hide_in_review: bool,
    pub review: Option<mpsc::Receiver<Result<review::Loaded>>>,
    pub detail: Vec<String>,
    pub busy: bool,
    pub error: Option<String>,
    pub message: String,
    pending: Option<mpsc::Receiver<Response>>,
    buffers: changes::Buffers,
    last_snapshot: Option<Instant>,
    last_status: Option<Instant>,
    status: Option<mpsc::Receiver<Result<Status>>>,
}
impl SourceControl {
    pub fn change_count(&self) -> usize {
        self.repository
            .as_ref()
            .map_or(0, |r| self.buffers.len(&r.status.changes))
    }
    pub fn change(&self, i: usize) -> Option<changes::Row<'_>> {
        self.buffers
            .row(&self.repository.as_ref()?.status.changes, i)
    }
    pub fn checking_changes(&self) -> bool {
        self.last_status.is_none()
    }
    fn invalidate(&mut self) {
        self.review = None;
        self.last_snapshot = None;
        self.last_status = None;
        self.status = None;
    }
    fn stale(&self, response: &Response) -> bool {
        self.last_snapshot.is_none() && response.operation.is_none()
    }
    fn sync_buffers(&mut self, docs: &[Document]) {
        if let Some(repo) = &self.repository {
            self.buffers.sync(docs, &repo.status.changes);
        }
    }
    pub fn len(&self) -> usize {
        if self.page == Page::Detail {
            return self.detail.len();
        }
        let Some(r) = &self.repository else { return 0 };
        match self.page {
            Page::Changes => self.change_count(),
            Page::History => r.history.len(),
            Page::Stashes => r.stashes.len(),
            Page::Branches => r.branches.len(),
            Page::Detail => self.detail.len(),
        }
    }
    /// Poll only porcelain while Changes is visible. A new snapshot or
    /// explicit operation always drops the previous status receiver.
    fn poll_status(&mut self) -> bool {
        let Some(repo) = &mut self.repository else {
            return false;
        };
        if let Some(rx) = &self.status {
            if let Ok(result) = rx.try_recv() {
                self.status = None;
                self.last_status = Some(Instant::now());
                if let Ok(status) = result {
                    if repo.status == status {
                        return false;
                    }
                    repo.status = status;
                } else {
                    self.last_snapshot = None;
                }
                return true;
            }
        } else if self
            .last_status
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
        {
            let root = repo.root.clone();
            let (tx, rx) = mpsc::channel();
            self.status = Some(rx);
            thread::spawn(move || {
                let _ = tx.send(Repository::read_status(&root));
            });
        }
        false
    }
    fn start(
        &mut self,
        folder: PathBuf,
        full: bool,
        operation: Option<Operation>,
        docs: &[Document],
    ) {
        if self.busy {
            return;
        }
        if self.folder != folder {
            let page = self.page;
            *self = Self {
                page,
                ..Self::default()
            };
        }
        // Record the request at dispatch, so saves during a read still
        // invalidate it and trigger a fresh snapshot when it completes.
        self.last_snapshot = Some(Instant::now());
        self.status = None;
        self.busy = operation.is_some();
        if self.busy {
            self.message = "Working…".into();
        }
        self.error = None;
        self.folder = folder.clone();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let root = match (&operation, &self.repository) {
            (Some(Operation::Init), _) | (_, None) => folder.clone(),
            (_, Some(repo)) => repo.root.clone(),
        };
        let paths: Vec<_> = docs.iter().filter_map(|d| d.path.clone()).collect();
        thread::spawn(move || {
            let operation = operation.map(|op| {
                let result = op.execute(&root);
                (op, result)
            });
            let repo = Repository::read(&folder, full);
            let files = match &repo {
                Ok(repo) => repo.editor_files(&paths),
                Err(_) => Ok(BTreeMap::new()),
            };
            let _ = tx.send(Response {
                repo,
                files,
                operation,
            });
        });
    }
}

impl Workbench {
    fn git_folder(&self) -> Option<PathBuf> {
        if self.explorer.is_some() {
            Some(self.session.root.clone())
        } else {
            self.doc().path.as_ref()?.parent().map(Path::to_owned)
        }
    }
    pub fn git_refresh(&mut self) {
        self.source.invalidate();
    }
    pub fn git_buffers_changed(&mut self) {
        self.source.sync_buffers(&self.docs);
        if self.source.page == Page::Changes {
            self.source.top = self.source.top.min(self.source.len().saturating_sub(1));
        }
    }
    pub fn git_tick(&mut self) -> bool {
        let folder = self.git_folder().unwrap_or_default();
        let full = self.panel.source_control();
        if !self.source.busy && folder != self.source.folder {
            self.source = SourceControl::default();
        }
        if !full {
            self.source.review = None;
        } else if self.poll_review() {
            return true;
        }
        if let Some(response) = self.source.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            if folder != self.source.folder {
                // The user changed projects while Git was running. A delayed
                // clone must never replace the newly selected workspace.
                self.source = SourceControl::default();
                return true;
            }
            self.source.pending = None;
            if self.source.stale(&response) {
                // An edit was saved while the worker was reading the old
                // file. Drop that result before it can overwrite the new view.
                self.source.start(folder, full, None, &self.docs);
                return false;
            }
            self.source.last_status = self.source.last_snapshot.map(|_| Instant::now());
            self.source.busy = false;
            match response.files {
                Ok(files) => self.source.buffers.files = files,
                Err(e) => self.source.error = Some(format!("Cannot check open files · {e}")),
            }
            match response.repo {
                Ok(repo) => self.source.repository = Some(repo),
                Err(err) => {
                    self.source.repository = None;
                    if !err.to_string().contains("not a git repository") {
                        self.source.error = Some(err.to_string());
                    }
                }
            }
            self.git_buffers_changed();
            if let Some((op, result)) = response.operation {
                let root = self
                    .source
                    .repository
                    .as_ref()
                    .map(|r| r.root.clone())
                    .unwrap_or_else(|| folder.clone());
                if op.updates_files() && self.source.folder == folder {
                    self.reload_worktree(&root);
                }
                match result {
                    Err(e) => {
                        self.source.message.clear();
                        let message = e.to_string();
                        self.source.detail = message.lines().map(String::from).collect();
                        self.source.error = Some(message.clone());
                        if self
                            .source
                            .repository
                            .as_ref()
                            .is_some_and(|r| r.status.changes.iter().any(|c| c.conflict))
                        {
                            self.source.page = Page::Changes;
                        } else {
                            self.source.page = Page::Detail;
                        }
                        self.report(format!("Git · {message}"));
                    }
                    Ok(output) if op.preview() => {
                        self.source.detail = output.lines().map(String::from).collect();
                        self.source.page = Page::Detail;
                        self.source.message = if output.is_empty() {
                            "No changes".into()
                        } else {
                            "Patch".into()
                        };
                    }
                    Ok(output) => {
                        if let Operation::Clone { destination, .. } = op {
                            self.workspace(&destination);
                            self.report(
                                output
                                    .lines()
                                    .next()
                                    .filter(|line| line.starts_with("Cloned via"))
                                    .unwrap_or("Cloned repository"),
                            );
                            return true;
                        }
                        let message = output
                            .lines()
                            .next()
                            .filter(|s| !s.is_empty())
                            .unwrap_or(match op {
                                Operation::Fetch => "Fetched remote changes",
                                Operation::Push => "Pushed changes",
                                _ => "Git operation completed",
                            })
                            .to_owned();
                        self.source.message = message.clone();
                        self.status = message;
                        if matches!(op, Operation::Fetch | Operation::Pull | Operation::Push)
                            && self.source.page == Page::Detail
                        {
                            self.source.detail.clear();
                            self.source.page = Page::Changes;
                        }
                        if matches!(op, Operation::Commit(_) | Operation::Init) {
                            self.reload_head();
                            self.source.page = Page::Changes;
                        }
                    }
                }
                self.source.top = 0;
            }
            return true;
        }
        if self.source.pending.is_none()
            && !folder.as_os_str().is_empty()
            && self
                .source
                .last_snapshot
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(if full { 10 } else { 25 }))
        {
            self.source.start(folder, full, None, &self.docs);
        } else if full
            && self.source.page == Page::Changes
            && self.source.pending.is_none()
            && self.source.poll_status()
        {
            self.git_buffers_changed();
            return true;
        }
        false
    }

    fn reload_worktree(&mut self, root: &Path) {
        for doc in &mut self.docs {
            if doc.dirty() {
                continue;
            }
            let Some(path) = doc.path.as_ref().filter(|p| p.starts_with(root)) else {
                continue;
            };
            if let Ok(mut fresh) = Document::open(path) {
                if !doc.same_disk(&fresh) {
                    fresh.go(doc.cursor(), false);
                    fresh.label = doc.label.take();
                    *doc = fresh;
                }
            } else if !path.exists() {
                let mut scratch = Document::default();
                scratch.replace(&doc.text());
                let _ = scratch.rename_tab(doc.title());
                *doc = scratch;
            }
        }
        self.reload_head();
        self.language = Default::default();
        self.job = None;
        if self.explorer.is_some() {
            self.rescan();
        }
        self.reveal();
    }
    pub fn git_page(&mut self, page: Page) {
        self.panel = Panel::Git;
        self.source.top = 0;
        self.source.page = page;
        self.source.review = None;
        self.term_focus = false;
        if let Some(folder) = self.git_folder() {
            self.source.start(folder, true, None, &self.docs);
        }
    }
    pub fn git_action(&mut self, button: Control) -> Result<()> {
        match button {
            Control::Select(p) => self.git_page(p),
            Control::Compare(plan) => self.compare_change(plan)?,
            Control::Edit => {
                if let Panel::Diff(diff) = &self.panel
                    && self.panel.git_review()
                {
                    let row = diff.blocks.get(diff.current).map(|b| b.new.start);
                    self.source.review = None;
                    self.panel = Panel::Git;
                    if let Some(row) = row {
                        self.jump(row);
                    }
                }
            }
            Control::Hide => {
                self.source.review = None;
                self.source.hide_in_review = true;
            }
            Control::Save(ref path) => {
                self.term_focus = false;
                let i = self
                    .docs
                    .iter()
                    .position(|d| d.path.as_ref() == Some(path))
                    .context("The document is no longer open")?;
                if self.active != i || self.panel.git_review() {
                    self.activate(i);
                }
                if self.doc().dirty() {
                    self.save(false)?;
                }
            }
            Control::Execute(op) => self.git_execute(op)?,
        }
        Ok(())
    }
    pub fn git_command(&mut self, cmd: Cmd) -> Result<()> {
        use Cmd::*;
        use Operation::*;
        match cmd {
            GitOpen => self.git_page(Page::Changes),
            GitBranches | GitMerge => self.git_page(Page::Branches),
            GitHistory => self.git_page(Page::History),
            GitStashes => self.git_page(Page::Stashes),
            GitCommit | GitCreate | GitClone | GitRename | GitOrigin => {
                self.prompt = Some(Prompt::new(Mode::Command(cmd)));
            }
            _ => self.git_execute(match cmd {
                GitInit => Init,
                GitFetch => Fetch,
                GitPull => Pull,
                GitPush => Push,
                GitStage => Stage(None),
                GitUnstage => Unstage(None),
                GitStash => Stash,
                GitAbort => AbortMerge,
                _ => anyhow::bail!("Unknown Git action"),
            })?,
        }
        Ok(())
    }
    pub fn git_input(&mut self, cmd: Cmd, value: &str) -> Result<()> {
        let value = value.trim();
        ensure!(!value.is_empty(), "Enter a value");
        let op = match cmd {
            Cmd::GitClone => {
                let Some(parent) = rfd::FileDialog::new()
                    .set_title("Choose the parent folder for the clone")
                    .set_directory(self.directory())
                    .pick_folder()
                else {
                    return Ok(());
                };
                let name = value
                    .trim_end_matches(['/', '\\'])
                    .rsplit(['/', '\\', ':'])
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(".git");
                ensure!(
                    !matches!(name, "" | "." | "..") && !name.contains(['?', '#']),
                    "Expected a repository name"
                );
                Operation::Clone {
                    source: value.into(),
                    destination: parent.join(name),
                }
            }
            Cmd::GitCommit => Operation::Commit(value.into()),
            Cmd::GitCreate => Operation::Create(value.into()),
            Cmd::GitRename => Operation::Rename(value.into()),
            Cmd::GitOrigin => Operation::AddRemote(value.into()),
            _ => anyhow::bail!("Unknown Git prompt"),
        };
        self.git_execute(op)
    }
    pub fn git_execute(&mut self, op: Operation) -> Result<()> {
        use Operation::*;
        ensure!(!self.source.busy, "Another Git operation is running");
        let folder = self.git_folder().unwrap_or_default();
        let root = self.source.repository.as_ref().map(|r| r.root.as_path());
        if !matches!(op, Clone { .. }) {
            ensure!(!folder.as_os_str().is_empty(), "Open a folder first");
            ensure!(
                matches!(op, Init) || root.is_some() && self.source.folder == folder,
                "Open a Git repository first"
            );
        }
        if op.updates_files() || matches!(op, Stage(_) | Commit(_)) {
            ensure!(
                !self.docs.iter().any(|d| d.dirty()
                    && d.path
                        .as_ref()
                        .is_some_and(|p| root.is_some_and(|r| p.starts_with(r)))),
                "Save open changes before this Git operation"
            );
        }
        let question = match &op {
            Stage(None) | Unstage(None) if root.is_some_and(|r| r != folder) => {
                let action = if matches!(op, Stage(_)) {
                    "Stage"
                } else {
                    "Unstage"
                };
                let path = root.context("Missing repository root")?;
                Some(format!(
                    "{action} changes across the entire repository at {}?",
                    path.display()
                ))
            }
            Init => Some(format!("Initialize a repository in {}?", folder.display())),
            Merge(name) => Some(format!(
                "Merge {name} into the current branch? Git may create a commit."
            )),
            Delete(name) => Some(format!("Delete the merged local branch {name}?")),
            AbortMerge => Some("Abort this merge and discard conflict resolutions?".into()),
            Pull => Some("Fetch and fast-forward the current branch?".into()),
            Push => Some("Push the current branch to its upstream or publish it to origin? If GitHub rejects SSH, Git may use your HTTPS credentials.".into()),
            Stash => Some("Stash tracked and untracked changes and clean the working tree?".into()),
            DropStash(n) => Some(format!("Permanently drop stash {n}?")),
            CherryPick(id) => Some(format!("Cherry-pick commit {id}?")),
            Revert(id) => Some(format!("Create a commit that reverts {id}?")),
            _ => None,
        };
        if question.is_some_and(|q| !Self::ask(&q)) {
            return Ok(());
        }
        self.panel = Panel::Git;
        self.term_focus = false;
        self.source.review = None;
        self.source.start(folder, true, Some(op), &self.docs);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_drops_old_status_and_retries_reads_without_repeating_operations() {
        let (tx, rx) = mpsc::channel();
        let now = Some(Instant::now());
        let mut source = SourceControl {
            last_snapshot: now,
            last_status: now,
            status: Some(rx),
            ..Default::default()
        };
        let mut response = Response {
            repo: Ok(Repository::default()),
            files: Ok(BTreeMap::new()),
            operation: None,
        };
        assert!(!source.stale(&response));
        source.invalidate();
        assert!(source.checking_changes());
        assert!(source.stale(&response));
        assert!(tx.send(Ok(Status::default())).is_err());
        response.operation = Some((Operation::Fetch, Ok(String::new())));
        assert!(!source.stale(&response));
    }

    #[test]
    fn status_poll_keeps_repository_details_and_repaints_only_when_changed() {
        let repo = Repository {
            remotes: vec!["origin".into()],
            ..Default::default()
        };
        let mut source = SourceControl {
            repository: Some(repo),
            ..Default::default()
        };
        for (porcelain, changed, count) in
            [("? a.cs\0", true, 1), ("? a.cs\0", false, 1), ("", true, 0)]
        {
            let (tx, rx) = mpsc::channel();
            source.status = Some(rx);
            let status = slate_services::git::parse_status(porcelain).unwrap();
            tx.send(Ok(status)).unwrap();
            assert_eq!(source.poll_status(), changed);
            assert_eq!(source.len(), count);
            assert_eq!(source.repository.as_ref().unwrap().remotes, ["origin"]);
        }
    }
}
