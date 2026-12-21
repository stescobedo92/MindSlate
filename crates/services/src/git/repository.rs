//! Repository-wide status and explicit operations. Call on a worker thread.
//! The status parser uses NUL separators so spaces, tabs and line breaks in
//! file names cannot create an action for another file.
use super::{run, transport::network};
use anyhow::{Context, Result, bail, ensure};
use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Status {
    pub branch: String,
    pub upstream: String,
    pub ahead: usize,
    pub behind: usize,
    pub unborn: bool,
    pub detached: bool,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub xy: String,
    pub conflict: bool,
}
impl Change {
    pub fn staged(&self) -> bool {
        !self.conflict && !self.xy.starts_with(['.', '?'])
    }
    pub fn unstaged(&self) -> bool {
        self.conflict || !self.xy.ends_with('.')
    }
}

pub fn parse_status(input: &str) -> Result<Status> {
    let mut status = Status::default();
    let mut oid = "";
    for row in input.split('\0').filter(|s| !s.is_empty()) {
        if let Some(value) = row.strip_prefix("# branch.head ") {
            status.branch = value.to_owned();
        } else if let Some(value) = row.strip_prefix("# branch.oid ") {
            oid = value;
        } else if let Some(value) = row.strip_prefix("# branch.upstream ") {
            status.upstream = value.to_owned();
        } else if let Some(value) = row.strip_prefix("# branch.ab +") {
            if let Some((a, b)) = value.split_once(" -") {
                status.ahead = a.parse()?;
                status.behind = b.parse()?;
            }
        } else if let Some(path) = row.strip_prefix("? ") {
            status.changes.push(Change {
                path: path.into(),
                xy: "??".into(),
                conflict: false,
            });
        } else if row.starts_with("1 ") || row.starts_with("u ") {
            let conflict = row.starts_with("u ");
            let mut fields = row.splitn(if conflict { 11 } else { 9 }, ' ');
            let xy = fields.nth(1).context("Missing status code")?;
            let path = fields.last().context("Missing status path")?;
            ensure!(xy.len() == 2 && !path.is_empty(), "Malformed Git status");
            status.changes.push(Change {
                path: path.into(),
                xy: xy.into(),
                conflict,
            });
        }
    }
    status.unborn = oid == "(initial)";
    status.detached = status.branch == "(detached)";
    if status.detached {
        status.branch = format!("HEAD {}", oid.get(..7).unwrap_or(oid));
    }
    Ok(status)
}

#[derive(Debug, Default)]
pub struct Repository {
    pub root: PathBuf,
    pub status: Status,
    pub branches: Vec<Branch>,
    pub history: Vec<Revision>,
    pub stashes: Vec<String>,
    pub remotes: Vec<String>,
    pub merging: bool,
}
#[derive(Clone, Debug)]
pub struct Branch {
    pub name: String,
    pub remote: bool,
}
#[derive(Clone, Debug)]
pub struct Revision {
    pub id: String,
    pub detail: String,
    pub subject: String,
}

impl Repository {
    /// Select tracked and non-ignored open files using Git's own ignore rules.
    /// Inputs are canonical document paths. The returned names match porcelain
    /// status, even for a workspace opened below the repository root.
    pub fn editor_files(&self, paths: &[PathBuf]) -> Result<BTreeMap<PathBuf, String>> {
        let mut files = BTreeMap::new();
        for path in paths {
            let Ok(relative) = path.strip_prefix(&self.root) else {
                continue;
            };
            if relative.as_os_str().is_empty() || !relative.components().all(|part| {
                matches!(part, Component::Normal(s) if !s.eq_ignore_ascii_case(std::ffi::OsStr::new(".git")))
            }) {
                continue;
            }
            if let Some(name) = relative.to_str() {
                files.insert(path.clone(), name.replace(std::path::MAIN_SEPARATOR, "/"));
            }
        }
        let mut listed = HashSet::new();
        const ARG_BUDGET: usize = 24_000;
        let mut args = vec![
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
        ];
        let options = args.len();
        let mut bytes = 0;
        let mut collect = |args: &[&str]| -> Result<()> {
            let names = run(&self.root, args)?;
            listed.extend(names.split_terminator('\0').map(str::to_owned));
            Ok(())
        };
        for name in files.values() {
            // Bound the command line on Windows, including quoting overhead.
            let size = name.len() + 3;
            if bytes + size > ARG_BUDGET && args.len() > options {
                collect(&args)?;
                args.truncate(options);
                bytes = 0;
            }
            args.push(name);
            bytes += size;
        }
        if args.len() > options {
            collect(&args)?;
        }
        files.retain(|_, name| listed.contains(name));
        Ok(files)
    }

