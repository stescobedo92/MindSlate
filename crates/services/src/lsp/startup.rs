//! Keep diagnostics out of the JSON-RPC stream. Only a missing rustup
//! component warrants trying an alternative server, never a generic crash.
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver},
    thread,
};

/// Drain stderr even after the first diagnostic so the child cannot block
/// on a full pipe. Never retain a complete server log.
pub(super) fn diagnostics(mut stderr: impl Read + Send + 'static) -> Receiver<String> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.by_ref().take(8192).read_to_end(&mut bytes);
        let text = String::from_utf8_lossy(&bytes);
        let mut lines = text.lines().map(str::trim).filter(|s| !s.is_empty());
        let line = lines
            .clone()
            .find(|s| s.starts_with("error:"))
            .or_else(|| lines.next_back())
            .unwrap_or_default();
        let _ = send.send(
            line.chars()
                .filter(|ch| !ch.is_control())
                .take(320)
                .collect(),
        );
        let _ = io::copy(&mut stderr, &mut io::sink());
    });
    receive
}

fn missing_analyzer(reason: &str) -> bool {
    let reason = reason.to_ascii_lowercase();
    reason.contains("rust-analyzer")
        && ((reason.contains("unknown binary") && reason.contains("toolchain"))
            || reason.contains("is not installed for the toolchain")
            || reason.contains("is not installed for the official toolchain"))
}

/// Ask the proxy's own rustup installation for the real binary. Running
/// that path directly leaves Cargo and rustc on the workspace toolchain.
pub(super) fn stable_analyzer(proxy: &Path, root: &Path, reason: &str) -> Option<PathBuf> {
    if !missing_analyzer(reason) {
        return None;
    }
    let rustup = crate::program::installed("rustup", false)?;
    let dir = rustup.parent()?;
    if Some(dir) != proxy.parent() || rustup.canonicalize().ok()?.starts_with(root) {
        return None;
    }
    let mut cmd = Command::new(rustup.as_path());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let output = cmd
        .current_dir(dir)
        .env("RUSTUP_AUTO_INSTALL", "0")
        .args(["which", "--toolchain", "stable", "rust-analyzer"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = PathBuf::from(std::str::from_utf8(&output.stdout).ok()?.trim());
    (path.is_absolute() && path != proxy && crate::program::executable(&path)).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_only_for_a_missing_rustup_component() {
        assert!(missing_analyzer(
            "error: Unknown binary 'rust-analyzer.exe' in official toolchain '1.100.1-x86_64-pc-windows-msvc'."
        ));
        assert!(missing_analyzer(
            "unknown binary 'rust-analyzer' in toolchain 'nightly'"
        ));
        assert!(!missing_analyzer(
            "rust-analyzer panicked loading Cargo.toml"
        ));
        assert!(!missing_analyzer(
            "Unknown binary 'cargo' in toolchain '1.100.1'"
        ));
        assert!(!missing_analyzer("Language server disconnected"));
    }

    #[test]
    fn startup_diagnostic_is_bounded_and_keeps_the_original_cause() {
        let log = "warning: starting\nerror: missing server\r\nmore output\n";
        assert_eq!(
            diagnostics(log.as_bytes()).recv().unwrap(),
            "error: missing server"
        );
        assert_eq!(
            diagnostics(io::repeat(b'a').take(100_000))
                .recv()
                .unwrap()
                .len(),
            320
        );
    }
}
