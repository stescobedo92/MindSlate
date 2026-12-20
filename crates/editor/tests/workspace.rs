use slate_editor::*;
use std::fs;

#[test]
fn ignored_files_preview_exclusion_conflict_and_undo() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    fs::write(root.join(".gitignore"), "ignored.rs\n")?;
    for name in ["a.rs", "b.rs", "ignored.rs"] {
        fs::write(root.join(name), "pub fn start() {}\n// [[Note]]\n")?;
    }
    let i = Index::scan(&root);
    assert_eq!((i.files.len(), i.symbols.len(), i.links.len()), (2, 2, 2));
    let re = pattern("(sta)rt", true, true)?;
    let mut batch = Batch::preview(&i.files, &re, "$1y", true)?;
    batch.0[1].included = false;
    let undo = batch.apply(&root, &[])?;
    assert_eq!(i.search(&re).len(), 1);
    undo.apply(&root, &[])?;
    assert_eq!(i.search(&re).len(), 2);
    batch.0[1].included = true;
    fs::write(&i.files[1], "someone else's work")?;
    assert!(batch.apply(&root, &[]).is_err());
    assert!(fs::read_to_string(&i.files[0])?.contains("start"));
    Ok(())
}

#[test]
fn save_roundtrip_and_stale_guard() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("hello.txt");
    fs::write(&path, Encoding::Utf16Be.encode("hi\r\n"))?;
    let mut d = Document::open(&path)?;
    let path = d.path.clone().unwrap();
    d.edit("💡");
    d.save(&path)?;
    assert_eq!(fs::read(&path)?, Encoding::Utf16Be.encode("💡hi\r\n"));
    fs::write(&path, "modified")?;
    assert!(d.save(&path).is_err());
    assert_eq!(fs::read_to_string(&path)?, "modified");
    Ok(())
}

#[test]
fn a_dirty_or_external_target_blocks_the_whole_batch() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?.join("project");
    fs::create_dir(&root)?;
    let inside = root.join("a.txt");
    let outside = root.parent().unwrap().join("other.txt");
    for path in [&inside, &outside] {
        fs::write(path, "keep\r\n")?;
    }
    let re = pattern("keep", false, true)?;
    let mut batch = Batch::preview(&[inside.clone(), outside.clone()], &re, "$1", false)?;
    assert!(batch.apply(&root, &[]).is_err());
    batch.0[1].included = false;
    assert!(batch.apply(&root, std::slice::from_ref(&inside)).is_err());
    assert_eq!(fs::read(&inside)?, b"keep\r\n");
    let inverse = batch.apply(&root, &[])?;
    assert_eq!(fs::read(&inside)?, b"$1\r\n");
    assert_eq!(fs::read(&outside)?, b"keep\r\n");
    fs::write(&inside, "new work")?;
    assert!(inverse.apply(&root, &[]).is_err());
    assert_eq!(fs::read(&inside)?, b"new work");
    Ok(())
}
