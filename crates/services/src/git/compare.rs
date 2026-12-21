//! Resolve the two sides of a Changes row without modifying the index,
//! applying checkout filters, or invoking any external diff program.
use super::{Change, run_bytes};
use anyhow::{Context, Result, ensure};
use slate_editor::{Document, Encoding};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    Head,
    Index,
    Ours,
    Empty,
    Working,
    Unsaved,
    Deleted,
}

impl Version {
    pub fn label(self) -> &'static str {
        match self {
            Self::Head => "HEAD",
            Self::Index => "Index",
            Self::Ours => "Ours",
            Self::Empty => "New file",
            Self::Working => "Working tree",
            Self::Unsaved => "Unsaved",
            Self::Deleted => "Deleted",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Review {
    pub name: String,
    pub before: Version,
    pub after: Version,
}

impl Review {
    /// Changes shows index vs. working copy. A fully staged row, or the
    /// staged action on a mixed row, shows HEAD vs. index instead.
    pub fn new(name: &str, change: Option<&Change>, dirty: bool, staged: bool) -> Self {
        use Version::*;
        let xy = change.map_or("..", |c| c.xy.as_str());
        let (before, after) = if change.is_some_and(|c| c.conflict) {
            let base = if matches!(xy, "AA" | "AU" | "UD" | "UU") {
                Ours
            } else {
                Empty
            };
            let right = if dirty {
                Unsaved
            } else if xy == "DD" {
                Deleted
            } else {
                Working
            };
            (base, right)
        } else if staged || (!dirty && change.is_some_and(|c| c.staged() && !c.unstaged())) {
            (
                if xy.starts_with('A') { Empty } else { Head },
                if xy.starts_with('D') { Deleted } else { Index },
            )
        } else {
            let base = if matches!(xy, "??" | ".A") || xy.starts_with('D') {
                Empty
            } else {
                Index
            };
            (
                base,
                if dirty {
                    Unsaved
                } else if xy.ends_with('D') {
                    Deleted
                } else {
                    Working
                },
            )
        };
        Self {
            name: name.to_owned(),
            before,
            after,
        }
    }

    /// Use the canonical repository root and Git's forward slash paths.
    pub fn path(&self, root: &Path) -> Result<PathBuf> {
        let name = Path::new(&self.name);
        ensure!(!self.name.is_empty() && name.components().all(|part| {
            matches!(part, Component::Normal(s) if !s.eq_ignore_ascii_case(std::ffi::OsStr::new(".git")))
        }), "Expected a repository file");
        Ok(root.join(self.name.replace('/', std::path::MAIN_SEPARATOR_STR)))
    }

    /// Read both sides and prepare a tab for an existing file. Dirty buffers
    /// have priority over the file on disk, including after an external delete.
    pub fn load(&self, root: &Path, buffer: Option<String>) -> Result<ReviewText> {
        let path = self.path(root)?;
        let document = if buffer.is_some()
            || self.after == Version::Deleted
            || (self.after == Version::Index && !path.try_exists()?)
        {
            None
        } else {
            let canonical = path.canonicalize()?;
            ensure!(
                canonical.starts_with(root) && canonical == path,
                "Cannot compare a linked path"
            );
            Some(Document::open(&canonical)?)
        };

        let mut buffer = buffer;
        let mut read = |version| -> Result<String> {
            let prefix = match version {
                Version::Empty | Version::Deleted => return Ok(String::new()),
                Version::Working => {
                    return Ok(document
                        .as_ref()
                        .context("File no longer available")?
                        .text());
                }
                Version::Unsaved => return buffer.take().context("Reopen the changed file"),
                Version::Head => "HEAD:",
                Version::Index => ":0:",
                Version::Ours => ":2:",
            };
            let blob = run_bytes(
                root,
                &["cat-file", "blob", &format!("{prefix}{}", self.name)],
            )?;
            let (_, text) = Encoding::decode(&blob)?;
            Ok(text.replace("\r\n", "\n"))
        };
        Ok(ReviewText {
            left: read(self.before)?,
            right: read(self.after)?,
            document,
        })
    }
}

pub struct ReviewText {
    pub left: String,
    pub right: String,
    pub document: Option<Document>,
}
