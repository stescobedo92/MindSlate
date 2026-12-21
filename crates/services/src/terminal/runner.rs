//! A single dispatch table drives both availability checks and process launch.
use super::Terminal;
use crate::program::installed;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Runner {
    Python,
    Node,
    Go,
    Php,
    PowerShell,
    Bash,
    Cargo,
}

impl Runner {
    fn for_path(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?.to_ascii_lowercase();
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "py" => Some(Self::Python),
            "js" | "mjs" | "cjs" => Some(Self::Node),
            "ts" if !name.ends_with(".d.ts") => Some(Self::Node),
            "go" if !name.ends_with("_test.go") => Some(Self::Go),
            "php" => Some(Self::Php),
            "ps1" => Some(Self::PowerShell),
            "sh" => Some(Self::Bash),
            "rs" => Some(Self::Cargo),
            _ => None,
        }
    }

    fn program(self) -> &'static str {
        match self {
            Self::Python if cfg!(windows) => "python",
            Self::Python => "python3",
            Self::Node => "node",
            Self::Go => "go",
            Self::Php => "php",
            Self::PowerShell => "pwsh",
            Self::Bash => "bash",
            Self::Cargo => "cargo",
        }
    }

    fn resolve(self, path: &Path) -> Result<PathBuf, &'static str> {
        if !path.is_file() {
            return Err("The file is no longer on disk");
        }
        if self == Self::Go && !go_main_package(path) {
            return Err("Go requires an executable main package");
        }
        if self == Self::Cargo
            && !path
                .ancestors()
                .skip(1)
                .any(|p| p.join("Cargo.toml").is_file())
        {
            return Err("Rust requires a Cargo project");
        }
        installed(self.program(), false)
            .or_else(|| {
                if self == Self::PowerShell && cfg!(windows) {
                    installed("powershell", false)
                } else {
                    None
                }
            })
            .ok_or("The required runtime was not found on PATH")
    }

    fn args(self, file: &str) -> Vec<&str> {
        match self {
            Self::Go => vec!["run", file],
            Self::PowerShell => vec!["-NoProfile", "-File", file],
            Self::Cargo => vec!["run"],
            _ => vec![file],
        }
    }
}

/// Go can run a single source file only in package main. Inspect the package
/// declaration without starting a tool or loading an entire generated file.
fn go_main_package(path: &Path) -> bool {
    use std::{io::Read, sync::LazyLock};
    static PACKAGE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?m)^\s*package\s+(\w+)").unwrap());
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut bytes = Vec::new();
    if file.take(64 * 1024).read_to_end(&mut bytes).is_err() {
        return false;
    }
    let head = String::from_utf8_lossy(&bytes);
    PACKAGE
        .captures(head.trim_start_matches('\u{feff}'))
        .is_some_and(|captures| &captures[1] == "main")
}

impl Terminal {
    /// Cheap extension check. A tab's display label is never a launch target.
    pub fn supports(path: &Path) -> bool {
        Runner::for_path(path).is_some()
    }

    /// Resolves tools on PATH without launching any project code.
    pub fn check_runner(path: &Path) -> Result<(), &'static str> {
        Runner::for_path(path)
            .ok_or("This file type cannot be run")?
            .resolve(path)
            .map(|_| ())
    }

    pub fn run(path: &Path) -> Result<Self> {
        let runner = Runner::for_path(path).context("This file type cannot be run")?;
        let program = runner.resolve(path).map_err(anyhow::Error::msg)?;
        let path = path.canonicalize()?;
        let root = path.parent().context("No working directory")?;
        let file = dunce::simplified(&path)
            .to_str()
            .context("Invalid file name")?;
        Self::start(
            root,
            program.to_str().context("Invalid runtime path")?,
            &runner.args(file),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dispatch_matches_the_filename_and_arguments_stay_separate() {
        for (name, runner) in [
            ("demo.PY", Runner::Python),
            ("app.mjs", Runner::Node),
            ("app.cjs", Runner::Node),
            ("app.ts", Runner::Node),
            ("demo.go", Runner::Go),
            ("site.php", Runner::Php),
            ("script.ps1", Runner::PowerShell),
            ("test.sh", Runner::Bash),
            ("main.rs", Runner::Cargo),
        ] {
            assert_eq!(Runner::for_path(Path::new(name)), Some(runner));
        }
        let file = "a & b (1).ps1";
        assert_eq!(Runner::PowerShell.args(file), ["-NoProfile", "-File", file]);
        assert_eq!(Runner::Go.args("file.go"), ["run", "file.go"]);
        assert_eq!(Runner::Cargo.args("lib.rs"), ["run"]);
    }
}
