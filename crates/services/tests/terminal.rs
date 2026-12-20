use slate_services::terminal::Terminal;
use std::{
    thread,
    time::{Duration, Instant},
};

#[test]
fn real_pty_starts_and_exits() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("demo workspace");
    std::fs::create_dir(&root)?;
    let root = root.canonicalize()?;
    std::fs::write(root.join("marker.txt"), "slate-complete\n")?;
    let mut term = if cfg!(windows) {
        Terminal::start(&root, "cmd.exe", &["/D", "/C", "type marker.txt"])?
    } else {
        Terminal::start(&root, "/bin/sh", &["-c", "cat marker.txt"])?
    };
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        term.poll();
        if term.ended && term.screen().contains("slate-complete") {
            return Ok(());
        }
        assert!(
            Instant::now() < deadline,
            "Terminal failed to return output: {:?}",
            term.screen()
        );
        thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn simultaneous_shells_keep_separate_screens_after_resize_and_exit() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let shell = || {
        if cfg!(windows) {
            Terminal::start(dir.path(), "cmd.exe", &["/D", "/Q"])
        } else {
            Terminal::start(dir.path(), "/bin/sh", &["-s"])
        }
    };
    let mut first = shell()?;
    let mut second = shell()?;
    first.resize(14, 98)?;
    second.resize(12, 88)?;
    first.write("echo slate-first\rexit\r")?;
    second.write("echo slate-second\rexit\r")?;
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        first.poll();
        second.poll();
        if first.ended
            && second.ended
            && first.screen().contains("slate-first")
            && second.screen().contains("slate-second")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Missing shell output: {:?}, {:?}",
            first.screen(),
            second.screen()
        );
        thread::sleep(Duration::from_millis(25));
    }
    assert!(!first.screen().contains("slate-second"));
    drop(first);
    assert!(!second.screen().contains("slate-first"));
    assert!(second.screen().contains("slate-second"));
    Ok(())
}
