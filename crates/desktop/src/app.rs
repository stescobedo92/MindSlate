//! Per-window state. Background results are consumed only by the owning
//! workbench. Reopening a folder drops its receivers and service handles.
use crate::{
    Editor,
    canvas::{Action, Fonts, Wheel},
    commands::{Cmd, shortcut},
};
use crate::{panes::Panes, terminals::Tabs};
use anyhow::{Context, Result, ensure};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use slate_editor::explorer::{Explorer, Scan};
use slate_editor::*;
use slate_services::{git, lsp};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    thread,
    time::Instant,
};
use warpui::{SingletonEntity, ViewContext, fonts::Cache, keymap::Keystroke};

mod tree;
pub use tree::DocumentTree;

#[derive(Default)]
pub struct Language {
    pub project_only: bool,
    pub queued: Option<(Cmd, String, u64, usize)>,
    pub failure: Option<String>,
    pub client: Option<lsp::Client>,
    pub synced: Option<u64>,
    pub pending: Option<(u64, Cmd, u64)>,
    pub errors: Vec<Location>,
    pub checked: bool,
    pub changed: Option<Instant>,
}

#[derive(Default)]
pub enum Panel {
    #[default]
    None,
    List(String, Vec<Location>),
    Preview(Vec<slate_formats::PreviewLine>),
    Tree(DocumentTree),
    Table(slate_formats::Table),
    Diff(Comparison),
    Settings,
    Git,
    Code,
}
impl Panel {
    pub fn git_review(&self) -> bool {
        matches!(
            self,
            Self::Diff(Comparison {
                source: Source::Changes { .. },
                ..
            })
        )
    }

    pub fn source_control(&self) -> bool {
        matches!(self, Self::Git) || self.git_review()
    }
}

