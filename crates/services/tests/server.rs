use slate_services::lsp::Client;
use std::{
    fs, thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires gopls and Go on PATH"]
fn go_definition() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let path = root.join("main.go");
    let text = "package main\nfunc hello() {}\nfunc main() { hello() }\n";
    fs::write(root.join("go.mod"), "module example.org/test\n\ngo 1.22\n")?;
    fs::write(&path, text)?;
    let mut client = Client::start(&root, &path, "go")?;
    let mut request = None;
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        for v in client.poll()? {
            if request.is_some() && v["id"].as_u64() == request {
                assert_eq!(v["result"][0]["range"]["start"]["line"], 1, "{v}");
                return Ok(());
            }
        }
        if client.ready && request.is_none() {
            client.sync(text)?;
            request = Some(client.request("definition", 2, 15, "")?)
        }
        thread::sleep(Duration::from_millis(40));
    }
    anyhow::bail!("Timed out")
}
