use crate::{app::*, canvas::Action, commands::Cmd};
use anyhow::{Context, Result, ensure};
use slate_editor::{Encoding as Codec, SearchAction, fuzzy, pattern};
use std::{sync::mpsc, thread};
use warpui::keymap::Keystroke;

pub struct Choice {
    pub name: String,
    pub hint: String,
    pub index: usize,
}
impl Workbench {
    pub fn choices(&self, p: &Prompt) -> Vec<Choice> {
        use Cmd::*;
        let mut choices = Vec::new();
        let mut add = |index: usize, name: String, hint: String| {
            if let Some(score) = fuzzy(&p.query, &name) {
                choices.push((score, Choice { name, hint, index }))
            }
        };
        match p.mode {
            Mode::Menu(_) | Mode::Context | Mode::Command(Palette) => {
                for (i, cmd) in Cmd::ALL.iter().enumerate() {
                    if *cmd == RunFile && self.run_disabled().is_some() {
                        continue;
                    }
                    let (group, name, key) = cmd.info();
                    if p.mode == Mode::Context
                        && !matches!(
                            cmd,
                            Copy | Cut
                                | Paste
                                | All
                                | PrettyJson
                                | Minify
                                | Validate
                                | Tree
                                | Extract
                        )
                    {
                        continue;
                    }
                    if let Mode::Menu(g) = p.mode
                        && g != group
                    {
                        continue;
                    }
                    add(
                        i,
                        if *cmd == AutoLsp && self.session.lsp_paused {
                            "Resume automatic language servers".into()
                        } else if *cmd == AutoComplete {
                            if self.session.manual_completion {
                                "Enable automatic suggestions"
                            } else {
                                "Disable automatic suggestions"
                            }
                            .into()
                        } else if *cmd == Lsp
                            && let Some(t) = self.server_target()
                        {
                            format!(
                                "{} {} server",
                                if self.session.disabled_languages.contains(t.server.id) {
                                    "Enable"
                                } else {
                                    "Disable"
                                },
                                t.server.name
                            )
                        } else {
                            name.into()
                        },
                        if key.is_empty() {
                            group.into()
                        } else {
                            key.into()
                        },
                    )
                }
            }
            Mode::Command(ColorTheme) => {
                for (i, &(scheme, light, name)) in crate::themes::PRESETS.iter().enumerate() {
                    let hint = if self.session.scheme == scheme && self.session.light == light {
                        "Current"
                    } else {
                        ""
                    };
                    add(i, name.into(), hint.into());
                }
            }
            Mode::Command(Files) => {
                for (i, path) in self.index.files.iter().enumerate() {
                    let rel = path.strip_prefix(&self.session.root).unwrap_or(path);
                    add(i, rel.to_string_lossy().into_owned(), "File".into())
                }
            }
            Mode::Command(Symbols) => {
                for (i, s) in self.index.symbols.iter().enumerate() {
                    add(
                        i,
                        s.label.clone(),
                        format!(
                            "{} · {}",
                            s.path.file_name().unwrap_or_default().to_string_lossy(),
                            s.row + 1
                        ),
                    )
                }
            }
            Mode::Command(Patterns) => {
                for (i, s) in self.session.patterns.iter().enumerate() {
                    add(i, s.clone(), "Regex".into())
                }
            }
            Mode::Encoding => {
                for (i, s) in ["UTF-8", "UTF-8 BOM", "UTF-16 LE", "UTF-16 BE"]
                    .iter()
                    .enumerate()
                {
                    add(i, s.to_string(), "Encoding".into())
                }
            }
            _ => {}
        }
        if p.mode == Mode::Context {
            let order = [
                PrettyJson, Minify, Validate, Tree, Extract, Cut, Copy, Paste, All,
            ];
            for (score, c) in &mut choices {
                *score = order
                    .iter()
                    .position(|cmd| *cmd == Cmd::ALL[c.index])
                    .unwrap_or(order.len());
            }
        }
        choices.sort_by_key(|c| c.0);
        choices.into_iter().map(|(_, c)| c).collect()
    }
    pub fn search_action(&mut self, op: SearchAction) -> Result<()> {
        let p = self
            .prompt
            .as_mut()
            .filter(|p| p.local())
            .context("Open Find or Replace")?;
        let n = p
            .matches
            .apply(&mut self.docs[self.active], op, &p.replacement)?;
        if n > 0 {
            self.status = format!("Replaced {n} {}", if n == 1 { "match" } else { "matches" });
        }
        p.select_all = false;
        Ok(())
    }
    pub fn prompt_key(&mut self, k: Keystroke) -> Result<()> {
        let p = self.prompt.as_mut().unwrap();
        let key = k.key.to_lowercase();
        if p.local() {
            match key.as_str() {
                "h" | "f" if (k.ctrl || k.cmd) && !k.shift => {
                    p.mode = Mode::Command(if key == "h" { Cmd::Replace } else { Cmd::Find });
                    p.second = false;
                    p.select_all = true;
                    return Ok(());
                }
                "z" if k.ctrl || k.cmd => {
                    if k.shift {
                        self.doc_mut().redo()
                    } else {
                        self.doc_mut().undo()
                    }
                    return Ok(());
                }
                "f3" | "enter" => {
                    let op = if k.shift {
                        SearchAction::Previous
                    } else if key == "enter" && p.double() && (k.cmd || k.ctrl) && k.alt {
                        SearchAction::All
                    } else if key == "enter" && p.second {
                        SearchAction::Replace
                    } else {
                        SearchAction::Next
                    };
                    return self.search_action(op);
                }
                _ => {}
            }
        }
        match key.as_str() {
            "backspace" => {
                if k.ctrl {
                    p.input().clear()
                } else {
                    p.input().pop();
                }
                p.selected = 0
            }
            "a" if k.ctrl || k.cmd => {
                p.select_all = true;
                p.selected = 0
            }
            "v" if k.ctrl || k.cmd => {
                let s = self.clip()?.get_text()?;
                self.prompt.as_mut().unwrap().input().push_str(&s)
            }
            "up" => p.selected = p.selected.saturating_sub(1),
            "down" => p.selected += 1,
            "tab" if p.double() => {
                p.select_all = false;
                p.second = !p.second;
            }
            "r" if k.alt && p.search() => self.regex = !self.regex,
            "c" if k.alt && p.search() => self.case = !self.case,
            "enter" => self.submit(None)?,
            _ => {}
        }
        Ok(())
    }
    pub fn submit(&mut self, picked: Option<usize>) -> Result<()> {
        use Cmd::*;
        let p = self.prompt.take().context("No open prompt")?;
        let items = self.choices(&p);
        let index = picked
            .or_else(|| {
                items
                    .get(p.selected.min(items.len().saturating_sub(1)))
                    .map(|c| c.index)
            })
            .unwrap_or(0);
        if items.is_empty()
            && matches!(
                p.mode,
                Mode::Menu(_)
                    | Mode::Context
                    | Mode::Encoding
                    | Mode::Command(Palette | Files | Symbols | Patterns | ColorTheme)
            )
        {
            self.prompt = Some(p);
            anyhow::bail!("No results")
        }
        match p.mode {
            Mode::TabName => {
                self.doc_mut().rename_tab(&p.query)?;
                self.status = format!("Tab renamed · {}", self.doc().title());
            }
            Mode::Menu(_) | Mode::Context | Mode::Command(Palette) => {
                self.command(*Cmd::ALL.get(index).context("Command changed")?)?
            }
            Mode::Command(ColorTheme) => {
                let &(scheme, light, name) =
                    crate::themes::PRESETS.get(index).context("Unknown theme")?;
                self.session.scheme = scheme;
                self.session.light = light;
                self.status = format!("Color theme · {name}");
            }
            Mode::Command(Files) => self.open(
                &self
                    .index
                    .files
                    .get(index)
                    .context("Index changed")?
                    .clone(),
            )?,
            Mode::Command(Symbols) => {
                let item = self
                    .index
                    .symbols
                    .get(index)
                    .context("Symbol index changed")?
                    .clone();
                self.open(&item.path)?;
                self.jump(item.row)
            }
            Mode::Command(cmd @ (GitClone | GitCommit | GitCreate | GitRename | GitOrigin)) => {
                self.git_input(cmd, &p.query)?
            }
            Mode::Command(Goto) => self.jump(p.query.trim().parse::<usize>()?.saturating_sub(1)),
            Mode::Command(Rename) => {
                ensure!(!p.query.trim().is_empty(), "Enter a new name");
                self.request(Rename, &p.query)?
            }
            Mode::Command(Patterns) => {
                self.query = self
                    .session
                    .patterns
                    .get(index)
                    .context("Patterns changed")?
                    .clone();
                self.regex = true;
                self.command(Find)?
            }
            Mode::Command(Extract) => {
                let s = slate_formats::extract(&self.doc().text(), &p.query)?;
                self.info(&p.query, s.lines().map(String::from).collect());
            }
            Mode::Command(cmd) => {
                self.query = p.query;
                let re = pattern(&self.query, self.regex, self.case)?;
                match cmd {
                    Project | Batch => {
                        ensure!(self.explorer.is_some(), "Open a project folder first");
                        ensure!(
                            !self.scan.as_ref().is_some_and(|s| !s.names_ready),
                            "Waiting for file names"
                        );
                        let index = self.index.clone();
                        let regex = self.regex;
                        let (tx, rx) = mpsc::channel();
                        self.job = Some(rx);
                        self.status = "Searching workspace…".into();
                        thread::spawn(move || {
                            let result = if cmd == Project {
                                Job::Search(index.search(&re))
                            } else {
                                Job::Preview(slate_editor::Batch::preview(
                                    &index.files,
                                    &re,
                                    &p.replacement,
                                    regex,
                                ))
                            };
                            let _ = tx.send(result);
                        });
                    }
                    _ => {}
                }
            }
            Mode::Cell(r, c) => {
                if let Panel::Table(rows) = &mut self.panel {
                    *rows
                        .get_mut(r)
                        .and_then(|row| row.get_mut(c))
                        .context("Table changed")? = p.query;
                    let text = slate_formats::write_table(rows)?;
                    self.doc_mut().replace(&text)
                }
            }
            Mode::Encoding => {
                let enc = *[Codec::Utf8, Codec::Utf8Bom, Codec::Utf16Le, Codec::Utf16Be]
                    .get(index)
                    .context("Unknown text encoding")?;
                let d = self.doc_mut();
                d.set_format(enc, d.crlf())
            }
        }
        Ok(())
    }
    pub fn tool_action(&mut self, action: Action) -> Result<()> {
        match action {
            Action::Pick(index) => self.submit(Some(index))?,
            Action::Regex => self.regex = !self.regex,
            Action::Case => self.case = !self.case,
            Action::Field(second) => {
                if let Some(p) = &mut self.prompt {
                    p.select_all = false;
                    p.second = second
                }
            }
            Action::SavePattern => {
                if let Some(p) = &self.prompt {
                    pattern(&p.query, true, self.case)?;
                    if !self.session.patterns.contains(&p.query) {
                        self.session.patterns.push(p.query.clone())
                    }
                    self.status = "Pattern saved".into();
                }
            }
            Action::Cell(r, c) => {
                if let Panel::Table(rows) = &self.panel {
                    let mut p = Prompt::new(Mode::Cell(r, c));
                    p.select_all = true;
                    p.query = rows
                        .get(r)
                        .and_then(|row| row.get(c))
                        .context("Table changed")?
                        .clone();
                    self.prompt = Some(p);
                }
            }
            Action::SelectRow(i) => {
                if let Panel::List(_, items) = &self.panel {
                    let item = items.get(i).context("Results changed")?.clone();
                    if item.row != usize::MAX {
                        if !item.path.as_os_str().is_empty()
                            && Some(&item.path) != self.doc().path.as_ref()
                        {
                            self.open(&item.path)?
                        }
                        self.jump(item.row)
                    }
                }
            }
            Action::TerminalFocus => self.term_focus = true,
            Action::TerminalLine(line) => {
                self.term_focus = true;
                if let Some(t) = self.terminals.current()
                    && let Some((path, row)) = slate_services::terminal::source_location(&line)
                {
                    let target = t.root.join(path).canonicalize()?;
                    ensure!(
                        target.starts_with(&t.root)
                            || (self.explorer.is_some() && target.starts_with(&self.session.root)),
                        "Path outside project"
                    );
                    self.open(&target)?;
                    self.jump(row);
                }
            }
            Action::TerminalTab(i) => {
                self.terminals.select(i);
                self.term_focus = true;
            }
            Action::Stop(i) => {
                self.terminals.close(i);
                self.show_term = self.terminals.current().is_some();
                self.term_focus = self.show_term;
            }
            other => self.review_action(other)?,
        }
        Ok(())
    }
}
