use slate_services::terminal::Terminal;

#[cfg(windows)]
#[test]
#[ignore = "requires PowerShell 7 with an Oh My Posh profile"]
fn power_shell_profile_renders_nerd_glyphs_and_ansi_styles() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let shell = Terminal::powershell();
    assert_eq!(shell.file_stem().unwrap(), "pwsh");
    let mut t = Terminal::start(dir.path(), shell.to_str().unwrap(), &["-NoLogo"])?;
    t.resize(20, 150)?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(35) {
        t.poll();
        assert!(
            !t.screen().contains("CONFIG NOT FOUND"),
            "Invalid prompt theme"
        );
        let runs = (0..t.rows())
            .flat_map(|row| t.styled_row(row, 0xaaaaaa, 0x101010))
            .collect::<Vec<_>>();
        if runs.iter().any(|r| r.style.bg != 0x101010)
            && t.screen()
                .chars()
                .any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c))
        {
            return Ok(());
        }
        assert!(!t.ended, "PowerShell exited early");
        thread::sleep(Duration::from_millis(60));
    }
    anyhow::bail!("Expected powerline glyphs and color runs in the configured prompt")
}
use std::{
    thread,
    time::{Duration, Instant},
};

#[test]
fn run_preflight_rejects_non_executable_documents_and_missing_files() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    for file in [
        "Demo.slnx",
        "Demo.csproj",
        "names.json",
        "README.md",
        "test.txt",
        "types.d.ts",
        "main_test.go",
        "archive.py.txt",
    ] {
        let path = dir.path().join(file);
        std::fs::write(&path, "")?;
        assert!(!Terminal::supports(&path));
        assert!(Terminal::check_runner(&path).is_err());
        assert!(Terminal::run(&path).is_err());
    }
    let library = dir.path().join("helpers.go");
    std::fs::write(&library, "package helpers\n")?;
    assert_eq!(
        Terminal::check_runner(&library),
        Err("Go requires an executable main package")
    );
    let missing = dir.path().join("deleted.PY");
    assert!(Terminal::supports(&missing));
    assert!(Terminal::check_runner(&missing).is_err());
    Ok(())
}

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
