//! Resolve installed tools without searching relative PATH entries or using
//! a project-provided working directory as an executable search path.
use std::path::{Path, PathBuf};

pub(crate) fn installed(program: &str, allow_script: bool) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .find_map(|dir| {
            let file = dir.join(program);
            if cfg!(windows) {
                for suffix in if allow_script {
                    &["exe", "cmd"][..]
                } else {
                    &["exe"][..]
                } {
                    let candidate = file.with_extension(suffix);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            } else if executable(&file) {
                return Some(file);
            }
            None
        })
}

pub(crate) fn executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    path.is_file()
}
