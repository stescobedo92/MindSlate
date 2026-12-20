use slate_services::terminal::Terminal;
use std::{
    thread,
    time::{Duration, Instant},
};

#[test]
fn real_pty_starts_and_exits() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut term = if cfg!(windows) {
        Terminal::start(dir.path(), "cmd.exe", &["/D", "/C", "echo slate-complete"])?
    } else {
        Terminal::start(dir.path(), "/bin/sh", &["-c", "printf slate-complete"])?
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
