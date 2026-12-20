//! Retry only a GitHub SSH authentication rejection. Let Git resolve helpers
//! and credentials, without editing any remote, profile, or Git config file.
use super::run;
use anyhow::{Result, bail};
use std::path::Path;

fn denied(message: &str) -> bool {
    let mut rejected = false;
    for line in message.lines().map(str::trim) {
        if line.contains("Host key verification failed")
            || line.contains("REMOTE HOST IDENTIFICATION HAS CHANGED")
        {
            return false;
        }
        if let Some(methods) = line.strip_prefix("git@github.com: Permission denied (") {
            rejected |= methods
                .trim_end_matches('.')
                .strip_suffix(')')
                .is_some_and(|list| list.split(',').any(|item| item.trim() == "publickey"));
        }
    }
    rejected
}

fn github_https(ssh: &str) -> Option<String> {
    let path = [
        "git@github.com:",
        "ssh://git@github.com/",
        "ssh://git@github.com:22/",
    ]
    .iter()
    .find_map(|prefix| ssh.strip_prefix(prefix))?;
    let (owner, repo) = path.split_once('/')?;
    let valid = |part: &str| {
        !matches!(part, "" | "." | "..")
            && part
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    };
    (valid(owner) && valid(repo)).then(|| format!("https://github.com/{path}"))
}

fn single(output: &str) -> Option<&str> {
    let mut lines = output.lines();
    let first = lines.next()?;
    (!first.is_empty() && lines.next().is_none()).then_some(first)
}

/// Never replay an operation that might have already reached another remote.
/// Ask Git to verify the effective destination, including pushurl and existing
/// URL rewrite rules, before applying the override to the original arguments.
fn retry_config(dir: &Path, args: &[&str]) -> Option<String> {
    let names;
    let lookup = match *args {
        ["clone", "--", source, name] if !dir.join(name).try_exists().ok()? => {
            vec!["ls-remote", "--get-url", "--", source]
        }
        [cmd @ ("push" | "pull" | "fetch"), ..] => {
            names = run(dir, &["remote"]).ok()?;
            let name = single(&names)?;
            let mut lookup = vec!["remote", "get-url", "--all"];
            if cmd == "push" {
                lookup.push("--push");
            }
            lookup.extend(["--", name]);
            lookup
        }
        _ => return None,
    };
    let current = run(dir, &lookup).ok()?;
    let ssh = single(&current)?;
    let https = github_https(ssh)?;
    let config = format!("url.{https}.insteadOf={ssh}");
    let mut probe = vec!["-c", &config];
    probe.extend(lookup);
    let resolved = run(dir, &probe).ok()?;
    (single(&resolved)? == https).then_some(config)
}

pub(super) fn network(dir: &Path, args: &[&str]) -> Result<String> {
    let error = match run(dir, args) {
        Err(e) if denied(&e.to_string()) => e,
        result => return result,
    };
    let Some(config) = retry_config(dir, args) else {
        bail!(
            "GitHub rejected the SSH key. Check SSH access or configure an HTTPS remote.\n{error}"
        );
    };
    let mut retry = vec!["-c", &config];
    retry.extend_from_slice(args);
    match run(dir, &retry) {
        Ok(output) => {
            let action = match args[0] {
                "fetch" => "Fetched",
                "pull" => "Pulled",
                "push" => "Pushed",
                _ => "Cloned",
            };
            Ok(format!(
                "{action} via HTTPS · GitHub rejected SSH\n{output}"
            ))
        }
        Err(e) => bail!("GitHub rejected SSH. HTTPS retry failed.\n{e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires GitHub push access to MindSlate over HTTPS with SSH rejected"]
    fn github_push_dry_run_uses_the_existing_upstream() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let source = "git@github.com:stescobedo92/MindSlate.git";
        let checkout = temp.path().join("checkout");
        run(
            temp.path(),
            &[
                "clone",
                "--",
                "https://github.com/stescobedo92/MindSlate.git",
                "checkout",
            ],
        )?;
        run(&checkout, &["remote", "set-url", "origin", source])?;
        let out = network(&checkout, &["push", "--dry-run", "--no-verify"])?;
        assert!(out.starts_with("Pushed via HTTPS"));
        assert_eq!(
            run(&checkout, &["remote", "get-url", "--push", "origin"])?.trim(),
            source
        );
        Ok(())
    }

    #[test]
    fn only_github_key_rejection_is_retryable() {
        let denied_key = "git@github.com: Permission denied (publickey).";
        assert!(denied(&format!(
            "Fetching origin\n{denied_key}\r\nfatal: Could not read"
        )));
        assert!(denied(
            "git@github.com: Permission denied (publickey,password)."
        ));
        for error in [
            "git@example.org: Permission denied (publickey).",
            "git@github.com: Permission denied (password).",
            "remote: git@github.com: Permission denied (publickey).",
            "fatal: Authentication failed",
            "Permission denied (publickey).",
            "git@github.com: Permission denied (publickey).\nHost key verification failed.",
            "fatal: Not possible to fast-forward, aborting.",
        ] {
            assert!(!denied(error), "{error}");
        }
    }

    #[test]
    fn only_direct_repository_urls_are_rewritten() {
        for prefix in [
            "git@github.com:",
            "ssh://git@github.com/",
            "ssh://git@github.com:22/",
        ] {
            assert_eq!(
                github_https(&format!("{prefix}Org/Project_2.git")).as_deref(),
                Some("https://github.com/Org/Project_2.git")
            );
        }
        for url in [
            "git@github.com.example.org:org/repo",
            "git@github.com:org/../repo",
            "git@github.com:org/repo?token=abc",
            "git@github.com:other@host/path",
            "git@github.com:org/repo\n",
            "ssh://git@github.com:8022/org/repo",
            "https://github.com/example/project.git",
        ] {
            assert!(github_https(url).is_none(), "{url}");
        }
    }

    #[test]
    fn overrides_are_temporary_and_skip_ambiguous_targets() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let ssh = "git@github.com:example/project.git";
        run(root, &["init"])?;
        run(root, &["remote", "add", "origin", ssh])?;
        for op in ["fetch", "pull", "push"] {
            assert!(retry_config(root, &[op]).is_some());
        }
        let clone = ["clone", "--", ssh, "project"];
        assert!(retry_config(root, &clone).is_some());
        std::fs::create_dir(root.join("project"))?;
        assert!(retry_config(root, &clone).is_none());
        assert_eq!(run(root, &["remote", "get-url", "origin"])?.trim(), ssh);
        run(
            root,
            &[
                "remote",
                "set-url",
                "--push",
                "origin",
                "https://example.org/other.git",
            ],
        )?;
        assert!(retry_config(root, &["push"]).is_none());
        run(root, &["remote", "add", "backup", ssh])?;
        assert!(retry_config(root, &["fetch"]).is_none());
        Ok(())
    }
}
