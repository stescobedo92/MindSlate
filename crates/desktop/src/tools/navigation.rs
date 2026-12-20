//! Lexical navigation when language services are unavailable or disabled.
use crate::{app::*, commands::Cmd};
use anyhow::{Result, bail, ensure};
use slate_editor::Location;

fn word_at(line: &str, col: usize) -> String {
    let chars: Vec<_> = line.chars().collect();
    let is_word = |ch: char| ch == '_' || ch.is_alphanumeric();
    let mut start = col.min(chars.len());
    let mut end = start;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    chars[start..end].iter().collect()
}

impl Workbench {
    pub fn language_path(&self) -> Option<&std::path::Path> {
        self.explorer.as_ref()?;
        self.doc()
            .path
            .as_deref()
            .filter(|path| path.starts_with(&self.session.root))
    }
    pub fn local_navigation(&mut self, cmd: Cmd) -> Result<()> {
        let d = self.doc();
        let line = d.line(d.row());
        let word = word_at(&line, d.column());
        ensure!(!word.is_empty(), "Place the cursor on a symbol");
        if cmd == Cmd::Definition {
            let declaration = regex::Regex::new(&format!(
                r"\b(?:fn|func|def|function|struct|class|trait|let|const|var|type|enum|interface)\s+{}\b",
                regex::escape(&word)
            ))?;
            if let Some(row) = d.text().lines().position(|line| declaration.is_match(line)) {
                self.jump(row);
                self.status = "Local declaration".into();
                return Ok(());
            }
            if let Some(location) = self
                .index
                .symbols
                .iter()
                .find(|s| s.label == word && Some(&s.path) != d.path.as_ref())
                .cloned()
            {
                self.open(&location.path)?;
                self.jump(location.row);
                self.status = "Indexed declaration".into();
                return Ok(());
            }
            self.panel = Panel::Code;
            bail!("No indexed declaration for {word}. Enable a server for semantic navigation");
        }
        let reference = regex::Regex::new(&format!(r"\b{}\b", regex::escape(&word)))?;
        let path = d.path.clone().unwrap_or_default();
        let mut hits: Vec<_> = d
            .text()
            .lines()
            .enumerate()
            .filter(|(_, line)| reference.is_match(line))
            .take(2000)
            .map(|(row, line)| Location {
                path: path.clone(),
                row,
                label: line.trim().chars().take(140).collect(),
            })
            .collect();
        let index = self.index.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.job = Some(rx);
        self.status = "Searching for matching words…".into();
        std::thread::spawn(move || {
            hits.extend(
                index
                    .search(&reference)
                    .into_iter()
                    .filter(|hit| hit.path != path),
            );
            hits.truncate(2000);
            let _ = tx.send(Job::LocalReferences(word, hits));
        });
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn words_use_character_positions() {
        assert_eq!(super::word_at("λ  sample_β()", 7), "sample_β");
        assert_eq!(super::word_at("func()", 4), "func");
        assert_eq!(super::word_at("", 1), "");
    }
}
