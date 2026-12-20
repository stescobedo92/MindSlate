mod style;
use anyhow::{Context, Result, bail};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use regex::Regex;
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        LazyLock,
        mpsc::{self, Receiver},
    },
    thread,
};
pub use style::{Run, Style};

pub struct Terminal {
    child: Box<dyn Child + Send + Sync>,
    input: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    rx: Receiver<Vec<u8>>,
    parser: vt100::Parser,
    pub root: PathBuf,
    pub ended: bool,
    query_bytes: usize,
}

impl Terminal {
    /// Use the user's modern profile if available. Falling back to the inbox
    /// shell still allows editing on Windows without a PowerShell 7 install.
    pub fn powershell() -> PathBuf {
        crate::program::installed("pwsh", false).unwrap_or_else(|| {
            if cfg!(windows) {
                "powershell.exe".into()
            } else {
                "pwsh".into()
            }
        })
    }
    pub fn styled_row(&self, row: u16, fg: u32, bg: u32) -> Vec<Run> {
        style::runs(self.parser.screen(), row, fg, bg)
    }
    pub fn cursor_visible(&self) -> bool {
        let s = self.parser.screen();
        s.scrollback() == 0 && !s.hide_cursor()
    }
    pub fn rows(&self) -> u16 {
        self.parser.screen().size().0
    }

    /// Spawn the program directly. Filenames are arguments, never shell source.
    pub fn start(root: &Path, program: &str, args: &[&str]) -> Result<Self> {
        let pair = native_pty_system().openpty(PtySize {
            rows: 10,
            cols: 110,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        let mut cmd = CommandBuilder::new(program);
        cmd.args(args);
        // Windows canonical paths carry an extended-length prefix. CMD treats
        // it as a network share and silently starts in the Windows directory.
        cmd.cwd(dunce::simplified(root));
        // A noninteractive launcher may have disabled ANSI for its own output.
        // An interactive PTY has a real color-capable screen.
        if std::env::var_os("TERM").is_some_and(|v| v == "dumb") {
            cmd.env_remove("NO_COLOR");
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "MindSlate");
        let mut reader = pair.master.try_clone_reader()?;
        let input = pair.master.take_writer()?;
        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);
        let (tx, rx) = mpsc::sync_channel(64);
        thread::spawn(move || {
            let mut buf = [0; 8192];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            rx,
            master: pair.master,
            parser: vt100::Parser::new(10, 110, 1500),
            root: root.to_owned(),
            ended: false,
            query_bytes: 0,
        })
    }
    pub fn run(path: &Path) -> Result<Self> {
        let root = path.parent().context("No working directory")?;
        let file = dunce::simplified(path)
            .to_str()
            .context("Invalid file name")?;
        let shell = Self::powershell();
        let (program, args) = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
            "py" => (if cfg!(windows) { "python" } else { "python3" }, vec![file]),
            "js" | "mjs" | "cjs" | "ts" => ("node", vec![file]),
            "go" => ("go", vec!["run", file]),
            "php" => ("php", vec![file]),
            "ps1" => (
                shell.to_str().context("Invalid PowerShell path")?,
                vec!["-NoProfile", "-File", file],
            ),
            "sh" => ("bash", vec![file]),
            "rs" => ("cargo", vec!["run"]),
            _ => bail!("No runner for this extension"),
        };
        Self::start(root, program, &args)
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for chunk in self.rx.try_iter().take(32) {
            // ConPTY requests a cursor report before starting its child. The
            // sequence can straddle reads. Feed the stream through the parser
            // up to each request so the response uses the actual cursor.
            const QUERY: &[u8] = b"\x1b[6n";
            let mut start = 0;
            for (i, &byte) in chunk.iter().enumerate() {
                if byte == QUERY[self.query_bytes] {
                    self.query_bytes += 1;
                } else {
                    self.query_bytes = usize::from(byte == QUERY[0]);
                }
                if self.query_bytes == QUERY.len() {
                    self.query_bytes = 0;
                    self.parser.process(&chunk[start..=i]);
                    start = i + 1;
                    let (row, col) = self.parser.screen().cursor_position();
                    // ConPTY requires the entire report in one write.
                    let reply = format!("\x1b[{};{}R", row + 1, col + 1);
                    let _ = self.input.write_all(reply.as_bytes());
                }
            }
            self.parser.process(&chunk[start..]);
            changed = true;
        }
        if !self.ended && self.child.try_wait().ok().flatten().is_some() {
            self.ended = true;
            changed = true;
        }
        changed
    }
    /// Keep the emulator and host PTY in agreement, including after a drag.
    pub fn resize(&mut self, rows: u16, cols: u16) -> Result<()> {
        let (rows, cols) = (rows.clamp(2, 256), cols.clamp(10, 512));
        if self.ended || self.parser.screen().size() == (rows, cols) {
            return Ok(());
        }
        self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        self.parser.screen_mut().set_size(rows, cols);
        Ok(())
    }
    pub fn cursor(&self) -> (u16, u16) {
        self.parser.screen().cursor_position()
    }
    pub fn write(&mut self, s: &str) -> Result<()> {
        self.input.write_all(s.as_bytes())?;
        self.input.flush()?;
        Ok(())
    }
    pub fn screen(&self) -> String {
        self.parser.screen().contents()
    }
    pub fn scroll(&mut self, steps: isize) {
        let pos = self
            .parser
            .screen()
            .scrollback()
            .saturating_add_signed(steps);
        self.parser.screen_mut().set_scrollback(pos);
    }
}
impl Drop for Terminal {
    fn drop(&mut self) {
        if !self.ended {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

pub fn source_location(line: &str) -> Option<(PathBuf, usize)> {
    static LOCATION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?:(?:File )?"([^"]+)", line |((?:[A-Za-z]:)?[^\s()"]+?):)(\d+)"#).unwrap()
    });
    let c = LOCATION.captures(line)?;
    // A right-aligned prompt often ends with a clock, e.g. 12:27:01.
    if c.get(2)
        .is_some_and(|s| s.as_str().chars().all(|ch| ch.is_ascii_digit()))
    {
        return None;
    }
    Some((
        PathBuf::from(c.get(1).or(c.get(2))?.as_str()),
        c[3].parse::<usize>().ok()?.saturating_sub(1),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_error() {
        assert_eq!(source_location("in pwsh at 12:27:01"), None);
        assert_eq!(
            source_location("  --> src/main.rs:38:3"),
            Some(("src/main.rs".into(), 37))
        );
        assert_eq!(
            source_location("  File \"some dir/script.py\", line 5"),
            Some(("some dir/script.py".into(), 4))
        );
    }
}