#[derive(Clone, Copy)]
pub enum Source {
    Tab(usize),
    Git,
    Changes {
        before: git::Version,
        after: git::Version,
    },
    Clipboard,
    Semantic,
    Batch,
}
pub struct Comparison {
    pub left: String,
    pub right: String,
    pub label: String,
    pub source: Source,
    pub blocks: Vec<Block>,
    pub alignment: Alignment,
    pub current: usize,
    pub column: usize,
}
impl Comparison {
    pub fn new(left: String, right: String, label: String, source: Source) -> Self {
        let blocks = blocks(&left, &right);
        let alignment = Alignment::new(&left, &right, &blocks);
        Self {
            left,
            right,
            label,
            source,
            blocks,
            alignment,
            current: 0,
            column: 0,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Command(Cmd),
    Menu(&'static str),
    Context,
    TabName,
    Cell(usize, usize),
    Encoding,
}
pub struct Prompt {
    pub origin: (f32, f32),
    pub select_all: bool,
    pub matches: Search,
    pub mode: Mode,
    pub query: String,
    pub replacement: String,
    pub second: bool,
    pub selected: usize,
}
impl Prompt {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            origin: (12., 40.),
            select_all: false,
            matches: Search::default(),
            query: String::new(),
            replacement: String::new(),
            second: false,
            selected: 0,
        }
    }
    pub fn input(&mut self) -> &mut String {
        if std::mem::take(&mut self.select_all) {
            if self.second {
                self.replacement.clear();
            } else {
                self.query.clear();
            }
        }
        if self.second {
            &mut self.replacement
        } else {
            &mut self.query
        }
    }
    pub fn local(&self) -> bool {
        matches!(self.mode, Mode::Command(Cmd::Find | Cmd::Replace))
    }
    pub fn double(&self) -> bool {
        matches!(self.mode, Mode::Command(Cmd::Replace | Cmd::Batch))
    }
    pub fn search(&self) -> bool {
        matches!(
            self.mode,
            Mode::Command(Cmd::Find | Cmd::Replace | Cmd::Project | Cmd::Batch)
        )
    }
}

pub enum Job {
    Search(Vec<Location>),
    LocalReferences(String, Vec<Location>),
    Preview(Result<Batch>),
}
#[derive(Default)]
pub struct Layout {
    pub editor_top: f32,
    pub bottom: f32,
    pub end: f32,
    pub split: f32,
    pub width: f32,
    pub height: f32,
    pub x: f32,
    pub cols: usize,
    pub rows: usize,
    pub step: f32,
    pub cell: f32,
}
pub const TOP: f32 = 119.;
pub struct Workbench {
    pub fonts: Fonts,
    pub layout: Layout,
    pub wheel: Wheel,
    pub hover: Option<usize>,
    pub session: Session,
    pub docs: Vec<Document>,
    pub active: usize,
    pub status: String,
    pub index: Arc<Index>,
    pub scan: Option<Scan>,
    pub explorer: Option<Explorer>,
    pub panes: Panes,
    pub notice: Option<(String, Instant)>,
    pub job: Option<Receiver<Job>>,
    pub sidebar: bool,
    pub side_top: usize,
    pub panel: Panel,
    pub panel_top: usize,
    pub prompt: Option<Prompt>,
    pub runner: crate::run::Availability,
    pub terminals: Tabs,
    pub show_term: bool,
    pub term_focus: bool,
    pub completion: Option<crate::completion::Completion>,
    pub language: Language,
    pub catalog: crate::languages::Catalog,
    pub base: Option<String>,
    pub git_blocks: Vec<Block>,
    pub source: crate::source_control::SourceControl,
    pub git_pending: Option<Receiver<Option<String>>>,
    pub plan: Batch,
    pub file: usize,
    pub inverse: Option<Batch>,
    pub query: String,
    pub case: bool,
    pub regex: bool,
    pub recording: bool,
    pub recorded: Vec<Action>,
    pub clipboard: Option<arboard::Clipboard>,
    pub syntax: crate::render::syntax::Syntax,
}
impl Workbench {
    pub fn new(ctx: &mut ViewContext<Editor>) -> Self {
        let fonts = Cache::handle(ctx).update(ctx, |cache, _| {
            let mut load = |names: &[&str]| {
                names
                    .iter()
                    .find_map(|s| cache.get_or_load_system_font(s).ok())
            };
            let mono = load(&[
                "Cascadia Mono",
                "Consolas",
                "Menlo",
                "DejaVu Sans Mono",
                "Liberation Mono",
                "monospace",
            ])
            .expect("Missing monospace font");
            let ui = load(&[
                "Segoe UI",
                "Helvetica Neue",
                "DejaVu Sans",
                "Liberation Sans",
            ])
            .unwrap_or(mono);
            let bold = load(&["Segoe UI Semibold", "Helvetica Neue Medium"]).unwrap_or(ui);
            let terminal = load(&[
                "FiraCode Nerd Font Mono",
                "MesloLGS Nerd Font Mono",
                "JetBrainsMono Nerd Font Mono",
                "CaskaydiaCove Nerd Font Mono",
                "Hack Nerd Font Mono",
                "CaskaydiaMono Nerd Font",
                "MesloLGS NF",
                "FiraCode Nerd Font",
                "MesloLGS Nerd Font",
                "JetBrainsMono Nerd Font",
                "Hack Nerd Font",
                "CaskaydiaCove Nerd Font",
                "SauceCodePro Nerd Font Mono",
            ])
            .unwrap_or(mono);
            let measure = |family| {
                let font = cache.select_font(family, Default::default());
                cache
                    .glyph_for_char(font, 'M', false)
                    .and_then(|(g, _)| cache.glyph_advance(font, 100., g).ok())
                    .map_or(0.6, |v| v.x() / 100.)
            };
            let advance = measure(mono);
            let terminal_advance = measure(terminal);
            let face = cache.select_font(terminal, Default::default());
            let nerd = cache.glyph_for_char(face, '\u{e0b0}', false).is_some();
            Fonts {
                terminal,
                terminal_advance,
                nerd,
                mono,
                ui,
                bold,
                advance,
            }
        });
        let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        let root = args
            .iter()
            .find(|p| p.is_dir())
            .cloned()
            .or_else(|| {
                args.first()?
                    .canonicalize()
                    .ok()?
                    .parent()
                    .map(Path::to_owned)
            })
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let mut state = Self::empty(fonts);
        state.clipboard = arboard::Clipboard::new().ok();
        state.catalog.refresh();
        state.workspace(&root);
        state.catalog.explicit = !args.is_empty();
        for path in args.into_iter().filter(|p| !p.is_dir()) {
            if let Err(e) = state.open(&path) {
                state.status = format!("Open failed · {e}")
            }
        }
        state
    }

