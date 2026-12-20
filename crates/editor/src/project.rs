use crate::atomic_write;
use anyhow::{Context, Result};
use ignore::WalkBuilder;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::LazyLock,
};

#[derive(Clone, Debug)]
pub struct Location {
    pub path: PathBuf,
    pub row: usize,
    pub label: String,
}
#[derive(Default)]
pub struct Index {
    pub files: Vec<PathBuf>,
    pub symbols: Vec<Location>,
    pub links: Vec<Location>,
    pub skipped: usize,
}
static SYMBOL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*(?:(?:pub|export|async|public|private|static|default|unsafe)\s+)*(?:fn|def|struct|func|class|impl|trait|enum|interface|function|const|let|type|mod|var|#{1,6})\s+([\w.$-]+)").unwrap()
});
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\[([^]|#]+)(?:[|#][^]]*)?\]\]").unwrap());

pub const INDEX_LIMIT: u64 = 4 * 1024 * 1024;
pub fn read_indexable(path: &Path) -> Option<String> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > INDEX_LIMIT {
        return None;
    }
    fs::read_to_string(path).ok().filter(|t| !t.contains('\0'))
}
impl Index {
    /// Paths are absolute. A limited text pass collects navigation hints,
    /// independent of any installed language servers.
    pub fn scan(root: &Path) -> Self {
        let mut index = Self::default();
        for entry in WalkBuilder::new(root)
            .require_git(false)
            .follow_links(false)
            .build()
        {
            let Ok(entry) = entry else {
                index.skipped += 1;
                continue;
            };
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let path = entry.into_path();
            if let Some(text) = read_indexable(&path) {
                for (row, line) in text.lines().enumerate() {
                    if let Some(cap) = SYMBOL.captures(line) {
                        index.symbols.push(Location {
                            path: path.clone(),
                            row,
                            label: cap[1].into(),
                        });
                    }
                    for cap in LINK.captures_iter(line) {
                        index.links.push(Location {
                            path: path.clone(),
                            row,
                            label: cap[1].trim().to_owned(),
                        });
                    }
                }
            } else {
                index.skipped += 1
            }
            index.files.push(path);
        }
        index.files.sort();
        index
    }
    pub fn search(&self, pattern: &Regex) -> Vec<Location> {
        let mut hits = Vec::new();
        for path in &self.files {
            if let Some(text) = read_indexable(path) {
                for (row, line) in text.lines().enumerate() {
                    if let Some(hit) = pattern.find(line) {
                        let start = line.floor_char_boundary(hit.start().saturating_sub(36));
                        hits.push(Location {
                            path: path.clone(),
                            row,
                            label: line[start..].trim().chars().take(140).collect(),
                        });
                        if hits.len() >= 2000 {
                            return hits;
                        }
                    }
                }
            }
        }
        hits
    }
}

/// Lower scores rank compact subsequences and earlier matches first.
pub fn fuzzy(query: &str, candidate: &str) -> Option<usize> {
    let candidate = candidate.to_lowercase();
    let mut remainder = candidate.as_str();
    let mut cost = 0;
    for c in query.to_lowercase().chars().filter(|c| !c.is_whitespace()) {
        let offset = remainder.find(c)?;
        cost += offset + usize::from(offset != 0) * 8;
        remainder = &remainder[offset + c.len_utf8()..];
    }
    Some(cost)
}

/// Per-user state never comes from a checked-in project file.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub root: PathBuf,
    pub tabs: Vec<(PathBuf, usize)>,
    pub active: usize,
    pub light: bool,
    pub patterns: Vec<String>,
    pub languages: BTreeSet<String>,
    pub font_size: u8,
}
impl Session {
    fn file(root: &Path) -> Result<PathBuf> {
        let mut hash = DefaultHasher::new();
        root.hash(&mut hash);
        let home = std::env::var_os(if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "HOME"
        })
        .context("No user directory")?;
        Ok(PathBuf::from(home)
            .join(".mindslate")
            .join(format!("{:016x}.json", hash.finish())))
    }
    pub fn load(root: &Path) -> Self {
        Self::file(root)
            .ok()
            .and_then(|p| fs::read(p).ok())
            .and_then(|s| serde_json::from_slice::<Self>(&s).ok())
            .filter(|s| s.root == root)
            .unwrap_or_else(|| Self {
                root: root.to_owned(),
                font_size: 15,
                ..Default::default()
            })
    }
    pub fn persist(&self) -> Result<()> {
        let path = Self::file(&self.root)?;
        fs::create_dir_all(path.parent().unwrap())?;
        let old = fs::read(&path).ok();
        atomic_write(&path, &serde_json::to_vec_pretty(self)?, old.as_deref())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_subsequence() {
        assert!(fuzzy("jsn", "Json") < fuzzy("jsn", "logs.json"));
        assert_eq!(fuzzy("snj", "json"), None);
        assert!(fuzzy("日語", "日本語").is_some());
    }
}
