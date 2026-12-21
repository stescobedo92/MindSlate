use anyhow::{Context, Result, bail};
use std::{path::Path, process::Command};

mod compare;
mod repository;
mod transport;
pub use compare::*;
pub use repository::*;

fn output(path: &Path, args: &[&str]) -> Result<String> {
    run(path.parent().context("Missing parent")?, args)
}
/// Keep argv separate from paths and user text. Native credential helpers can
/// still display their own UI. No operation waits for terminal input.
fn run_bytes(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let mut command =
        Command::new(crate::program::installed("git", false).context("Install Git on PATH")?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let out = command
        .args([
            "--no-pager",
            "--literal-pathspecs",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "color.ui=false",
            "-c",
            "protocol.ext.allow=never",
        ])
        .args(args)
        .current_dir(dunce::simplified(dir))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()?;
    if !out.status.success() {
        // Some operations, notably merge conflicts, report the reason on stdout.
        let errors = String::from_utf8_lossy(&out.stderr);
        let output = String::from_utf8_lossy(&out.stdout);
        let message = [errors.trim(), output.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if message.is_empty() {
            bail!("Git exited with {}", out.status);
        }
        bail!("{message}");
    }
    Ok(out.stdout)
}
fn run(dir: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8(run_bytes(dir, args)?)?)
}
fn name(path: &Path) -> Result<&str> {
    path.file_name()
        .and_then(|s| s.to_str())
        .context("Invalid Git file name")
}
pub fn head(path: &Path) -> Result<String> {
    Ok(output(
        path,
        &["show", "--no-textconv", &format!("HEAD:./{}", name(path)?)],
    )?
    .replace("\r\n", "\n"))
}
pub fn history(path: &Path) -> Result<String> {
    output(
        path,
        &[
            "log",
            "-40",
            "--format=%h  %as  %an  ·  %s",
            "--",
            name(path)?,
        ],
    )
}
pub fn blame(path: &Path, row: usize) -> Result<String> {
    let n = row + 1;
    output(
        path,
        &[
            "blame",
            "--no-textconv",
            "-L",
            &format!("{n},{n}"),
            "--",
            name(path)?,
        ],
    )
}
