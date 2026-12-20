use slate_editor::{
    Document, Session,
    explorer::{Explorer, Scan},
};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

fn wait_for<T>(mut read: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(value) = read() {
            return value;
        }
        assert!(Instant::now() < deadline, "Worker did not respond");
        thread::sleep(Duration::from_millis(5));
    }
}

fn settle(tree: &mut Explorer) {
    wait_for(|| {
        tree.poll();
        (!tree.loading()).then_some(())
    });
    assert!(tree.error.is_none(), "{:?}", tree.error);
}

#[test]
fn lazy_tree_keeps_nested_expansion_and_respects_parent_ignores() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let group = root.join("services");
    let api = group.join("api");
    fs::create_dir_all(&api)?;
    fs::create_dir(root.join("empty"))?;
    fs::create_dir(root.join(".git"))?;
    fs::write(root.join(".gitignore"), "*.log\n")?;
    fs::write(api.join("routes.json"), "{}")?;
    fs::write(api.join("trace.log"), "ignored")?;
    fs::write(root.join("A.md"), "# Project")?;

    let mut tree = Explorer::new(&root);
    settle(&mut tree);
    assert_eq!(tree.rows[0].entry.path, root.join("empty"));
    assert_eq!(tree.rows[1].entry.path, group);
    assert!(tree.rows.iter().all(|r| r.depth == 0 && !r.expanded));
    assert!(tree.rows.iter().all(|r| r.entry.path != root.join(".git")));
    assert!(
        tree.rows
            .iter()
            .any(|r| r.entry.path == root.join(".gitignore"))
    );
    tree.toggle(&group);
    settle(&mut tree);
    assert_eq!(tree.rows[2].entry.path, api);
    tree.toggle(&api);
    settle(&mut tree);
    assert_eq!(tree.rows[3].depth, 2);
    assert_eq!(tree.rows[3].entry.path, api.join("routes.json"));
    assert_eq!(tree.rows.iter().filter(|r| r.depth == 2).count(), 1);

    tree.toggle(&group);
    assert!(tree.rows.iter().all(|r| r.depth == 0));
    tree.toggle(&group);
    assert!(!tree.loading());
    assert_eq!(tree.rows[3].depth, 2);
    fs::write(api.join("version.txt"), "1")?;
    tree.refresh();
    settle(&mut tree);
    assert_eq!(tree.rows[4].entry.path, api.join("version.txt"));
    tree.toggle(&root);
    assert!(tree.rows.is_empty());
    Ok(())
}

#[test]
fn names_arrive_before_symbols_and_saves_replace_only_the_changed_entries() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let path = root.join("a.rs");
    fs::write(&path, "fn first() {}\n// [[Old]]")?;
    fs::write(root.join("b.rs"), "fn second() {}")?;
    let mut scan = Scan::start(root.clone());
    let (names, complete) = wait_for(|| scan.poll());
    assert!(!complete && scan.names_ready);
    assert_eq!(names.files.len(), 2);
    assert!(names.symbols.is_empty());
    let (mut index, complete) = wait_for(|| scan.poll());
    assert!(complete);
    assert_eq!(index.files, names.files);
    assert_eq!(index.links[0].label, "Old");
    assert!(index.update(&path, "fn changed() {}\n// [[New]]"));
    assert_eq!(index.links.len(), 1);
    assert_eq!(index.links[0].label, "New");
    assert_eq!(index.symbols.len(), 2);
    assert!(index.symbols.iter().any(|s| s.label == "second"));
    assert!(index.symbols.iter().any(|s| s.label == "changed"));
    assert!(!index.update(&root.join("unknown.rs"), ""));
    Ok(())
}

#[test]
fn tab_labels_round_trip_without_moving_files_or_editing_contents() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let path = root.join("data.json");
    fs::write(&path, "{}")?;
    let mut d = Document::open(&path)?;
    d.rename_tab("  Draft.xml  ")?;
    assert_eq!(d.title(), "Draft.xml");
    assert_eq!(d.extension(), "json");
    assert_eq!(d.path.as_ref(), Some(&path));
    assert!(!d.dirty());
    assert!(d.rename_tab("two\nlines").is_err());
    assert!(d.rename_tab(&"a".repeat(151)).is_err());
    let mut session = Session::default();
    session.labels.insert(path.clone(), d.title().to_owned());
    let loaded: Session = serde_json::from_slice(&serde_json::to_vec(&session)?)?;
    assert_eq!(loaded.labels[&path], "Draft.xml");
    assert!(serde_json::from_str::<Session>("{}")?.labels.is_empty());
    d.rename_tab(" ")?;
    assert_eq!(d.title(), "data.json");
    assert_eq!(fs::read_to_string(&path)?, "{}");
    assert!(!root.join("Draft.xml").exists());
    let mut scratch = Document::default();
    scratch.rename_tab("scratch.JSON")?;
    assert_eq!(scratch.extension(), "json");
    Ok(())
}
