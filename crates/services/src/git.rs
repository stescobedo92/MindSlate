use anyhow::{Context, Result, ensure};
use std::{path::Path, process::Command};

fn output(path: &Path, args: &[&str]) -> Result<String> {
    let mut command = Command::new("git");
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
        ])
        .args(args)
        .current_dir(path.parent().context("Missing parent")?)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(String::from_utf8(out.stdout)?)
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
