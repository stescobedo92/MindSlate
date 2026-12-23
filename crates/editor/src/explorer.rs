//! The explorer loads only requested directories. It never reads file contents
//! or waits for the recursive file and symbol index.
use crate::Index;
use ignore::WalkBuilder;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
}

/// Read one level with parent ignore rules and keep empty folders visible.
pub fn children(path: &Path) -> Result<Vec<Entry>, ignore::Error> {
    let mut entries = vec![];
    for item in WalkBuilder::new(path)
        .max_depth(Some(1))
        .require_git(false)
        .follow_links(false)
        // Dotfiles are useful in a folder browser. Keep repository metadata
        // out of the tree and retain the index's stricter bulk search scope.
        .hidden(false)
        .filter_entry(|entry| entry.depth() == 0 || entry.file_name() != ".git")
        .build()
    {
        let item = item?;
        if item.depth() == 0 {
            continue;
        }
        if let Some(kind) = item.file_type()
            && (kind.is_file() || kind.is_dir())
        {
            entries.push(Entry {
                path: item.into_path(),
                directory: kind.is_dir(),
            });
        }
    }
    entries.sort_by_cached_key(|e| {
        (
            !e.directory,
            e.path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase(),
        )
    });
    Ok(entries)
}

pub struct Row {
    pub entry: Entry,
    pub depth: usize,
    pub expanded: bool,
}

type Request = (u64, PathBuf);
type Listing = (Request, Result<Vec<Entry>, ignore::Error>);
pub struct Explorer {
    root: PathBuf,
    expanded: BTreeSet<PathBuf>,
    pending: BTreeSet<PathBuf>,
    cache: BTreeMap<PathBuf, Vec<Entry>>,
    generation: u64,
    send: Sender<Request>,
    receive: Receiver<Listing>,
    pub rows: Vec<Row>,
    pub error: Option<String>,
}

impl Explorer {
    pub fn new(root: &Path) -> Self {
        let (send, requests) = mpsc::channel::<Request>();
        let (responses, receive) = mpsc::sync_channel(8);
        thread::spawn(move || {
            for request in requests {
                let result = children(&request.1);
                if responses.send((request, result)).is_err() {
                    break;
                }
            }
        });
        let mut explorer = Self {
            root: root.into(),
            expanded: BTreeSet::new(),
            pending: BTreeSet::new(),
            cache: BTreeMap::new(),
            generation: 0,
            send,
            receive,
            rows: vec![],
            error: None,
        };
        explorer.toggle(root);
        explorer
    }
    pub fn root_open(&self) -> bool {
        self.expanded.contains(&self.root)
    }
    pub fn loading(&self) -> bool {
        !self.pending.is_empty()
    }
    pub fn toggle(&mut self, path: &Path) {
        if !path.starts_with(&self.root) {
            return;
        }
        if !self.expanded.remove(path) {
            self.expanded.insert(path.into());
            self.load(path);
        }
        self.rebuild();
    }
    fn load(&mut self, path: &Path) {
        if !self.cache.contains_key(path) && self.pending.insert(path.into()) {
            let _ = self.send.send((self.generation, path.into()));
        }
    }
    pub fn refresh(&mut self) {
        // A Save As can arrive while an older listing is still in flight.
        // Always request a fresh listing, even for previously pending paths.
        self.generation = self.generation.wrapping_add(1);
        self.pending.clear();
        self.error = None;
        self.cache.clear();
        for path in self.expanded.clone() {
            self.load(&path);
        }
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for ((generation, path), result) in self.receive.try_iter().take(24) {
            if generation != self.generation {
                continue;
            }
            self.pending.remove(&path);
            match result {
                Ok(entries) => {
                    self.cache.insert(path, entries);
                }
                Err(e) => {
                    self.error = Some(e.to_string());
                }
            }
            changed = true;
        }
        if changed {
            self.rebuild();
        }
        changed
    }
    fn rebuild(&mut self) {
        self.rows.clear();
        if !self.root_open() {
            return;
        }
        let Some(entries) = self.cache.get(&self.root) else {
            return;
        };
        // Insert subtrees in display order using an explicit stack of rows.
        let mut work: Vec<_> = entries.iter().rev().map(|item| (item, 0)).collect();
        while let Some((entry, level)) = work.pop() {
            let expanded = entry.directory && self.expanded.contains(&entry.path);
            self.rows.push(Row {
                entry: entry.clone(),
                depth: level,
                expanded,
            });
            if expanded && let Some(children) = self.cache.get(&entry.path) {
                work.extend(children.iter().rev().map(|c| (c, level + 1)));
            }
        }
    }
}

/// Publish names before reading file contents. Dropping a scan cancels both passes.
pub struct Scan {
    receive: Receiver<(Index, bool)>,
    cancelled: Arc<AtomicBool>,
    pub names_ready: bool,
}
impl Scan {
    pub fn start(root: PathBuf) -> Self {
        let (send, receive) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = cancelled.clone();
        thread::spawn(move || {
            let stopped = || flag.load(Ordering::Relaxed);
            let mut index = Index::paths(&root, stopped);
            if stopped() || send.send((index.clone(), false)).is_err() {
                return;
            }
            index.collect_symbols(stopped);
            if !stopped() {
                let _ = send.send((index, true));
            }
        });
        Self {
            receive,
            cancelled,
            names_ready: false,
        }
    }
    pub fn poll(&mut self) -> Option<(Index, bool)> {
        let result = self.receive.try_recv().ok()?;
        self.names_ready = true;
        Some(result)
    }
}
impl Drop for Scan {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed)
    }
}