    /// Construct the editor state before connecting to the OS or opening files.
    fn empty(fonts: Fonts) -> Self {
        Self {
            fonts,
            layout: Layout::default(),
            wheel: Wheel::default(),
            hover: None,
            session: Session::default(),
            docs: vec![Document::default()],
            active: 0,
            status: "Ready".into(),
            index: Arc::default(),
            scan: None,
            explorer: None,
            panes: Panes::default(),
            notice: None,
            job: None,
            sidebar: true,
            side_top: 0,
            panel: Panel::None,
            panel_top: 0,
            prompt: None,
            runner: Default::default(),
            terminals: Tabs::default(),
            show_term: false,
            term_focus: false,
            completion: None,
            language: Language::default(),
            catalog: Default::default(),
            base: None,
            git_blocks: vec![],
            source: Default::default(),
            git_pending: None,
            plan: Batch::default(),
            file: 0,
            inverse: None,
            query: String::new(),
            case: false,
            regex: false,
            recording: false,
            recorded: vec![],
            clipboard: None,
            syntax: Default::default(),
        }
    }
    pub fn doc(&self) -> &Document {
        &self.docs[self.active]
    }
    pub fn doc_mut(&mut self) -> &mut Document {
        &mut self.docs[self.active]
    }
    pub fn ask(message: &str) -> bool {
        MessageDialog::new()
            .set_title("MindSlate")
            .set_description(message)
            .set_buttons(MessageButtons::YesNo)
            .show()
            == MessageDialogResult::Yes
    }
    pub fn can_close(&self) -> bool {
        !self.docs.iter().any(Document::dirty) || Self::ask("Discard all unsaved changes?")
    }
    pub fn persist(&mut self) {
        if self.session.root.as_os_str().is_empty() {
            return;
        }
        self.session.labels = self
            .docs
            .iter()
            .filter_map(|d| Some((d.path.clone()?, d.label.clone()?)))
            .collect();
        self.session.tabs = self
            .docs
            .iter()
            .filter_map(|d| Some((d.path.clone()?, d.cursor())))
            .collect();
        self.session.active = self.docs[..self.active]
            .iter()
            .filter(|d| d.path.is_some())
            .count();
        if let Err(e) = self.session.persist() {
            self.status = e.to_string()
        }
    }
    pub fn workspace(&mut self, path: &Path) {
        let Ok(root) = path.canonicalize() else {
            return;
        };
        if !self.can_close() {
            return;
        }
        self.persist();
        self.catalog.explicit = true;
        self.catalog.project = None;
        self.panel = Panel::None;
        self.session = Session::load(&root);
        self.wheel = Wheel::default();
        self.docs = self
            .session
            .tabs
            .iter()
            .filter_map(|(path, pos)| {
                let mut d = Document::open(path).ok()?;
                d.label = self.session.labels.get(path).cloned();
                d.go(*pos, false);
                Some(d)
            })
            .collect();
        if self.docs.is_empty() {
            self.docs.push(Document::default());
        }
        self.explorer = None;
        self.sidebar = true;
        self.term_focus = false;
        self.job = None;
        self.inverse = None;
        self.plan = Batch::default();
        self.index = Arc::default();
        self.side_top = 0;
        self.activate(self.session.active.min(self.docs.len() - 1));
        self.rescan();
    }
    pub fn close_folder(&mut self) {
        self.persist();
        self.catalog.project = None;
        self.panel = Panel::None;
        self.session = Session {
            light: self.session.light,
            scheme: self.session.scheme,
            manual_completion: self.session.manual_completion,
            font_size: self.session.font_size,
            lsp_paused: self.session.lsp_paused,
            disabled_languages: self.session.disabled_languages.clone(),
            ..Session::default()
        };
        self.index = Arc::default();
        self.job = None;
        self.scan = None;
        self.explorer = None;
        self.plan = Batch::default();
        self.inverse = None;
        self.side_top = 0;
        self.activate(self.active);
        self.status = "Folder closed · Open tabs retained".into();
    }
    pub fn directory(&self) -> PathBuf {
        if !self.session.root.as_os_str().is_empty() {
            return self.session.root.clone();
        }
        self.doc()
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_owned)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default()
    }
    pub fn report(&mut self, message: impl Into<String>) {
        self.status = message.into();
        self.notice = Some((self.status.clone(), Instant::now()));
    }
    pub fn rescan(&mut self) {
        let path = self.session.root.clone();
        // A graphical launcher can start in the filesystem root.
        if path.parent().is_none() {
            self.scan = None;
            self.status = "Open a project folder to index files".into();
            return;
        }
        if let Some(tree) = &mut self.explorer {
            tree.refresh()
        } else {
            self.explorer = Some(Explorer::new(&path));
        }
        self.scan = Some(Scan::start(path));
    }
    pub fn activate(&mut self, i: usize) {
        self.source.review = None;
        self.active = i.min(self.docs.len() - 1);
        self.completion = None;
        self.syntax.invalidate();
        self.runner = crate::run::Availability::check(self.doc());
        if self.panel.git_review() {
            self.panel = Panel::Git;
        }
        if !matches!(self.panel, Panel::Git) {
            self.panel = Panel::None;
            self.panel_top = 0;
        }
        self.git_buffers_changed();
        self.prompt = None;
        self.term_focus = false;
        self.reset_language();
        self.reload_head();
        self.reveal();
    }
    pub fn reload_head(&mut self) {
        self.git_blocks.clear();
        self.base = None;
        self.git_pending = None;
        if let Some(path) = self.doc().path.clone() {
            let (tx, rx) = mpsc::channel();
            self.git_pending = Some(rx);
            thread::spawn(move || {
                let _ = tx.send(git::head(&path).ok());
            });
        }
        self.reveal();
    }
    pub fn open(&mut self, path: &Path) -> Result<()> {
        if path.is_dir() {
            self.workspace(path);
            return Ok(());
        }
        let canonical = path.canonicalize()?;
        if let Some(i) = self
            .docs
            .iter()
            .position(|d| d.path.as_ref() == Some(&canonical))
        {
            self.activate(i);
        } else {
            self.open_document(Document::open(&canonical)?);
        }
        Ok(())
    }

