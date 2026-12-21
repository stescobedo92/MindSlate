//! Real Git repositories and a local bare remote. No network or user repo.
use anyhow::Result;
use slate_services::git::{Branch, Operation::*, Repository, Review, Version};
use std::{fs, path::Path, process::Command};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dunce::simplified(dir))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
fn identity(root: &Path) {
    git(root, &["config", "user.name", "MindSlate Test"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    git(root, &["config", "commit.gpgsign", "false"]);
}

/// Uses a temporary checkout only. This never publishes a branch or commit.
#[test]
#[ignore = "requires GitHub read access to MindSlate over HTTPS with SSH rejected"]
fn github_https_recovery_keeps_the_ssh_remote() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let checkout = temp.path().join("read only probe");
    let source = "git@github.com:stescobedo92/MindSlate.git";
    let clone = Clone {
        source: source.to_owned(),
        destination: checkout.clone(),
    };
    assert!(clone.execute(temp.path())?.starts_with("Cloned via HTTPS"));
    for action in [Fetch, Pull] {
        let result = action.execute(&checkout)?;
        assert!(result.contains("via HTTPS"), "{result}");
    }
    let url = Command::new("git")
        .current_dir(dunce::simplified(&checkout))
        .args(["remote", "get-url", "origin"])
        .output()?;
    assert!(url.status.success());
    assert_eq!(String::from_utf8(url.stdout)?.trim(), source);
    Ok(())
}

#[test]
fn open_files_follow_git_scope_and_external_edits_are_visible() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().canonicalize()?.join("project");
    let nested = root.join("src");
    fs::create_dir_all(&nested)?;
    Init.execute(&root)?;
    identity(&root);
    let tracked = nested.join("a [test].log");
    let ignored = nested.join("ignore.log");
    let untracked = nested.join("new file.cs");
    let outside = temp.path().join("outside.cs");
    fs::write(&tracked, "base\n")?;
    Stage(None).execute(&root)?;
    Commit("Track a file before adding an ignore rule".into()).execute(&root)?;
    fs::write(root.join(".gitignore"), "*.log\n")?;
    for file in [&ignored, &untracked, &outside] {
        fs::write(file, "new\n")?;
    }

    let repo = Repository::read(&nested, false)?;
    let visible = repo.editor_files(&[
        tracked.clone(),
        ignored,
        untracked.clone(),
        outside,
        root.join(".git/HEAD"),
        root.join("../outside.cs"),
    ])?;
    assert_eq!(visible.len(), 2);
    assert_eq!(visible[&tracked], "src/a [test].log");
    assert_eq!(visible[&untracked], "src/new file.cs");
    assert!(repo.editor_files(&[])?.is_empty());
    assert!(
        !repo
            .status
            .changes
            .iter()
            .any(|c| c.path == visible[&tracked])
    );
    fs::write(&tracked, "external\n")?;
    let status = Repository::read_status(&repo.root)?;
    let modified = status
        .changes
        .iter()
        .find(|c| c.path == visible[&tracked])
        .unwrap();
    assert!(modified.unstaged() && !modified.staged());
    fs::write(&tracked, "base\n")?;
    assert!(
        !Repository::read_status(&repo.root)?
            .changes
            .iter()
            .any(|c| c.path == visible[&tracked])
    );
    Ok(())
}

#[test]
fn review_separates_head_index_disk_and_buffer_without_writes() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().canonicalize()?;
    Init.execute(&root)?;
    identity(&root);
    let name = "src/test [v2].cpp";
    fs::create_dir(root.join("src"))?;
    let path = root.join("src").join("test [v2].cpp");
    let write = |text: &str| fs::write(&path, slate_editor::Encoding::Utf16Le.encode(text));
    write("head\r\n")?;
    Stage(None).execute(&root)?;
    Commit("Set initial value".into()).execute(&root)?;
    write("index\r\n")?;
    Stage(None).execute(&root)?;
    write("working\r\n")?;
    let status = Repository::read_status(&root)?;
    let change = &status.changes[0];
    assert_eq!(change.xy, "MM");
    for (dirty, staged, expected_left, expected_right) in [
        (false, false, "index\n", "working\n"),
        (true, false, "index\n", "buffer\n"),
        (true, true, "head\n", "index\n"),
        (false, true, "head\n", "index\n"),
    ] {
        let plan = Review::new(name, Some(change), dirty, staged);
        let view = plan.load(&root, dirty.then(|| "buffer\n".to_owned()))?;
        assert_eq!(view.left, expected_left);
        assert_eq!(view.right, expected_right);
        assert_eq!(view.document.is_some(), !dirty);
    }
    assert_eq!(Repository::read_status(&root)?, status);
    assert_eq!(slate_editor::Document::open(&path)?.text(), "working\n");
    Ok(())
}

#[test]
fn new_deleted_and_unsaved_reviews_use_the_correct_empty_side() -> Result<()> {
    use Version::*;
    let temp = tempfile::tempdir()?;
    let root = temp.path().canonicalize()?;
    Init.execute(&root)?;
    identity(&root);
    let file = "new.cc";
    let path = root.join(file);
    let plan = || -> Result<Review> {
        let status = Repository::read_status(&root)?;
        Ok(Review::new(file, status.changes.first(), false, false))
    };
    fs::write(&path, "text\n")?;
    let new = plan()?;
    assert_eq!((new.before, new.after), (Empty, Working));
    assert_eq!(new.load(&root, None)?.right, "text\n");
    Stage(None).execute(&root)?;
    let add = plan()?;
    assert_eq!((add.before, add.after), (Empty, Index));
    assert_eq!(add.load(&root, None)?.right, "text\n");
    Commit("Add file".into()).execute(&root)?;
    let dirty = Review::new(file, None, true, false).load(&root, Some("edited".into()))?;
    assert_eq!(
        (dirty.left.as_str(), dirty.right.as_str()),
        ("text\n", "edited")
    );
    fs::remove_file(&path)?;
    for base in [Index, Head] {
        let deleted = plan()?;
        assert_eq!((deleted.before, deleted.after), (base, Deleted));
        let view = deleted.load(&root, None)?;
        assert_eq!(view.left, "text\n");
        assert!(view.right.is_empty() && view.document.is_none() && !path.exists());
        if base == Index {
            Stage(None).execute(&root)?;
        }
    }
    Ok(())
}

