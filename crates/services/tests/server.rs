//! Optional smoke tests against real language servers in disposable projects.
use anyhow::{Context, Result, bail};
use slate_services::lsp::{Client, location, rename};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

fn definition(file: &str, text: &str, expected: usize) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let path = root.join(file);
    let ext = path.extension().and_then(|s| s.to_str()).unwrap();
    match ext {
        "cs" => fs::write(
            root.join("Example.csproj"),
            r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>"#,
        )?,
        "go" => fs::write(root.join("go.mod"), "module example.org/test\n\ngo 1.22\n")?,
        "rs" => {
            fs::create_dir(root.join("src"))?;
            // Use the same toolchain override as the editor project. A test
            // outside that override can accidentally exercise only stable.
            fs::write(
                root.join("rust-toolchain.toml"),
                include_str!("../../../rust-toolchain.toml"),
            )?;
            fs::write(
                root.join("Cargo.toml"),
                "[package]\nname = 'demo'\nversion = '0.1.0'\nedition = '2024'\n",
            )?;
        }
        _ => {}
    }
    fs::write(&path, text)?;
    let usage = text.rfind("hello").context("Missing call site")?;
    let row = text[..usage].matches('\n').count();
    let column = text[..usage]
        .rsplit('\n')
        .next()
        .unwrap()
        .encode_utf16()
        .count()
        + 1;
    let mut client = Client::start(&root, &path, ext)?;
    let mut request = None;
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut next = Instant::now();
    let mut last = None;
    while Instant::now() < deadline {
        for v in client.poll()? {
            if request.is_some() && v["id"].as_u64() == request {
                let result = &v["result"];
                let first = result.get(0).unwrap_or(result);
                if let Some(found) = location(first) {
                    assert_eq!(found.path.canonicalize()?, path);
                    assert_eq!(found.row, expected);
                    return Ok(());
                }
                // Some servers finish indexing after their initialization reply.
                last = Some(v);
                request = None;
                next = Instant::now() + Duration::from_millis(500);
            }
        }
        if client.ready && request.is_none() && Instant::now() >= next {
            if client.version == 0 {
                client.sync(text)?;
            }
            request = Some(client.request("definition", row, column, "")?);
        }
        thread::sleep(Duration::from_millis(40));
    }
    bail!("Timed out resolving the call in {file}. Last reply {last:?}")
}

#[test]
fn failed_launcher_reports_the_toolchain_diagnostic_instead_of_only_eof() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?.join("workspace");
    fs::create_dir(&root)?;
    let source = root.join("main.rs");
    fs::write(&source, "fn main() {}\n")?;
    let reason = "Unknown binary 'rust-analyzer' in toolchain 'test-pinned'";
    #[cfg(windows)]
    let launcher = {
        let path = dir.path().join("test-launcher.cmd");
        fs::write(
            &path,
            format!("@echo off\r\necho error: {reason} 1>&2\r\nexit /b 1\r\n"),
        )?;
        path
    };
    #[cfg(unix)]
    let launcher = {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.path().join("test-launcher");
        fs::write(
            &path,
            format!("#!/bin/sh\necho \"error: {reason}\" >&2\nexit 1\n"),
        )?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        path
    };
    let mut client = Client::launch(&root, &source, "rs", &launcher)?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Err(error) = client.poll() {
            assert!(error.to_string().contains(reason), "{error:#}");
            assert!(!client.stable_fallback);
            return Ok(());
        }
        thread::sleep(Duration::from_millis(10));
    }
    bail!("Expected a launch failure")
}

#[test]
#[ignore = "requires csharp-ls and a .NET 10 or later SDK"]
fn csharp_definition() -> Result<()> {
    definition(
        "Demo.cs",
        "class Demo {\n  static int hello() => 1;\n  int Test() => hello();\n}\n",
        1,
    )
}

#[test]
#[ignore = "requires gopls and Go on PATH"]
fn go_definition() -> Result<()> {
    definition(
        "main.go",
        "package main\nfunc hello() {}\nfunc main() { hello() }\n",
        1,
    )
}

#[test]
#[ignore = "requires rust-analyzer on PATH"]
fn rust_definition() -> Result<()> {
    definition("src/main.rs", "fn hello() {}\nfn main() { hello(); }\n", 0)
}

#[test]
#[ignore = "requires Pyright on PATH"]
fn python_definition() -> Result<()> {
    definition("example.py", "def hello():\n    pass\nhello()\n", 0)
}

#[test]
#[ignore = "requires TypeScript and typescript-language-server on PATH"]
fn javascript_definition() -> Result<()> {
    definition("example.js", "function hello() {}\nhello();\n", 0)
}

#[test]
#[ignore = "requires TypeScript and typescript-language-server on PATH"]
fn typescript_definition() -> Result<()> {
    definition("example.ts", "function hello(): void {}\nhello();\n", 0)
}

#[test]
#[ignore = "requires Intelephense on PATH"]
fn php_definition() -> Result<()> {
    definition("example.php", "<?php\nfunction hello() {}\nhello();\n", 1)
}

#[test]
#[ignore = "requires gopls and Go on PATH"]
fn go_rename_review_and_undo() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let caller = root.join("main.go");
    let target = root.join("helper.go");
    let main = "package main\nfunc main() { hello() }\n";
    let helper = "package main\nfunc hello() {}\n";
    fs::write(
        root.join("go.mod"),
        "module example.org/rename\n\ngo 1.22\n",
    )?;
    fs::write(&caller, main)?;
    fs::write(&target, helper)?;
    let mut client = Client::start(&root, &caller, "go")?;
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut request = None;
    while Instant::now() < deadline {
        for event in client.poll()? {
            if request.is_some() && event["id"].as_u64() == request {
                assert!(event["error"].is_null(), "{event}");
                let plan = rename(&root, &event["result"])?;
                assert_eq!(plan.0.len(), 2);
                assert_eq!(fs::read_to_string(&caller)?, main);
                assert_eq!(fs::read_to_string(&target)?, helper);
                let undo = plan.apply(&root, &[])?;
                assert_eq!(fs::read_to_string(&caller)?, main.replace("hello", "greet"));
                assert_eq!(
                    fs::read_to_string(&target)?,
                    helper.replace("hello", "greet")
                );
                undo.apply(&root, &[])?;
                assert_eq!(fs::read_to_string(&caller)?, main);
                assert_eq!(fs::read_to_string(&target)?, helper);
                return Ok(());
            }
        }
        if client.ready && request.is_none() {
            client.sync(main)?;
            request = Some(client.request("rename", 1, 15, "greet")?);
        }
        thread::sleep(Duration::from_millis(40));
    }
    bail!("Timed out waiting for a project rename")
}