    /// Lightweight poll for changes made by a separate process.
    pub fn read_status(root: &Path) -> Result<Status> {
        parse_status(&run(
            root,
            &[
                "status",
                "--porcelain=v2",
                "--branch",
                "--no-renames",
                "-z",
                "--untracked-files=all",
            ],
        )?)
    }

    /// Skip expensive details until the user opens Source Control.
    pub fn read(folder: &Path, details: bool) -> Result<Self> {
        let path = run(folder, &["rev-parse", "--show-toplevel"])?;
        let root = Path::new(path.trim_end_matches(['\r', '\n'])).canonicalize()?;
        let status = Self::read_status(&root)?;
        let mut repo = Self {
            status,
            root,
            ..Self::default()
        };
        if !details {
            return Ok(repo);
        }
        let dir = &repo.root;
        repo.merging = run(dir, &["rev-parse", "--verify", "--quiet", "MERGE_HEAD"]).is_ok();
        let refs = run(
            dir,
            &[
                "for-each-ref",
                "--format=%(refname)%09%(symref)",
                "refs/heads",
                "refs/remotes",
            ],
        )?;
        for row in refs.lines() {
            let Some((name, "")) = row.split_once('\t') else {
                continue;
            };
            let remote = name.starts_with("refs/remotes/");
            if let Some(name) = name.strip_prefix(if remote {
                "refs/remotes/"
            } else {
                "refs/heads/"
            }) {
                repo.branches.push(Branch {
                    name: name.to_owned(),
                    remote,
                });
            }
        }
        repo.remotes = run(dir, &["remote"])?.lines().map(str::to_owned).collect();
        repo.stashes = run(dir, &["stash", "list", "-100", "--format=%gs"])?
            .lines()
            .map(str::to_owned)
            .collect();
        if !repo.status.unborn {
            let log = run(
                dir,
                &[
                    "log",
                    "-100",
                    "--date-order",
                    "--format=%H%x00%as  %an%x00%s",
                ],
            )?;
            for line in log.lines() {
                let mut fields = line.splitn(3, '\0');
                if let (Some(id), Some(detail), Some(subject)) =
                    (fields.next(), fields.next(), fields.next())
                    && id.len() >= 7
                    && id.bytes().all(|c| c.is_ascii_hexdigit())
                {
                    repo.history.push(Revision {
                        id: id.into(),
                        detail: detail.into(),
                        subject: subject.into(),
                    });
                }
            }
        }
        Ok(repo)
    }
}

