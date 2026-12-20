//! Git work runs outside the window thread. Each result belongs to one
//! folder. Only explicit UI actions may change refs, the index or files.
use crate::{
    app::{Mode, Panel, Prompt, Workbench},
    commands::Cmd,
};
use anyhow::{Context, Result, ensure};
use slate_editor::Document;
use slate_services::git::{Operation, Repository};
use std::{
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
    Open(String),
}

struct Response {
    repo: Result<Repository>,
    operation: Option<(Operation, Result<String>)>,
}
#[derive(Default)]
pub struct SourceControl {
    pub folder: PathBuf,
    pub repository: Option<Repository>,
    pub page: Page,
    pub detail: Vec<String>,
    pub busy: bool,
    pub error: Option<String>,
    pub message: String,
    pending: Option<mpsc::Receiver<Response>>,
    last: Option<Instant>,
}
impl SourceControl {
    pub fn len(&self) -> usize {
        if self.page == Page::Detail {
            return self.detail.len();
        }
        let Some(r) = &self.repository else { return 0 };
        match self.page {
            Page::Changes => r.status.changes.len(),
            Page::History => r.history.len(),
            Page::Stashes => r.stashes.len(),
            Page::Branches => r.branches.len(),
            Page::Detail => self.detail.len(),
        }
    }
    fn start(&mut self, folder: PathBuf, full: bool, operation: Option<Operation>) {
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
        thread::spawn(move || {
            let operation = operation.map(|op| {
                let result = op.execute(&root);
                (op, result)
            });
            let repo = Repository::read(&folder, full);
            let _ = tx.send(Response { repo, operation });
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
        if !self.source.busy {
            self.source.last = None;
        }
    }
    pub fn git_tick(&mut self) -> bool {
        let folder = self.git_folder().unwrap_or_default();
        let full = matches!(self.panel, Panel::Git);
        if !self.source.busy && folder != self.source.folder {
            self.source = SourceControl::default();
        }
        if let Some(response) = self.source.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            if folder != self.source.folder {
                // The user changed projects while Git was running. A delayed
                // clone must never replace the newly selected workspace.
                self.source = SourceControl::default();
                return true;
            }
            self.source.pending = None;
            self.source.last = Some(Instant::now());
            self.source.busy = false;
            match response.repo {
                Ok(repo) => self.source.repository = Some(repo),
                Err(err) => {
                    self.source.repository = None;
                    if !err.to_string().contains("not a git repository") {
                        self.source.error = Some(err.to_string());
                    }
                }
            }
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
                self.panel_top = 0;
            }
            return true;
        }
        if self.source.pending.is_none()
            && !folder.as_os_str().is_empty()
            && self
                .source
                .last
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(if full { 10 } else { 25 }))
        {
            self.source.start(folder, full, None);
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
        self.panel_top = 0;
        self.source.page = page;
        self.term_focus = false;
        if let Some(folder) = self.git_folder() {
            self.source.start(folder, true, None);
        }
    }
    pub fn git_action(&mut self, button: Control) -> Result<()> {
        match button {
            Control::Select(p) => self.git_page(p),
            Control::Open(file) => {
                let repo = self
                    .source
                    .repository
                    .as_ref()
                    .context("Open a repository")?;
                let path = repo.root.join(file).canonicalize()?;
                ensure!(path.starts_with(&repo.root), "Path outside repository");
                self.open(&path)?;
                self.panel = Panel::Git;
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
        self.source.start(folder, true, Some(op));
        Ok(())
    }
}