#[test]
fn review_rejects_metadata_traversal_and_binary_files() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().canonicalize()?;
    for path in ["../outside", ".git/config", "src/../file", "/absolute", ""] {
        assert!(Review::new(path, None, true, false).path(&root).is_err());
    }
    let file = "binary";
    fs::write(root.join(file), b"data\0data")?;
    assert!(
        Review::new(file, None, false, false)
            .load(&root, None)
            .is_err()
    );
    Ok(())
}

#[test]
fn repository_workflow_and_conflict_recovery() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let first = dir.path().join("first");
    let remote = dir.path().join("remote.git");
    let second = dir.path().join("second copy");
    fs::create_dir(&first)?;
    fs::create_dir(&remote)?;
    git(&remote, &["init", "--bare", "--initial-branch=main"]);
    Init.execute(&first)?;
    identity(&first);
    git(&first, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    let file = "test case.txt";
    fs::write(first.join(file), "line 1\n")?;
    assert!(Repository::read(&first, true)?.status.unborn);
    Stage(Some(file.into())).execute(&first)?;
    Unstage(None).execute(&first)?;
    assert!(!Repository::read(&first, false)?.status.changes[0].staged());
    Stage(None).execute(&first)?;
    assert!(
        Patch(file.into(), true)
            .execute(&first)?
            .contains("+line 1")
    );
    Commit("First change".into()).execute(&first)?;
    let source = remote.to_str().unwrap().to_owned();
    AddRemote(source.clone()).execute(&first)?;
    Push.execute(&first)?;
    Clone {
        source,
        destination: second.clone(),
    }
    .execute(dir.path())?;
    identity(&second);
    let r = Repository::read(&second, true)?;
    assert_eq!(r.status.upstream, "origin/main");
    assert_eq!(r.history[0].subject, "First change");
    assert!(
        Show(r.history[0].id.clone())
            .execute(&second)?
            .contains("line 1")
    );
    Create("trial".into()).execute(&first)?;
    Rename("feature".into()).execute(&first)?;
    fs::write(first.join(file), "feature\n")?;
    Stage(None).execute(&first)?;
    Commit("Feature".into()).execute(&first)?;
    Push.execute(&first)?;
    Switch(Branch {
        name: "main".into(),
        remote: false,
    })
    .execute(&first)?;
    Merge("feature".into()).execute(&first)?;
    Push.execute(&first)?;
    Fetch.execute(&second)?;
    assert_eq!(Repository::read(&second, true)?.status.behind, 1);
    Pull.execute(&second)?;
    assert_eq!(fs::read_to_string(second.join(file))?.trim(), "feature");
    Switch(Branch {
        name: "origin/feature".into(),
        remote: true,
    })
    .execute(&second)?;
    assert_eq!(Repository::read(&second, false)?.status.branch, "feature");
    fs::write(second.join(file), "local\n")?;
    Stash.execute(&second)?;
    assert_eq!(Repository::read(&second, true)?.stashes.len(), 1);
    assert!(StashPatch(0).execute(&second)?.contains("+local"));
    ApplyStash(0).execute(&second)?;
    DropStash(0).execute(&second)?;
    Stage(None).execute(&second)?;
    Commit("Local change".into()).execute(&second)?;
    Switch(Branch {
        name: "main".into(),
        remote: false,
    })
    .execute(&second)?;
    fs::write(second.join(file), "different\n")?;
    Stage(None).execute(&second)?;
    Commit("Independent change".into()).execute(&second)?;
    let conflict = Merge("feature".into()).execute(&second).unwrap_err();
    assert!(!conflict.to_string().trim().is_empty());
    let r = Repository::read(&second, true)?;
    assert!(r.merging && r.status.changes[0].conflict);
    let review = Review::new(file, Some(&r.status.changes[0]), false, false);
    let sides = review.load(&r.root, None)?;
    assert_eq!(sides.left.trim(), "different");
    assert!(sides.right.contains("<<<<<<<"));
    AbortMerge.execute(&second)?;
    assert_eq!(fs::read_to_string(second.join(file))?.trim(), "different");
    assert!(Repository::read(&second, true)?.status.changes.is_empty());

    // A revert creates an inverse commit, leaving the old commit available
    // to cherry-pick without resetting either checkout.
    let commit = Repository::read(&second, true)?.history[0].id.clone();
    Revert(commit.clone()).execute(&second)?;
    assert_eq!(fs::read_to_string(second.join(file))?.trim(), "feature");
    CherryPick(commit).execute(&second)?;
    assert_eq!(fs::read_to_string(second.join(file))?.trim(), "different");
    Create("temporary".into()).execute(&second)?;
    Switch(Branch {
        name: "main".into(),
        remote: false,
    })
    .execute(&second)?;
    Delete("temporary".into()).execute(&second)?;
    assert!(
        Repository::read(&second, true)?
            .branches
            .iter()
            .all(|b| b.name != "temporary")
    );
    Ok(())
}
