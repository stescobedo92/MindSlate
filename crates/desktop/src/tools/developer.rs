use crate::{app::*, commands::Cmd};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use slate_editor::Location;
use slate_services::lsp;
use warpui::keymap::Keystroke;

impl Workbench {
    pub fn term_key(&mut self, k: Keystroke) -> Result<()> {
        let text = if (k.ctrl || k.cmd) && k.key.eq_ignore_ascii_case("v") {
            self.clip()?.get_text()?
        } else if k.ctrl && k.key.len() == 1 {
            char::from(k.key.as_bytes()[0] & 31).to_string()
        } else {
            match k.key.as_str() {
                "enter" => "\r",
                "backspace" => "\x7f",
                "tab" => "\t",
                "up" => "\x1b[A",
                "down" => "\x1b[B",
                "right" => "\x1b[C",
                "left" => "\x1b[D",
                "home" => "\x1b[H",
                "end" => "\x1b[F",
                "delete" => "\x1b[3~",
                _ => return Ok(()),
            }
            .into()
        };
        if let Some(t) = self.terminals.current_mut() {
            t.write(&text)?
        }
        Ok(())
    }
    pub fn request(&mut self, cmd: Cmd, name: &str) -> Result<()> {
        // A reused server may still have the previous tab attached between
        // a tab switch and the next event-loop tick.
        if !self.language.checked && (!self.catalog.scanning() || self.language.client.is_some()) {
            self.start_language()?;
        }
        if self.language.project_only {
            self.panel = Panel::Code;
            bail!("Open a source file to navigate symbols")
        }
        if self
            .language
            .client
            .as_ref()
            .is_some_and(|client| !client.ready)
        {
            self.language.queued = Some((
                cmd,
                name.to_string(),
                self.doc().revision(),
                self.doc().cursor(),
            ));
            self.report("Waiting for the language server to start");
            return Ok(());
        }
        if self.language.client.is_none() && matches!(cmd, Cmd::Definition | Cmd::References) {
            return self.local_navigation(cmd);
        }
        // Local suggestions keep ordinary text editing useful without an LSP.
        if cmd == Cmd::Complete && self.language.client.is_none() {
            let d = self.doc();
            let prefix = d.segment(d.row(), 0, d.column());
            let prefix = prefix
                .rsplit(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
                .unwrap_or_default();
            let mut words = std::collections::BTreeSet::new();
            for row in d.row().saturating_sub(300)..(d.row() + 301).min(d.lines()) {
                let line = d.segment(row, 0, 2048);
                for word in line.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
                    if word.len() > prefix.len().max(1) && word.starts_with(prefix) {
                        words.insert(word.to_owned());
                    }
                }
            }
            ensure!(!words.is_empty(), "No matching words in this document");
            self.panel = Panel::Complete(
                words
                    .into_iter()
                    .take(200)
                    .map(|word| serde_json::json!({"label":word}))
                    .collect(),
            );
            self.panel_top = 0;
            self.status = "Suggestions from this document".into();
            return Ok(());
        }
        if self.language.client.is_none() {
            self.panel = Panel::Code;
            bail!("{} needs a language server", cmd.info().1);
        }
        let method = match cmd {
            Cmd::References => "references",
            Cmd::Definition => "definition",
            Cmd::Rename => "rename",
            Cmd::Complete => "completion",
            Cmd::Signature => "signatureHelp",
            _ => bail!("Unknown request"),
        };
        let d = self.doc();
        if cmd == Cmd::Rename {
            ensure!(!d.dirty(), "Save this file before renaming")
        }
        let row = d.row();
        let col = d
            .line(row)
            .chars()
            .take(d.column())
            .map(char::len_utf16)
            .sum();
        let rev = d.revision();
        let text = (self.language.synced != Some(rev)).then(|| d.text());
        let client = self
            .language
            .client
            .as_mut()
            .context("Enable LSP in the Code menu")?;
        if let Some(text) = text {
            client.sync(&text)?;
            self.language.synced = Some(rev)
        }
        let id = client.request(method, row, col, name)?;
        self.language.pending = Some((id, cmd, rev));
        self.status = format!("LSP · {method}…");
        Ok(())
    }
    pub fn check_lsp(&mut self) -> Result<bool> {
        let mut changed = false;
        if !self.language.checked && !self.catalog.scanning() {
            self.start_language()?;
            changed = true;
        }
        let Some(client) = self.language.client.as_mut() else {
            return Ok(changed);
        };
        let was_ready = client.ready;
        let events = client.poll()?;
        changed |= was_ready != client.ready;
        if self.language.project_only {
            return Ok(changed);
        }
        let doc = &self.docs[self.active];
        if client.ready
            && self.language.synced != Some(doc.revision())
            && self.language.changed.is_none()
        {
            client.sync(&doc.text())?;
            self.language.synced = Some(doc.revision());
            changed = true;
        }
        if client.ready
            && let Some((cmd, name, revision, cursor)) = self.language.queued.take()
            && doc.revision() == revision
            && doc.cursor() == cursor
        {
            if let Err(e) = self.request(cmd, &name) {
                self.report(e.to_string());
            }
            changed = true;
        }
        for event in events {
            if event["method"] == "textDocument/publishDiagnostics" {
                let params = &event["params"];
                let Some(client) = self.language.client.as_ref() else {
                    break;
                };
                if params["uri"] != client.uri
                    || params["version"]
                        .as_i64()
                        .is_some_and(|v| v != client.version)
                {
                    continue;
                }
                self.language.errors = params["diagnostics"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|d| Location {
                        path: client.path.clone(),
                        row: d["range"]["start"]["line"].as_u64().unwrap_or(0) as usize,
                        label: d["message"].as_str().unwrap_or_default().to_owned(),
                    })
                    .collect();
                if matches!(&self.panel,Panel::List(title,_) if title=="Diagnostics") {
                    self.command(Cmd::Diagnostics)?
                }
                changed = true;
            } else if let Some((id, cmd, revision)) = self.language.pending
                && event["id"].as_u64() == Some(id)
            {
                self.language.pending = None;
                if revision != self.doc().revision() {
                    continue;
                }
                if let Some(message) = event["error"]["message"].as_str() {
                    self.report(message.to_owned());
                } else if let Err(e) = self.answer(cmd, &event["result"]) {
                    self.report(e.to_string());
                }
                changed = true;
            }
        }
        Ok(changed)
    }
    fn answer(&mut self, cmd: Cmd, value: &Value) -> Result<()> {
        self.panel_top = 0;
        self.status = "LSP ready".into();
        match cmd {
            Cmd::Definition | Cmd::References => {
                let items = if let Some(rows) = value.as_array() {
                    rows.iter().filter_map(lsp::location).collect::<Vec<_>>()
                } else {
                    lsp::location(value).into_iter().collect()
                };
                let target = items.first().context("No locations")?;
                if cmd == Cmd::Definition {
                    self.open(&target.path)?;
                    self.jump(target.row)
                } else {
                    self.panel = Panel::List("References".into(), items)
                }
            }
            Cmd::Rename => {
                ensure!(!self.doc().dirty(), "Source changed");
                let root = &self
                    .language
                    .client
                    .as_ref()
                    .context("Server stopped")?
                    .root;
                ensure!(
                    self.explorer.is_some() && root == &self.session.root,
                    "Open this file's project folder to rename across files"
                );
                self.show_batch(lsp::rename(root, value)?);
            }
            Cmd::Complete => {
                let items = value
                    .as_array()
                    .or_else(|| value["items"].as_array())
                    .context("No completions")?;
                self.panel = Panel::Complete(items.iter().take(250).cloned().collect())
            }
            Cmd::Signature => {
                let lines = value["signatures"]
                    .as_array()
                    .context("No signatures")?
                    .iter()
                    .filter_map(|s| s["label"].as_str().map(String::from))
                    .collect();
                self.info("Parameter hints", lines)
            }
            _ => {}
        }
        Ok(())
    }
    pub fn complete(&mut self, item: Value) -> Result<()> {
        if item["textEdit"]["range"].is_object() {
            let text = lsp::edit(&self.doc().text(), &[item["textEdit"].clone()])?;
            self.doc_mut().replace(&text);
        } else {
            let label = item["insertText"]
                .as_str()
                .or_else(|| item["label"].as_str())
                .context("No insertion text")?;
            let doc = self.doc_mut();
            let prefix = doc
                .line(doc.row())
                .chars()
                .take(doc.column())
                .collect::<String>();
            let n = prefix
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .count();
            doc.go(doc.cursor() - n, true);
            doc.edit(label)
        }
        self.panel = Panel::None;
        Ok(())
    }
}
