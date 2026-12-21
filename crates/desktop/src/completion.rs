//! A suggestion list belongs to a single revision and cursor. Dismissing the
//! list drops its request id so a delayed LSP response cannot reopen it.
#[cfg(test)]
mod tests;
mod words;
use crate::app::Workbench;
use serde_json::Value;
use slate_editor::Document;
use std::ops::Range;

const LIMIT: usize = 100;

#[derive(Debug)]
pub struct Suggestion {
    pub label: String,
    pub kind: &'static str,
    range: Range<usize>,
    insert: String,
}

pub struct Completion {
    revision: u64,
    cursor: usize,
    prefix: String,
    pub selected: usize,
    pub items: Vec<Suggestion>,
    pub request: Option<u64>,
    pub manual: bool,
}

impl Completion {
    pub fn start(doc: &Document, manual: bool) -> Option<Self> {
        if !doc.selection().is_empty() {
            return None;
        }
        let col = doc.column();
        let before = doc.segment(doc.row(), col.saturating_sub(256), 256.min(col));
        let prefix = before
            .rsplit(|c| !words::identifier(c))
            .next()
            .unwrap_or_default();
        let count = prefix.chars().count();
        let ext = doc.extension();
        let tag =
            before.ends_with('<') && matches!(crate::languages::grammar(&ext), "xml" | "html");
        let context = before.strip_suffix(prefix).unwrap_or_default();
        let member = context.ends_with('.') || context.ends_with("::") || context.ends_with("->");
        if count == 256
            || (!manual && !tag && !member && (count < 2 || prefix.starts_with(char::is_numeric)))
        {
            return None;
        }

        let cursor = doc.cursor();
        let range = cursor - count..cursor;
        let mut items = Vec::new();
        if !member || manual || !prefix.is_empty() {
            let folded = prefix.to_lowercase();
            let mut add = |word: &str, kind| {
                if word != prefix
                    && word.to_lowercase().starts_with(&folded)
                    && !items.iter().any(|item: &Suggestion| item.label == word)
                {
                    items.push(Suggestion {
                        label: word.into(),
                        kind,
                        range: range.clone(),
                        insert: word.into(),
                    });
                }
            };
            if !member {
                for word in words::keywords(&ext).split_whitespace() {
                    add(word, "Keyword");
                }
            }
            for word in words::nearby(doc, prefix) {
                add(&word, "Document");
            }
            items.sort_by_key(|v| !v.label.starts_with(prefix));
            items.truncate(LIMIT);
        }
        Some(Self {
            revision: doc.revision(),
            cursor,
            prefix: prefix.into(),
            selected: 0,
            items,
            request: None,
            manual,
        })
    }

    pub fn current(&self, doc: &Document) -> bool {
        self.revision == doc.revision() && self.cursor == doc.cursor() && doc.selection().is_empty()
    }

    pub fn step(&mut self, delta: isize) {
        let count = self.items.len().max(1);
        self.selected = (self.selected as isize + delta).rem_euclid(count as isize) as usize;
    }

    /// The client advertises plain text only. Reject unsupported or malformed
    /// edits rather than putting snippet placeholders in the document.
    pub fn merge(&mut self, doc: &Document, result: &Value) {
        if !self.current(doc) {
            return;
        }
        let Some(items) = result.as_array().or_else(|| result["items"].as_array()) else {
            return;
        };
        let row = doc.row();
        let pos = |p: &Value| {
            if p["line"].as_u64()? != row as u64 {
                return None;
            }
            doc.utf16_offset(row, usize::try_from(p["character"].as_u64()?).ok()?)
        };

        let prefix = self.prefix.to_lowercase();
        let mut matches: Vec<_> = items
            .iter()
            .filter_map(|item| {
                let label = item["label"].as_str()?;
                let filter = item["filterText"].as_str().unwrap_or(label);
                if item["insertTextFormat"] == 2
                    || label.trim().is_empty()
                    || !filter.to_lowercase().starts_with(&prefix)
                {
                    return None;
                }
                Some((
                    !filter.starts_with(&self.prefix),
                    item["sortText"].as_str().unwrap_or(label),
                    label,
                    item,
                ))
            })
            .collect();
        matches.sort_by_key(|&(case, key, _, _)| (case, key));

        let mut merged = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let previous = self
            .items
            .get(self.selected)
            .filter(|_| self.selected != 0)
            .map(|v| v.label.clone());
        for (_, _, label, item) in matches {
            let edit = &item["textEdit"];
            let (range, insert) = if edit.is_object() {
                let r = edit.get("range").unwrap_or(&edit["replace"]);
                let (Some(a), Some(b), Some(text)) =
                    (pos(&r["start"]), pos(&r["end"]), edit["newText"].as_str())
                else {
                    continue;
                };
                if a > self.cursor || b < self.cursor {
                    continue;
                }
                (a..b, text)
            } else {
                (
                    self.cursor - self.prefix.chars().count()..self.cursor,
                    item["insertText"].as_str().unwrap_or(label),
                )
            };
            if insert.is_empty()
                || (insert == self.prefix
                    && range.end == self.cursor
                    && range.len() == self.prefix.chars().count())
                || !seen.insert(label.to_owned())
            {
                continue;
            }
            let kind = match item["kind"].as_u64() {
                Some(2) => "Method",
                Some(3) => "Function",
                Some(5) => "Field",
                Some(6) => "Variable",
                Some(7) => "Class",
                Some(8) => "Interface",
                Some(9) => "Module",
                Some(10) => "Property",
                Some(14) => "Keyword",
                Some(21) => "Constant",
                Some(22) => "Struct",
                _ => "LSP",
            };
            merged.push(Suggestion {
                label: label.into(),
                kind,
                range,
                insert: insert.into(),
            });
            if merged.len() == LIMIT {
                break;
            }
        }
        merged.extend(
            self.items
                .drain(..)
                .filter(|v| !seen.contains(&v.label))
                .take(LIMIT - merged.len()),
        );
        self.selected = merged
            .iter()
            .position(|v| Some(&v.label) == previous.as_ref())
            .unwrap_or_default();
        self.items = merged;
    }

    fn apply(&self, doc: &mut Document, index: usize) {
        if let Some(item) = self.items.get(index)
            && self.current(doc)
        {
            doc.replace_range(item.range.clone(), &item.insert);
        }
    }
}

impl Workbench {
    pub fn suggest(&mut self, manual: bool) {
        self.completion = Completion::start(self.doc(), manual);
        if manual {
            self.status = if self
                .completion
                .as_ref()
                .is_some_and(|c| !c.items.is_empty())
            {
                "Suggestions · Tab or Enter to accept"
            } else if self.language.client.is_some() && !self.language.project_only {
                "Requesting suggestions…"
            } else {
                "No matching suggestions"
            }
            .into();
        }
    }

    pub fn accept_suggestion(&mut self, index: usize) {
        if let Some(list) = self.completion.take() {
            list.apply(self.doc_mut(), index);
        }
    }
}
