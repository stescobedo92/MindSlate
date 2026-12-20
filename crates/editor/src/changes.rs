use crate::{atomic_write, read_indexable};
use anyhow::{Context, Result, bail, ensure};
use regex::{Regex, RegexBuilder};
use similar::{DiffTag, TextDiff};
use std::{
    fs,
    ops::Range,
    path::{Path, PathBuf},
    time::Duration,
};

pub fn pattern(term: &str, regex: bool, case: bool) -> Result<Regex> {
    ensure!(!term.is_empty(), "Enter a search pattern");
    let source = if regex {
        term.into()
    } else {
        regex::escape(term)
    };
    Ok(RegexBuilder::new(&source)
        .multi_line(true)
        .case_insensitive(!case)
        .build()?)
}

#[derive(Debug, Clone)]
pub struct Block {
    pub old: Range<usize>,
    pub new: Range<usize>,
}
pub fn blocks(before: &str, after: &str) -> Vec<Block> {
    TextDiff::configure()
        .timeout(Duration::from_millis(250))
        .diff_lines(before, after)
        .ops()
        .iter()
        .filter(|op| op.tag() != DiffTag::Equal)
        .map(|op| Block {
            old: op.old_range(),
            new: op.new_range(),
        })
        .collect()
}
/// Line ranges include their delimiters and support insertions at EOF.
pub fn merge(target: &str, remove: Range<usize>, source: &str, copy: Range<usize>) -> String {
    target
        .split_inclusive('\n')
        .take(remove.start)
        .chain(
            source
                .split_inclusive('\n')
                .skip(copy.start)
                .take(copy.len()),
        )
        .chain(target.split_inclusive('\n').skip(remove.end))
        .collect()
}

#[derive(Clone, Debug)]
pub struct Change {
    pub path: PathBuf,
    pub before: String,
    pub after: String,
    pub included: bool,
}
#[derive(Default, Debug)]
pub struct Batch(pub Vec<Change>);
impl Batch {
    pub fn preview(
        files: &[PathBuf],
        pattern: &Regex,
        replacement: &str,
        regex: bool,
    ) -> Result<Self> {
        let mut result = Self::default();
        let mut size = 0;
        for path in files {
            let Some(before) = read_indexable(path) else {
                continue;
            };
            if !pattern.is_match(&before) {
                continue;
            }
            let mut after = String::new();
            let mut end = 0;
            for caps in pattern.captures_iter(&before) {
                let m = caps.get(0).unwrap();
                after.push_str(&before[end..m.start()]);
                if regex {
                    caps.expand(replacement, &mut after)
                } else {
                    after.push_str(replacement)
                }
                ensure!(
                    after.len() <= 16 * 1024 * 1024,
                    "Replacement exceeds file limit"
                );
                end = m.end();
            }
            after.push_str(&before[end..]);
            ensure!(
                after.len() <= 16 * 1024 * 1024,
                "Replacement exceeds file limit"
            );
            if after != before {
                size += before.len() + after.len();
                ensure!(size <= 128 * 1024 * 1024, "Preview exceeds memory limit");
                result.0.push(Change {
                    path: path.clone(),
                    before,
                    after,
                    included: true,
                });
            }
        }
        Ok(result)
    }

    /// Check the entire plan first. A second check immediately before each
    /// rename protects intervening edits. Return the inverse plan for Undo.
    pub fn apply(&self, root: &Path, dirty: &[PathBuf]) -> Result<Self> {
        let root = root.canonicalize()?;
        let mut seen = std::collections::HashSet::new();
        let selected: Vec<_> = self.0.iter().filter(|c| c.included).collect();
        ensure!(!selected.is_empty(), "No files selected");
        for c in &selected {
            let path = c.path.canonicalize()?;
            ensure!(
                path.starts_with(&root) && seen.insert(path.clone()),
                "Duplicate or external file"
            );
            ensure!(
                !dirty.contains(&path),
                "Save changes to {} first",
                path.display()
            );
            ensure!(
                c.path.symlink_metadata()?.is_file() && fs::read(&path)? == c.before.as_bytes(),
                "Stale preview for {}",
                path.display()
            );
        }
        let mut inverse = Self::default();
        for c in selected {
            if let Err(error) = atomic_write(&c.path, c.after.as_bytes(), Some(c.before.as_bytes()))
            {
                let mut failed = Vec::new();
                for old in inverse.0.iter().rev() {
                    if atomic_write(&old.path, old.after.as_bytes(), Some(old.before.as_bytes()))
                        .is_err()
                    {
                        failed.push(old.path.display().to_string());
                    }
                }
                if !failed.is_empty() {
                    bail!(
                        "Write failed ({error}). Check rollback for {}",
                        failed.join(", ")
                    )
                }
                return Err(error).context("Batch rolled back");
            }
            inverse.0.push(Change {
                path: c.path.clone(),
                before: c.after.clone(),
                after: c.before.clone(),
                included: true,
            });
        }
        Ok(inverse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copy_hunk() {
        for (a, b) in [
            ("a\nb\n", "a\n"),
            ("abc", "x"),
            ("", "line"),
            ("one\n", "one\ntwo\n"),
        ] {
            let block = &blocks(a, b)[0];
            assert_eq!(merge(a, block.old.clone(), b, block.new.clone()), b);
        }
    }
}