    pub(crate) fn open_document(&mut self, doc: Document) {
        if self.docs.len() == 1 && self.doc().path.is_none() && !self.doc().dirty() {
            self.docs.clear()
        }
        self.docs.push(doc);
        self.git_refresh();
        self.activate(self.docs.len() - 1);
    }

    pub fn save(&mut self, as_new: bool) -> Result<()> {
        self.save_document(self.active, as_new)
    }

    /// Save All must not switch the active tab, inspector or language server.
    pub(crate) fn save_document(&mut self, index: usize, as_new: bool) -> Result<()> {
        let doc = &self.docs[index];
        let mut path = doc.path.clone();
        if as_new || path.is_none() {
            path = FileDialog::new()
                .set_directory(self.directory())
                .set_file_name(
                    if doc.path.is_none()
                        && !doc.title().contains(['/', '\\', ':'])
                        && !matches!(doc.title(), "." | "..")
                    {
                        doc.title()
                    } else {
                        doc.filename()
                    },
                )
                .save_file();
        }
        if let Some(path) = path {
            self.save_to(index, path)?;
        }
        Ok(())
    }

    fn save_to(&mut self, index: usize, path: PathBuf) -> Result<()> {
        let path = path.canonicalize().unwrap_or(path);
        let doc = &self.docs[index];
        let changed_path = doc.path.as_ref() != Some(&path);
        if changed_path && path.exists() {
            ensure!(
                !self.docs.iter().any(|d| d.path.as_ref() == Some(&path)),
                "Destination already open"
            );
            let mut target = Document::open(&path)?;
            target.label.clone_from(&doc.label);
            target.replace(&doc.text());
            target.set_format(doc.encoding(), doc.crlf());
            target.save(&path)?;
            self.docs[index] = target;
        } else {
            self.docs[index].save(&path)?;
        }
        self.git_refresh();
        self.git_buffers_changed();
        let doc = &self.docs[index];
        self.status = format!("Saved {}", doc.title());
        // A new file cannot be canonicalized until it exists. Use the path
        // recorded after the atomic write, including Windows verbatim prefixes.
        let saved = doc.path.as_deref().context("Missing saved path")?;
        if self.explorer.is_some()
            && saved.starts_with(&self.session.root)
            && (self.scan.is_some()
                || matches!(doc.filename(), ".gitignore" | ".ignore")
                || !Arc::make_mut(&mut self.index).update(saved, &doc.text()))
        {
            self.rescan();
        }
        if self.active == index {
            self.runner = crate::run::Availability::check(self.doc());
            if changed_path {
                self.syntax.invalidate();
                if let Panel::Tree(tree) = &mut self.panel {
                    tree.invalidate();
                }
                self.reset_language();
                self.reload_head();
            }
        }
        Ok(())
    }
    pub fn close(&mut self, i: usize) {
        if i >= self.docs.len()
            || self.docs[i].dirty() && !Self::ask("Discard unsaved changes in this tab?")
        {
            return;
        }
        self.docs.remove(i);
        if self.docs.is_empty() {
            self.docs.push(Document::default())
        }
        self.activate(self.active.saturating_sub(usize::from(i < self.active)));
    }
    pub fn reveal(&mut self) {
        if self.layout.width == 0. {
            return;
        }
        let (rows, cols) = (self.layout.rows.max(1), self.layout.cols.max(2));
        let doc = self.doc_mut();
        doc.top = doc
            .top
            .clamp((doc.row() + 1).saturating_sub(rows), doc.row());
        let col = doc.column();
        doc.left = doc.left.clamp((col + 2).saturating_sub(cols), col);
    }
    pub fn jump(&mut self, row: usize) {
        let d = self.doc_mut();
        d.go(d.offset(row.min(d.lines() - 1), 0), false);
        self.reveal();
    }
    pub fn changed(&mut self) {
        self.source.review = None;
        if self.doc().path.is_none() && (self.language.project_only || self.doc().is_empty()) {
            self.reset_language();
        }
        self.language.changed = Some(Instant::now());
        self.completion = None;
        if let Panel::Tree(tree) = &mut self.panel {
            tree.invalidate();
        }
        if matches!(self.panel, Panel::Preview(_)) {
            self.panel = Panel::Preview(slate_formats::markdown(&self.doc().text()));
        }
        if matches!(self.panel, Panel::Table(_)) {
            self.panel = slate_formats::table(&self.doc().text())
                .map(Panel::Table)
                .unwrap_or_default();
        }
    }
    pub fn tick(&mut self) -> bool {
        let mut dirty = self.git_tick();
        dirty |= self.runner.poll();
        if let Panel::Tree(tree) = &mut self.panel
            && tree.poll(&self.docs[self.active])
        {
            self.panel_top = self.panel_top.min(tree.len().saturating_sub(1));
            dirty = true;
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, since)| since.elapsed().as_secs() >= 7)
        {
            self.notice = None;
            dirty = true;
        }
        if let Some(tree) = &mut self.explorer
            && tree.poll()
        {
            self.side_top = self.side_top.min(tree.rows.len().saturating_sub(1));
            if let Some(e) = tree.error.take() {
                self.report(e);
            }
            dirty = true;
        }
        if let Some((index, complete)) = self.scan.as_mut().and_then(Scan::poll) {
            if !complete {
                self.catalog.project = lsp::project(&index.files);
                if self.doc().path.is_none() {
                    self.reset_language();
                }
            }
            self.index = Arc::new(index);
            if complete {
                self.scan = None;
            }
            dirty = true;
        }
        if let Some(base) = self.git_pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.base = base;
            self.git_pending = None;
            self.refresh_gutter();
            dirty = true;
        }
        if let Some(job) = self.job.as_ref().and_then(|r| r.try_recv().ok()) {
            self.job = None;
            dirty = true;
            match job {
                Job::LocalReferences(word, hits) => {
                    self.status = format!("{} matching lines · Text search", hits.len());
                    self.panel = Panel::List(format!("Word references · {word}"), hits);
                    self.panel_top = 0;
                }
                Job::Search(hits) => {
                    self.status = format!("{} matches", hits.len());
                    self.panel = Panel::List("Search results".into(), hits);
                    self.panel_top = 0;
                }
                Job::Preview(Ok(batch)) => self.show_batch(batch),
                Job::Preview(Err(e)) => self.status = e.to_string(),
            }
        }
        dirty |= self.terminals.poll() && self.show_term;
        if self.show_term
            && self.layout.width > 0.
            && let Err(e) = self.terminals.resize(
                self.layout.width,
                self.layout.height - 28. - self.layout.bottom,
                self.fonts.terminal_advance,
            )
        {
            self.status = e.to_string();
        }
        if self
            .language
            .changed
            .is_some_and(|t| t.elapsed().as_millis() > 220)
        {
            self.refresh_gutter();
            self.language.changed = None;
            dirty = true;
        }
        if self.catalog.poll() {
            self.reset_language();
            dirty = true;
        }
        match self.check_lsp() {
            Ok(changed) => dirty |= changed,
            Err(e) => {
                self.language.failure = Some(format!("{e:#}"));
                self.language.queued = None;
                self.report(format!("LSP · {e:#}"));
                self.language.client = None;
                dirty = true;
            }
        }
        dirty
    }
    fn refresh_gutter(&mut self) {
        self.git_blocks = if let Some(base) = &self.base
            && self.doc().len() < 2_000_000
        {
            blocks(base, &self.doc().text())
        } else {
            vec![]
        };
    }
    pub fn clip(&mut self) -> Result<&mut arboard::Clipboard> {
        self.clipboard.as_mut().context("Clipboard unavailable")
    }
    pub fn handle(&mut self, action: Action) -> Result<()> {
        if matches!(action, Action::Disabled) {
            return Ok(());
        }
        if let Action::Hover(h) = action {
            self.hover = h;
            return Ok(());
        }
        let before = (self.active, self.doc().revision());
        let was_dirty = self.doc().dirty();
        let scroll = matches!(action, Action::Scroll(..));
        let suggest = !self.session.manual_completion
            && !self.recording
            && self.prompt.is_none()
            && !self.term_focus
            && (matches!(&action, Action::Text(text) if text.chars().count() == 1)
                || matches!(&action, Action::Key(k) if k.key == "backspace"));
        if !matches!(action, Action::Key(_) | Action::Accept(_) | Action::Release) {
            self.completion = None;
        }
        if self.recording
            && self.prompt.is_none()
            && !self.term_focus
            && let Action::Text(_) | Action::Key(_) = &action
        {
            let plain = match &action {
                Action::Key(k) => {
                    !k.ctrl
                        && !k.alt
                        && !k.cmd
                        && matches!(
                            k.key.as_str(),
                            "up" | "down"
                                | "left"
                                | "right"
                                | "enter"
                                | "tab"
                                | "backspace"
                                | "delete"
                                | "home"
                                | "end"
                        )
                }
                _ => true,
            };
            if plain && self.recorded.len() < 5000 {
                self.recorded.push(action.clone());
            }
        }
        match action {
            Action::Run(cmd) => self.command(cmd)?,
            Action::Accept(i) => self.accept_suggestion(i),
            Action::Key(k) => self.key(k)?,
            Action::Search(op) => self.search_action(op)?,
            Action::Text(s) => self.insert(&s)?,
            Action::Drop(paths) => {
                for path in paths {
                    self.open(Path::new(&path))?
                }
            }
            Action::Menu(group, x) => {
                if self
                    .prompt
                    .as_ref()
                    .is_some_and(|p| p.mode == Mode::Menu(group))
                {
                    self.prompt = None;
                } else {
                    let mut p = Prompt::new(Mode::Menu(group));
                    p.origin = (x, 40.);
                    self.prompt = Some(p);
                }
            }
            Action::Context(x, y) => {
                let mut p = Prompt::new(Mode::Context);
                p.origin = (x, y);
                self.prompt = Some(p);
            }
            Action::Tab(i) => self.activate(i),
            Action::RenameTab(i) => {
                self.activate(i);
                self.command(Cmd::TabName)?;
            }
            Action::Close(i) => self.close(i),
            Action::Click(x, y, extend, count) => {
                self.panes.selecting = self.prompt.is_none()
                    && x >= self.layout.x + 60.
                    && x < self.layout.end
                    && y >= TOP
                    && y < self.layout.bottom;
                self.click(x, y, extend, count)
            }
            Action::Resize(d, reset) => self.panes.begin(d, reset),
            Action::Drag(x, y) => {
                if self.panes.dragging.is_some() {
                    let width = if self.panes.dragging == Some(crate::panes::Divider::Compare) {
                        self.layout.end
                    } else {
                        self.layout.width
                    };
                    self.panes
                        .drag(x, y, width, self.layout.height, self.layout.x)
                } else if self.panes.selecting && x >= self.layout.x + 60. {
                    self.click(x, y, true, 1)
                }
            }
            Action::Release => {
                self.panes.end();
                return Ok(());
            }
            Action::Scroll(x, y, lines) => self.scroll(x, y, lines),
            Action::Zoom(steps) => self.session.zoom(steps),
            Action::Pan(by) => self.pan_review(by),
            Action::Side(path, directory) => {
                if directory {
                    if let Some(tree) = &mut self.explorer {
                        tree.toggle(&path);
                        self.side_top = self.side_top.min(tree.rows.len().saturating_sub(1));
                    }
                } else {
                    self.open(&path)?;
                }
            }
            Action::Git(button) => self.git_action(button)?,
            Action::ToggleServer(i) => {
                if let Some(s) = lsp::SERVERS.get(i) {
                    self.toggle_server(s);
                }
            }
            Action::Jump(row) => self.jump(row),
            Action::Task(row) => self.toggle_task(row),
            Action::Dismiss => {
                self.prompt = None;
                self.dismiss_panel();
                self.term_focus = false;
            }
            Action::Escape => self.prompt = None,
            a => self.tool_action(a)?,
        }
        if let Some(p) = &mut self.prompt
            && p.local()
        {
            p.matches
                .refresh(&mut self.docs[self.active], &p.query, self.regex, self.case);
            self.query.clone_from(&p.query);
        }
        if before.0 == self.active && before.1 != self.doc().revision() {
            self.changed();
            if self.doc().dirty() != was_dirty {
                self.git_buffers_changed();
            }
            if suggest && !matches!(self.panel, Panel::Diff(_)) {
                self.suggest(false);
            }
        }
        if !scroll && self.wheel.anchor.is_none() {
            self.reveal()
        }
        Ok(())
    }

    fn insert(&mut self, s: &str) -> Result<()> {
        if let Some(p) = &mut self.prompt {
            p.input().push_str(s);
            p.selected = 0;
        } else if self.term_focus {
            if let Some(t) = self.terminals.current_mut() {
                t.write(s)?
            }
        } else if !matches!(self.panel, Panel::Diff(_)) {
            self.doc_mut().edit(s);
        }
        Ok(())
    }
    fn key(&mut self, k: Keystroke) -> Result<()> {
        if let Some(list) = &mut self.completion
            && !list.items.is_empty()
            && !k.ctrl
            && !k.cmd
            && !k.alt
            && !k.shift
        {
            match k.key.as_str() {
                "up" | "down" => {
                    list.step(if k.key == "up" { -1 } else { 1 });
                    return Ok(());
                }
                "enter" | "tab" => {
                    let i = list.selected;
                    self.accept_suggestion(i);
                    return Ok(());
                }
                "escape" => {
                    self.completion = None;
                    return Ok(());
                }
                _ => {}
            }
        }
        self.completion = None;
        if k.key == "escape" {
            if self.prompt.take().is_none() {
                if self.term_focus {
                    self.term_focus = false
                } else {
                    self.dismiss_panel()
                }
            }
            return Ok(());
        }
        let cmd = shortcut(&k);
        if self.prompt.is_some() {
            return self.prompt_key(k);
        }
        if self.term_focus && !matches!(cmd, Some(Cmd::Shell | Cmd::NewTerminal)) {
            return self.term_key(k);
        }
        if let Some(cmd) = cmd {
            return self.command(cmd);
        }
        if let Panel::Diff(_) = self.panel {
            return match k.key.as_str() {
                "left" | "right" => {
                    self.pan_review(if k.key == "left" { -8 } else { 8 });
                    Ok(())
                }
                "down" => self.tool_action(Action::Hunk(1)),
                "up" => self.tool_action(Action::Hunk(-1)),
                _ => Ok(()),
            };
        }
        let rows = self.layout.rows;
        let d = self.doc_mut();
        let (row, col, pos) = (d.row(), d.column(), d.cursor());
        let target = match k.key.as_str() {
            "left" | "right" if k.ctrl || k.alt => Some(d.word_boundary(k.key == "left")),
            "left" => Some(pos.saturating_sub(1)),
            "right" => Some(pos + 1),
            "up" | "pageup" => Some(d.offset(
                row.saturating_sub(if k.key == "up" { 1 } else { rows }),
                col,
            )),
            "down" | "pagedown" => Some(d.offset(
                (row + if k.key == "down" { 1 } else { rows }).min(d.lines() - 1),
                col,
            )),
            "home" => Some(if k.ctrl { 0 } else { d.offset(row, 0) }),
            "end" => Some(if k.ctrl {
                d.len()
            } else {
                d.offset(row, usize::MAX)
            }),
            "backspace" | "delete" => {
                let back = k.key == "backspace";
                if (k.ctrl || k.alt) && d.selection().is_empty() {
                    d.go(d.word_boundary(back), true);
                }
                d.delete(back);
                None
            }
            "enter" => {
                let padding: String = d
                    .line(row)
                    .chars()
                    .take(col)
                    .take_while(|c| c.is_whitespace())
                    .collect();
                d.edit(&format!("\n{padding}"));
                None
            }
            "tab" => {
                d.edit("    ");
                None
            }
            _ => None,
        };
        if let Some(target) = target {
            d.go(target, k.shift)
        }
        Ok(())
    }
    fn click(&mut self, x: f32, y: f32, extend: bool, count: u32) {
        if self.prompt.take().is_some() {
            return;
        }
        self.term_focus = false;
        if matches!(self.panel, Panel::Diff(_)) || x < self.layout.x || y < self.layout.editor_top {
            return;
        }
        let m = &self.layout;
        if x > m.x + 68. + m.cols as f32 * m.cell || y > m.editor_top + m.rows as f32 * m.step {
            return;
        }
        let row =
            (((y - m.editor_top) / m.step) as usize + self.doc().top).min(self.doc().lines() - 1);
        if x < m.x + 60. {
            self.mark(row);
            return;
        }
        let col = ((x - m.x - 66.) / m.cell).round() as usize + self.doc().left;
        let line = self.doc().line(row);
        let n = self.doc().left
            + column_at(
                &line.chars().skip(self.doc().left).collect::<String>(),
                col - self.doc().left,
            );
        let n = n.min(line.chars().count());
        let doc = self.doc_mut();
        doc.go(doc.offset(row, n), extend);
        if count >= 3 {
            doc.select(doc.offset(row, 0)..doc.offset(row + 1, 0))
        } else if count == 2 {
            let is_word = |c: &char| c.is_alphanumeric() || *c == '_';
            let chars: Vec<_> = line.chars().collect();
            let a = chars[..n].iter().rev().take_while(|c| is_word(c)).count();
            let b = chars[n..].iter().take_while(|c| is_word(c)).count();
            doc.select(doc.offset(row, n - a)..doc.offset(row, n + b));
        }
    }
    fn dismiss_panel(&mut self) {
        self.source.review = None;
        self.panel = if self.panel.git_review() {
            Panel::Git
        } else {
            Panel::None
        };
    }

    fn scroll(&mut self, x: f32, y: f32, lines: isize) {
        if let Some(p) = &mut self.prompt {
            p.selected = p.selected.saturating_add_signed(lines);
            return;
        }
        if self.show_term && y > self.layout.bottom {
            if let Some(t) = self.terminals.current_mut() {
                t.scroll(-lines)
            }
        } else if x < self.layout.x {
            self.side_top = self.side_top.saturating_add_signed(lines).min(
                self.explorer
                    .as_ref()
                    .map_or(0, |tree| tree.rows.len().saturating_sub(1)),
            )
        } else if self.panel.source_control() && x >= self.layout.end {
            self.source.top = self
                .source
                .top
                .saturating_add_signed(lines)
                .min(self.source.len().saturating_sub(1));
        } else if !matches!(self.panel, Panel::None | Panel::Preview(_) | Panel::Git)
            && (matches!(self.panel, Panel::Diff(_))
                || x > self.layout.x + 68. + self.layout.cols as f32 * self.layout.cell)
        {
            self.panel_top = self
                .panel_top
                .saturating_add_signed(lines)
                .min(self.panel_len().saturating_sub(1))
        } else {
            let doc = self.doc_mut();
            doc.top = doc.top.saturating_add_signed(lines).min(doc.lines() - 1);
        }
    }
    pub fn mark(&mut self, row: usize) {
        let marks = &mut self.doc_mut().bookmarks;
        if !marks.remove(&row) {
            marks.insert(row);
        }
    }
}

pub fn column_at(line: &str, cell: usize) -> usize {
    let mut pos = 0;
    for (i, c) in line.chars().enumerate() {
        pos += if c == '\t' {
            4
        } else {
            unicode_width::UnicodeWidthChar::width(c).unwrap_or(0)
        };
        if pos > cell {
            return i;
        }
    }
    line.chars().count()
}

#[cfg(test)]
mod tests;