/// Commands have typed operands. There is no free-form command interpreter.
#[derive(Debug, Clone)]
pub enum Operation {
    Init,
    Clone {
        source: String,
        destination: PathBuf,
    },
    Fetch,
    Pull,
    Push,
    AddRemote(String),
    Stage(Option<String>),
    Unstage(Option<String>),
    Commit(String),
    Switch(Branch),
    Create(String),
    Delete(String),
    Rename(String),
    Merge(String),
    AbortMerge,
    Stash,
    ApplyStash(usize),
    DropStash(usize),
    Show(String),
    Patch(String, bool),
    StashPatch(usize),
    CherryPick(String),
    Revert(String),
}
impl Operation {
    pub fn updates_files(&self) -> bool {
        matches!(
            self,
            Self::Switch(_)
                | Self::Create(_)
                | Self::Pull
                | Self::Merge(_)
                | Self::AbortMerge
                | Self::Stash
                | Self::ApplyStash(_)
                | Self::CherryPick(_)
                | Self::Revert(_)
        )
    }
    pub fn preview(&self) -> bool {
        matches!(self, Self::Show(_) | Self::Patch(..) | Self::StashPatch(_))
    }
    pub fn execute(&self, root: &Path) -> Result<String> {
        use Operation::*;
        let git = |args: &[&str]| run(root, args);
        match self {
            Init => git(&["init"]),
            Clone {
                source,
                destination,
            } => {
                validate_remote(source)?;
                ensure!(!destination.try_exists()?, "Choose a new destination");
                let parent = destination.parent().context("Missing clone destination")?;
                let name = destination
                    .file_name()
                    .and_then(|s| s.to_str())
                    .context("Invalid folder name")?;
                network(parent, &["clone", "--", source, name])
            }
            Fetch => network(root, &["fetch", "--all", "--prune"]),
            Pull => network(root, &["pull", "--ff-only"]),
            Push => {
                let status = Repository::read(root, false)?.status;
                ensure!(
                    !status.detached && !status.unborn,
                    "Check out a branch with a commit first"
                );
                if status.upstream.is_empty() {
                    network(root, &["push", "--set-upstream", "origin", "HEAD"])
                } else {
                    network(root, &["push"])
                }
            }
            AddRemote(url) => {
                validate_remote(url)?;
                git(&["remote", "add", "origin", url])
            }
            Stage(path) => git(&["add", "-A", "--", file(path)?]),
            Unstage(path) => {
                let operand = file(path)?;
                if Repository::read(root, false)?.status.unborn {
                    git(&["rm", "-r", "--cached", "--", operand])
                } else {
                    git(&["restore", "--staged", "--", operand])
                }
            }
            Commit(msg) => {
                ensure!(!msg.trim().is_empty(), "A commit message is required");
                git(&["commit", "-m", msg.trim()])
            }
            Switch(b) if b.remote => git(&["switch", "--track", "--", branch(&b.name)?]),
            Switch(b) => git(&["switch", "--no-guess", "--", branch(&b.name)?]),
            Create(name) => git(&["switch", "-c", branch(name)?]),
            Delete(name) => git(&["branch", "-d", "--", branch(name)?]),
            Rename(name) => git(&["branch", "-m", branch(name)?]),
            Merge(name) => git(&["merge", "--no-edit", "--", branch(name)?]),
            AbortMerge => git(&["merge", "--abort"]),
            Stash => git(&["stash", "push", "--include-untracked"]),
            ApplyStash(i) => git(&["stash", "apply", &format!("stash@{{{i}}}")]),
            DropStash(i) => git(&["stash", "drop", &format!("stash@{{{i}}}")]),
            StashPatch(i) => git(&[
                "stash",
                "show",
                "--no-ext-diff",
                "--no-textconv",
                "--patch",
                "--include-untracked",
                &format!("stash@{{{i}}}"),
            ]),
            Show(id) => git(&[
                "show",
                "--no-ext-diff",
                "--no-textconv",
                "--stat",
                "--patch",
                revision(id)?,
                "--",
            ]),
            Patch(name, staged) => {
                let mut args = vec!["diff", "--no-ext-diff", "--no-textconv"];
                if *staged {
                    args.push("--cached")
                }
                args.extend(["--", name]);
                git(&args)
            }
            CherryPick(id) => git(&["cherry-pick", revision(id)?]),
            Revert(id) => git(&["revert", "--no-edit", revision(id)?]),
        }
    }
}
fn file(path: &Option<String>) -> Result<&str> {
    let Some(p) = path else { return Ok(".") };
    ensure!(
        !p.is_empty()
            && Path::new(p)
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
        "Expected a repository path"
    );
    Ok(p)
}
fn branch(name: &str) -> Result<&str> {
    ensure!(
        !name.is_empty()
            && !name.starts_with('-')
            && !name.contains("@{")
            && !name.chars().any(char::is_control),
        "Invalid branch"
    );
    Ok(name)
}
fn revision(id: &str) -> Result<&str> {
    ensure!(
        (7..=64).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid commit ID"
    );
    Ok(id)
}
fn validate_remote(source: &str) -> Result<()> {
    ensure!(
        !source.is_empty() && !source.starts_with('-') && !source.chars().any(char::is_control),
        "Enter a repository URL or absolute path"
    );
    if Path::new(source).is_absolute() && Path::new(source).is_dir() {
        return Ok(());
    }
    if source.starts_with("git@") && source.contains(':') && !source.contains("::") {
        return Ok(());
    }
    if let Ok(url) = url::Url::parse(source)
        && matches!(url.scheme(), "https" | "ssh" | "git")
        && url.host_str().is_some()
        && url.password().is_none()
        && (url.scheme() == "ssh" || url.username().is_empty())
    {
        return Ok(());
    }
    bail!("Use HTTPS without credentials, SSH or an absolute local repository path")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_paths_and_reject_unsafe_operands() {
        let s=parse_status("# branch.head dev\0# branch.ab +12 -3\x001 M. N... 100644 100644 100644 abc def two words\nok.rs\0? other file\0").unwrap();
        assert_eq!((s.ahead, s.behind), (12, 3));
        assert!(s.changes[0].staged());
        assert_eq!(s.changes[0].path, "two words\nok.rs");
        assert!(s.changes[1].unstaged());
        assert!(branch("-f").is_err());
        assert!(file(&Some("../outside".into())).is_err());
        assert!(validate_remote("invalid::helper").is_err());
        assert!(validate_remote("https://user:password@example.org/project.git").is_err());
    }
}
