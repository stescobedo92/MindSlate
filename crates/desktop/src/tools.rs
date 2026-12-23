//! Command implementations shared by the palette, menus and keyboard.
mod developer;
mod navigation;
mod prompt;
mod review;
use crate::{app::*, commands::Cmd};
use anyhow::{Context, Result, ensure};
use rfd::FileDialog;
use slate_editor::{Document, Location, pattern};
use slate_services::{git, terminal::Terminal};
use std::{collections::HashSet, path::PathBuf};

impl Workbench {
    pub fn command(&mut self, cmd: Cmd) -> Result<()> {
        use Cmd::*;
        if cmd == RunFile
            && let Some(reason) = self.run_disabled()
        {
            self.report(reason);
            return Ok(());
        }
        self.completion = None;
        self.term_focus = false;
        self.notice = None;
        // Keep the original query (possibly a regex), selection and replacement.
        if matches!(cmd, Find | Replace)
            && let Some(prompt) = self.prompt.as_mut().filter(|p| p.local())
        {
            prompt.mode = Mode::Command(cmd);
            prompt.second = false;
            prompt.select_all = !prompt.query.is_empty();
            return Ok(());
        }
        self.prompt = None;
        // Layout and terminal controls should leave a comparison in place.
        if matches!(self.panel, Panel::Diff(_))
            && !matches!(
                cmd,
                Sidebar
                    | ResetPanels
                    | ColorTheme
                    | Theme
                    | Bigger
                    | Smaller
                    | ResetZoom
                    | Shell
                    | NewTerminal
                    | PreviousTerminal
                    | NextTerminal
                    | PowerShell
                    | CommandPrompt
                    | Wsl
                    | RunFile
            )
        {
            self.panel = Panel::None
        }
        let i = self.active;
        let count = self.docs.len();
        let root = self.directory();
        match cmd {
            New => {
                self.docs.push(Document::default());
                self.activate(count)
            }
            Open => {
                if let Some(files) = FileDialog::new().set_directory(root).pick_files() {
                    for file in files {
                        self.open(&file)?
                    }
                }
            }
            Folder => {
                if let Some(dir) = FileDialog::new().set_directory(root).pick_folder() {
                    self.workspace(&dir)
                }
            }
            CloseFolder => self.close_folder(),
            TabName => {
                let mut p = Prompt::new(Mode::TabName);
                p.query = self.doc().title().to_owned();
                p.select_all = true;
                self.prompt = Some(p)
            }
            Save | SaveAs => self.save(cmd == SaveAs)?,
            SaveAll => {
                for n in 0..count {
                    if self.docs[n].dirty() {
                        self.save_document(n, false)?;
                    }
                }
            }
            Reload => {
                let path = self.path()?;
                if !self.doc().dirty() || Self::ask("Discard changes and reload?") {
                    let mut fresh = Document::open(&path)?;
                    fresh.label = self.docs[i].label.take();
                    self.docs[i] = fresh;
                    self.activate(i)
                }
            }
            Close => self.close(i),
            NextTab => self.activate((i + 1) % count),
            PreviousTab => self.activate((i + count - 1) % count),
            Undo => self.doc_mut().undo(),
            Redo => self.doc_mut().redo(),
            Copy | Cut => {
                let text = self.doc().selected();
                if !text.is_empty() {
                    self.clip()?.set_text(text)?;
                    if cmd == Cut {
                        self.doc_mut().edit("")
                    }
                }
            }
            Paste => {
                let s = self.clip()?.get_text()?;
                self.doc_mut().edit(&s)
            }
            All => {
                let n = self.doc().len();
                self.doc_mut().select(0..n)
            }
            Duplicate | DeleteLine | Sort | Unique | Trim | Upper | Lower | Comment => {
                self.transform(cmd)
            }
            Record => {
                self.recording = !self.recording;
                if self.recording {
                    self.recorded.clear();
                    self.status = "Recording editing macro".into()
                } else {
                    self.status = "Macro ready".into()
                }
            }
            Play => {
                ensure!(!self.recording, "Stop recording first");
                for action in self.recorded.clone() {
                    self.handle(action)?
                }
            }
            Rename if self.language.client.is_none() || self.language.project_only => {
                self.panel = Panel::Code;
                self.report("Enable a language server before renaming a symbol");
            }
            Palette | Files | Symbols | Find | Replace | Batch | Project | Goto | Patterns
            | Extract | Rename => {
                let mut p = Prompt::new(Mode::Command(cmd));
                if p.search() {
                    p.query = self.doc().selected();
                    if p.query.is_empty() {
                        p.query = self.query.clone()
                    }
                    p.select_all = p.local() && !p.query.is_empty();
                }
                if cmd == Extract {
                    p.query = "$.".into();
                    p.select_all = true;
                }
                self.prompt = Some(p)
            }
            Next | Prev => {
                let re = pattern(&self.query, self.regex, self.case)?;
                ensure!(self.doc_mut().find(&re, cmd == Prev), "No matches")
            }
            UndoBatch => {
                let plan = self.inverse.as_ref().context("No batch to undo")?;
                let redo = plan.apply(&root, &self.dirty_paths())?;
                self.reload_batch(&redo)?;
                self.inverse = None;
                self.panel = Panel::None;
                self.status = "Batch undone".into()
            }
            Mark => self.mark(self.doc().row()),
            Bookmark => {
                let marks = &self.doc().bookmarks;
                let row = marks
                    .range(self.doc().row() + 1..)
                    .next()
                    .or_else(|| marks.first())
                    .copied()
                    .context("No bookmarks")?;
                self.jump(row)
            }
            ColorTheme => {
                let mut p = Prompt::new(Mode::Command(cmd));
                p.selected = crate::themes::PRESETS
                    .iter()
                    .position(|&(scheme, light, _)| {
                        scheme == self.session.scheme && light == self.session.light
                    })
                    .unwrap_or_default();
                self.prompt = Some(p);
            }
            Theme => self.session.light = !self.session.light,
            Bigger | Smaller | ResetZoom => {
                // With no wheel position, keep the first visible row in place.
                self.wheel.anchor = Some(self.layout.editor_top);
                if cmd == ResetZoom {
                    self.session.font_size = slate_editor::Session::DEFAULT_FONT_SIZE;
                } else {
                    self.session.zoom(if cmd == Bigger { 1 } else { -1 });
                }
            }
            Settings => self.panel = Panel::Settings,
            Sidebar => self.sidebar = !self.sidebar,
            ResetPanels => self.panes = Default::default(),
            Refresh => {
                self.runner = crate::run::Availability::check(self.doc());
                self.rescan();
            }
            Compare | Clipboard | GitDiff | Semantic | Revert => self.compare(cmd)?,
            Eol => {
                let d = self.doc_mut();
                d.set_format(d.encoding(), !d.crlf())
            }
            Encoding => self.prompt = Some(Prompt::new(Mode::Encoding)),
            Format | PrettyJson | Minify | Validate => {
                let text = self.doc().text();
                let extension = self.doc().extension();
                let ext = if cmd == PrettyJson {
                    "json"
                } else {
                    slate_formats::detect(&text, &extension)?
                };
                let s = slate_formats::format(&text, ext, cmd != Minify)?;
                let message = if cmd == Validate {
                    "Syntax valid"
                } else if s == text {
                    "Already formatted"
                } else {
                    self.doc_mut().replace(&s);
                    if cmd == Minify {
                        "Minified"
                    } else {
                        "Formatted"
                    }
                };
                self.report(format!("{} · {message}", ext.to_uppercase()));
            }
            Tree => {
                self.panel = Panel::Tree(DocumentTree::open(self.doc()));
                self.panel_top = 0;
            }
            Table => {
                self.panel = Panel::Table(slate_formats::table(&self.doc().text())?);
                self.panel_top = 0
            }
            Yaml | Csv => {
                let text = self.doc().text();
                let new = if cmd == Yaml {
                    slate_formats::to_yaml(&text)?
                } else {
                    slate_formats::to_csv(&text)?
                };
                self.command(New)?;
                self.doc_mut().rename_tab(if cmd == Csv {
                    "Converted.csv"
                } else {
                    "Converted.yaml"
                })?;
                self.doc_mut().edit(&new);
                self.jump(0)
            }
            Markdown => {
                self.panel = if matches!(self.panel, Panel::Preview(_)) {
                    Panel::None
                } else {
                    Panel::Preview(slate_formats::markdown(&self.doc().text()))
                }
            }
            Headings => {
                let rows = slate_formats::markdown(&self.doc().text())
                    .into_iter()
                    .enumerate()
                    .filter(|(_, l)| l.heading)
                    .map(|(row, l)| Location {
                        path: self.doc().path.clone().unwrap_or_default(),
                        label: l.text,
                        row,
                    })
                    .collect();
                self.panel = Panel::List("Headings".into(), rows);
                self.panel_top = 0;
            }
            Backlinks => {
                let file = self.path()?;
                let stem = file.file_stem().unwrap_or_default().to_string_lossy();
                let rows = self
                    .index
                    .links
                    .iter()
                    .filter(|l| l.label.eq_ignore_ascii_case(&stem))
                    .cloned()
                    .collect();
                self.panel = Panel::List("Backlinks".into(), rows);
                self.panel_top = 0;
            }
            Follow => {
                let line = self.doc().line(self.doc().row());
                let target = line
                    .split_once("[[")
                    .and_then(|(_, s)| s.split_once("]]"))
                    .map(|(v, _)| v.split(['|', '#']).next().unwrap())
                    .context("No wiki link on this line")?;
                let path = self
                    .index
                    .files
                    .iter()
                    .find(|p| {
                        p.file_stem()
                            .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(target))
                            && matches!(p.extension().and_then(|e| e.to_str()), Some("md" | "txt"))
                    })
                    .cloned()
                    .context("Note not found")?;
                self.open(&path)?;
            }
            Daily => {
                ensure!(self.explorer.is_some(), "Open a folder for daily notes");
                let date = chrono::Local::now().format("%Y-%m-%d");
                let path = root.join(format!("{date}.md"));
                if !path.try_exists()? {
                    slate_editor::atomic_write(
                        &path,
                        format!("# {date}\n\n- [ ] \n").as_bytes(),
                        None,
                    )?;
                    self.rescan();
                }
                self.open(&path)?;
            }
            Task => self.toggle_task(self.doc().row()),
            Template => self
                .doc_mut()
                .edit("# Title\n\n## Notes\n\n\n## Tasks\n\n- [ ] \n\n## Related\n\n[[Project]]\n"),
            GitOpen | GitClone | GitInit | GitBranches | GitCreate | GitRename | GitMerge
            | GitHistory | GitFetch | GitPull | GitPush | GitOrigin | GitStage | GitUnstage
            | GitCommit | GitStashes | GitStash | GitAbort => self.git_command(cmd)?,
            Blame | History => {
                let path = self.path()?;
                let text = if cmd == Blame {
                    git::blame(&path, self.doc().row())?
                } else {
                    git::history(&path)?
                };
                self.info(cmd.info().1, text.lines().map(String::from).collect());
            }
            ServerSetup => {
                self.panel = Panel::Code;
                self.panel_top = 0;
            }
            RetryServer => {
                self.panel = Panel::Code;
                self.language = Language::default();
                self.catalog.refresh();
            }
            Lsp => {
                self.panel = Panel::Code;
                let target = self
                    .server_target()
                    .context("Open a supported language or project file")?;
                self.toggle_server(target.server);
            }
            AutoLsp => {
                ensure!(
                    !self.catalog.blocked,
                    "LSP disabled by MINDSLATE_DISABLE_LSP"
                );
                self.session.lsp_paused = !self.session.lsp_paused;
                self.reset_language();
                self.panel = Panel::Code;
                self.panel_top = 0;
            }
            Diagnostics if self.language.client.is_none() || self.language.project_only => {
                self.panel = Panel::Code;
                self.report("Enable a language server to receive diagnostics");
            }
            Diagnostics => {
                self.panel = Panel::List("Diagnostics".into(), self.language.errors.clone());
                self.panel_top = 0;
            }
            AutoComplete => {
                self.session.manual_completion = !self.session.manual_completion;
                self.status = if self.session.manual_completion {
                    "Suggestions · Ctrl+Space only"
                } else {
                    "Automatic suggestions enabled"
                }
                .into();
            }
            Complete => self.suggest(true),
            Definition | References | Signature => self.request(cmd, "")?,
            Shell if self.terminals.current().is_some() => {
                self.show_term = !self.show_term;
                self.term_focus = self.show_term;
            }
            PreviousTerminal | NextTerminal => {
                ensure!(!self.terminals.tabs.is_empty(), "Open a terminal first");
                self.terminals
                    .cycle(if cmd == PreviousTerminal { -1 } else { 1 });
                self.show_term = true;
                self.term_focus = true;
            }
            Shell | NewTerminal | PowerShell | CommandPrompt | Wsl | RunFile => {
                let (title, t) = if cmd == RunFile {
                    (self.doc().title().to_owned(), Terminal::run(&self.path()?)?)
                } else {
                    let program = match cmd {
                        CommandPrompt => PathBuf::from("cmd.exe"),
                        Wsl => PathBuf::from("wsl.exe"),
                        PowerShell => Terminal::powershell(),
                        _ if cfg!(windows) => Terminal::powershell(),
                        _ => PathBuf::from("/bin/sh"),
                    };
                    (
                        program
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        Terminal::start(
                            &root,
                            program.to_str().context("Invalid shell path")?,
                            &[],
                        )?,
                    )
                };
                self.terminals.add(&title, t);
                self.show_term = true;
                self.term_focus = true;
            }
        }
        Ok(())
    }
    pub fn path(&self) -> Result<PathBuf> {
        self.doc().path.clone().context("Save this file first")
    }
    pub fn info(&mut self, title: &str, lines: Vec<String>) {
        let rows = lines
            .into_iter()
            .map(|label| Location {
                path: PathBuf::new(),
                row: usize::MAX,
                label,
            })
            .collect();
        self.panel = Panel::List(title.to_owned(), rows);
        self.panel_top = 0;
    }
    pub fn toggle_task(&mut self, row: usize) {
        let line = self.doc().line(row);
        if let Some(i) = line
            .find("[ ]")
            .or_else(|| line.find("[x]"))
            .or_else(|| line.find("[X]"))
        {
            let d = self.doc_mut();
            let pos = d.offset(row, line[..i].chars().count() + 1);
            d.select(pos..pos + 1);
            d.edit(if line.as_bytes()[i + 1] == b' ' {
                "x"
            } else {
                " "
            });
        }
    }
    fn transform(&mut self, cmd: Cmd) {
        use Cmd::*;
        let d = self.doc_mut();
        let row = d.row();
        let line = d.line(row);
        match cmd {
            Duplicate => {
                d.go(d.offset(row, usize::MAX), false);
                d.edit(&format!("\n{line}"))
            }
            DeleteLine => {
                d.select(d.offset(row, 0)..d.offset(row + 1, 0));
                d.edit("")
            }
            Comment => {
                let prefix = if matches!(d.extension().as_str(), "py" | "sh" | "yaml" | "toml") {
                    "# "
                } else {
                    "// "
                };
                let next = line
                    .strip_prefix(prefix)
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{prefix}{line}"));
                d.select(d.offset(row, 0)..d.offset(row, usize::MAX));
                d.edit(&next);
            }
            _ => {
                let all = d.selection().is_empty();
                let s = if all { d.text() } else { d.selected() };
                let result = match cmd {
                    Upper => s.to_uppercase(),
                    Lower => s.to_lowercase(),
                    _ => {
                        let mut lines: Vec<_> = s.lines().collect();
                        match cmd {
                            Unique => {
                                let mut seen = HashSet::new();
                                lines.retain(|l| seen.insert(*l));
                            }
                            Sort => lines.sort(),
                            _ => lines.iter_mut().for_each(|s| *s = s.trim_end()),
                        }
                        lines.join("\n") + if s.ends_with('\n') { "\n" } else { "" }
                    }
                };
                if all {
                    d.replace(&result)
                } else {
                    d.edit(&result)
                }
            }
        }
    }
}
