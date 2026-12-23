use crate::atomic_write;
use anyhow::{Context, Result};
use ignore::WalkBuilder;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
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
#[derive(Clone, Default)]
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
    pub fn paths(root: &Path, cancelled: impl Fn() -> bool) -> Self {
        let mut index = Self::default();
        for entry in WalkBuilder::new(root)
            .require_git(false)
            .follow_links(false)
            .build()
        {
            if cancelled() {
                break;
            }
            let Ok(entry) = entry else {
                index.skipped += 1;
                continue;
            };
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            index.files.push(entry.into_path());
        }
        index.files.sort();
        index
    }
    pub fn scan(root: &Path) -> Self {
        let mut index = Self::paths(root, || false);
        index.collect_symbols(|| false);
        index
    }
    /// Build content metadata separately so file navigation can be published first.
    pub fn collect_symbols(&mut self, cancelled: impl Fn() -> bool) {
        self.symbols.clear();
        self.links.clear();
        for path in &self.files {
            if cancelled() {
                break;
            }
            if let Some(text) = read_indexable(path) {
                Self::parse(path, &text, &mut self.symbols, &mut self.links);
            } else {
                self.skipped += 1;
            }
        }
    }
    fn parse(path: &Path, text: &str, symbols: &mut Vec<Location>, links: &mut Vec<Location>) {
        for (row, line) in text.lines().enumerate() {
            if let Some(cap) = SYMBOL.captures(line) {
                symbols.push(Location {
                    path: path.to_owned(),
                    row,
                    label: cap[1].into(),
                });
            }
            if line.contains("[[") {
                for cap in LINK.captures_iter(line) {
                    links.push(Location {
                        path: path.to_owned(),
                        row,
                        label: cap[1].trim().to_owned(),
                    });
                }
            }
        }
    }
    /// A normal save updates one known file. New files need an ignore-aware walk.
    pub fn update(&mut self, path: &Path, text: &str) -> bool {
        if self
            .files
            .binary_search_by(|p| p.as_path().cmp(path))
            .is_err()
        {
            return false;
        }
        self.symbols.retain(|s| s.path != path);
        self.links.retain(|s| s.path != path);
        if text.len() as u64 <= INDEX_LIMIT && !text.contains('\0') {
            Self::parse(path, text, &mut self.symbols, &mut self.links);
        }
        true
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
/// A family has a light and dark variant. Older sessions only stored `light`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorScheme {
    Darcula,
    VsCode,
    VisualStudio,
    #[default]
    #[serde(other)]
    MindSlate,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub root: PathBuf,
    pub tabs: Vec<(PathBuf, usize)>,
    pub labels: BTreeMap<PathBuf, String>,
    pub active: usize,
    pub light: bool,
    pub scheme: ColorScheme,
    pub manual_completion: bool,
    pub patterns: Vec<String>,
    pub disabled_languages: BTreeSet<String>,
    pub lsp_paused: bool,
    pub font_size: u8,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            root: PathBuf::new(),
            tabs: Vec::new(),
            labels: BTreeMap::new(),
            active: 0,
            light: false,
            scheme: ColorScheme::default(),
            manual_completion: false,
            patterns: Vec::new(),
            disabled_languages: BTreeSet::new(),
            lsp_paused: false,
            font_size: Self::DEFAULT_FONT_SIZE,
        }
    }
}
impl Session {
    pub const DEFAULT_FONT_SIZE: u8 = 15;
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
    /// Keyboard and wheel zoom share the same project setting and bounds.
    pub fn zoom(&mut self, steps: i8) {
        self.font_size = self.font_size.saturating_add_signed(steps).clamp(11, 26);
    }

    pub fn load(root: &Path) -> Self {
        let mut session = Self::file(root)
            .ok()
            .and_then(|p| fs::read(p).ok())
            .and_then(|s| serde_json::from_slice::<Self>(&s).ok())
            .filter(|s| s.root == root)
            .unwrap_or_else(|| Self {
                root: root.to_owned(),
                ..Default::default()
            });
        if session.font_size == 0 {
            session.font_size = Self::DEFAULT_FONT_SIZE;
        }
        session.zoom(0);
        session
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
    fn color_and_completion_settings_preserve_legacy_sessions() {
        let old: Session = serde_json::from_str(r#"{"light":true}"#).unwrap();
        assert!(old.light && !old.manual_completion);
        assert_eq!(old.scheme, ColorScheme::MindSlate);
        assert_eq!(old.font_size, Session::DEFAULT_FONT_SIZE);
        let session = Session {
            scheme: ColorScheme::VsCode,
            manual_completion: true,
            ..old
        };
        let restored: Session =
            serde_json::from_slice(&serde_json::to_vec(&session).unwrap()).unwrap();
        assert!(restored.light && restored.manual_completion);
        assert_eq!(restored.scheme, ColorScheme::VsCode);
    }

    #[test]
    fn zoom_handles_large_steps_and_persists_the_bounded_size() {
        let mut session = Session {
            font_size: 15,
            ..Session::default()
        };
        session.zoom(1);
        assert_eq!(session.font_size, 16);
        session.zoom(-1);
        assert_eq!(session.font_size, 15);
        session.zoom(i8::MIN);
        assert_eq!(session.font_size, 11);
        session.zoom(i8::MAX);
        let restored: Session =
            serde_json::from_slice(&serde_json::to_vec(&session).unwrap()).unwrap();
        assert_eq!(restored.font_size, 26);
    }

    #[test]
    fn ordered_subsequence() {
        assert!(fuzzy("jsn", "Json") < fuzzy("jsn", "logs.json"));
        assert_eq!(fuzzy("snj", "json"), None);
        assert!(fuzzy("日語", "日本語").is_some());
    }
}
