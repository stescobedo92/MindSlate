//! One search pass per query or document revision. Match positions are
//! character offsets so navigation agrees with Ropey even for multibyte text.
use crate::{Document, pattern};
use anyhow::{Context, Result, ensure};
use regex::Regex;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchAction {
    Previous,
    Next,
    Replace,
    All,
}

#[derive(Default)]
pub struct Search {
    query: String,
    revision: u64,
    regex: bool,
    case: bool,
    pattern: Option<Regex>,
    pub ranges: Vec<Range<usize>>,
    pub current: usize,
    pub error: Option<String>,
}
impl Search {
    pub fn refresh(&mut self, doc: &mut Document, query: &str, regex: bool, case: bool) {
        if self.pattern.is_some()
            && self.query == query
            && self.regex == regex
            && self.case == case
            && self.revision == doc.revision()
        {
            return;
        }
        self.query = query.to_owned();
        self.regex = regex;
        self.case = case;
        self.revision = doc.revision();
        self.ranges.clear();
        self.current = 0;
        self.error = None;
        self.pattern = None;
        if query.is_empty() {
            return;
        }
        let re = match pattern(query, regex, case) {
            Ok(re) => re,
            Err(e) => {
                self.error = Some(e.to_string().lines().last().unwrap_or_default().into());
                return;
            }
        };
        let text = doc.text();
        let (mut byte, mut count) = (0, 0);
        for m in re.find_iter(&text) {
            let start = count + text[byte..m.start()].chars().count();
            count = start + m.as_str().chars().count();
            self.ranges.push(start..count);
            byte = m.end();
        }
        self.pattern = Some(re);
        self.seek(doc, doc.selection().start);
    }
    fn seek(&mut self, doc: &mut Document, at: usize) {
        if self.ranges.is_empty() {
            return;
        }
        self.current = self.ranges.partition_point(|r| r.start < at) % self.ranges.len();
        doc.select(self.ranges[self.current].clone());
    }
    pub fn visible(&self, first: usize, last: usize) -> impl Iterator<Item = &Range<usize>> {
        let start = self.ranges.partition_point(|r| r.end < first);
        self.ranges[start..]
            .iter()
            .take_while(move |r| r.start <= last)
    }
    pub fn apply(
        &mut self,
        doc: &mut Document,
        action: SearchAction,
        replacement: &str,
    ) -> Result<usize> {
        ensure!(
            self.revision == doc.revision(),
            "Document changed. Refresh the search."
        );
        let total = self.ranges.len();
        ensure!(total != 0, "No matching text");
        if matches!(action, SearchAction::Next | SearchAction::Previous) {
            self.current = if action == SearchAction::Next {
                (self.current + 1) % total
            } else {
                (self.current + total - 1) % total
            };
            doc.select(self.ranges[self.current].clone());
            return Ok(0);
        }
        let re = self.pattern.as_ref().context("Enter a search pattern")?;
        let text = doc.text();
        let query = self.query.clone();
        let span = self.ranges[self.current].clone();
        let (n, at) = if action == SearchAction::All {
            let next = if self.regex {
                re.replace_all(&text, replacement)
            } else {
                re.replace_all(&text, regex::NoExpand(replacement))
            };
            ensure!(next != text, "Replacement leaves the document unchanged");
            doc.replace(&next);
            (total, 0)
        } else {
            let mut value = String::new();
            if self.regex {
                // Look up captures in the original context. Matching a selected
                // substring changes the meaning of anchors and word boundaries.
                let hit = re
                    .captures_iter(&text)
                    .nth(self.current)
                    .context("Match changed")?;
                hit.expand(replacement, &mut value);
            } else {
                value.push_str(replacement);
            }
            doc.select(span.clone());
            ensure!(
                value != doc.selected(),
                "Replacement leaves the match unchanged"
            );
            doc.edit(&value);
            (1, doc.cursor() + usize::from(span.is_empty()))
        };
        self.refresh(doc, &query, self.regex, self.case);
        self.seek(doc, at);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_wraps_and_replacement_can_be_undone_in_one_step() -> Result<()> {
        let mut d = Document::default();
        d.edit("🍉one ONE one");
        d.go(0, false);
        let mut s = Search::default();
        s.refresh(&mut d, "one", false, false);
        assert_eq!(d.selection(), 1..4);
        s.apply(&mut d, SearchAction::Previous, "")?;
        assert_eq!(d.selection(), 9..12);
        s.apply(&mut d, SearchAction::Next, "")?;
        s.apply(&mut d, SearchAction::Replace, "$1")?;
        assert_eq!(d.text(), "🍉$1 ONE one");
        assert_eq!(d.selected(), "ONE");
        assert_eq!(s.apply(&mut d, SearchAction::All, "")?, 2);
        assert_eq!(d.text(), "🍉$1  ");
        d.undo();
        assert_eq!(d.text(), "🍉$1 ONE one");
        assert!(s.apply(&mut d, SearchAction::Replace, "X").is_err());
        Ok(())
    }
    #[test]
    fn capture_expansion_empty_matches_and_invalid_patterns() -> Result<()> {
        let mut d = Document::default();
        d.edit("x1\nx2");
        d.go(0, false);
        let mut s = Search::default();
        s.refresh(&mut d, r"^x(\d)", true, true);
        s.apply(&mut d, SearchAction::Replace, "item $1")?;
        assert_eq!(d.text(), "item 1\nx2");
        assert_eq!(d.selected(), "x2");
        s.refresh(&mut d, "^", true, true);
        s.apply(&mut d, SearchAction::Next, "")?;
        assert_eq!(s.current, 0);
        s.apply(&mut d, SearchAction::Replace, "> ")?;
        assert_eq!(d.text(), "> item 1\nx2");
        assert_eq!(s.current, 1);
        s.refresh(&mut d, "[", true, true);
        assert!(s.error.is_some() && s.ranges.is_empty());
        Ok(())
    }
}
