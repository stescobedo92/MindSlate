//! A single active document per server. Navigation and edits use negotiated
//! UTF-16 coordinates. The reader thread cannot mutate the workspace.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use slate_editor::{Batch, Change, Location, read_indexable};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};
use url::Url;

mod registry;
mod startup;
pub use registry::{SERVERS, Server, for_extension, language, marker, project};

fn uri(path: &Path) -> Result<String> {
    Ok(Url::from_file_path(path)
        .map_err(|_| anyhow::anyhow!("Expected an absolute path"))?
        .into())
}
pub fn from_uri(s: &str) -> Result<PathBuf> {
    let u = Url::parse(s)?;
    ensure!(
        u.scheme() == "file" && u.host_str().is_none(),
        "Only local files are supported"
    );
    u.to_file_path()
        .map_err(|_| anyhow::anyhow!("Bad file URI"))
}
fn packet(reader: &mut impl BufRead) -> Result<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        ensure!(
            reader.read_line(&mut line)? > 0,
            "Language server disconnected"
        );
        if line.trim().is_empty() {
            break;
        }
        if let Some((header, v)) = line.split_once(':')
            && header.eq_ignore_ascii_case("Content-Length")
        {
            length = Some(v.trim().parse::<usize>()?);
        }
    }
    let len = length.context("Missing message length")?;
    ensure!(len <= 32 * 1024 * 1024, "Server response exceeds limit");
    let mut buf = vec![0; len];
    reader.read_exact(&mut buf)?;
    Ok(serde_json::from_slice(&buf)?)
}
enum Event {
    Message(Value),
    Failed(anyhow::Error),
    RetryRust(PathBuf),
}

pub struct Client {
    process: Child,
    send: Sender<Value>,
    events: Receiver<Event>,
    pub stable_fallback: bool,
    pub path: PathBuf,
    pub root: PathBuf,
    pub server: &'static Server,
    pub uri: String,
    pub ready: bool,
    pub version: i64,
    id: u64,
    language: &'static str,
}
impl Client {
    pub fn start(root: &Path, path: &Path, ext: &str) -> Result<Self> {
        let server = for_extension(ext).context("Unsupported language")?;
        let executable = server
            .executable()
            .with_context(|| format!("Install {} on PATH", server.program))?;
        Self::launch(root, path, ext, &executable)
    }
    pub fn launch(root: &Path, path: &Path, ext: &str, executable: &Path) -> Result<Self> {
        Self::spawn(root, path, ext, executable, false)
    }

    fn spawn(
        root: &Path,
        path: &Path,
        ext: &str,
        executable: &Path,
        stable_fallback: bool,
    ) -> Result<Self> {
        let server = for_extension(ext).context("Unsupported language")?;
        let (language, program, args) = language(ext).context("Unsupported language")?;
        let workspace = root.canonicalize()?;
        ensure!(
            executable.is_absolute() && !executable.canonicalize()?.starts_with(&workspace),
            "Choose an installed server outside the project"
        );
        let uri = uri(path)?;
        let base = self::uri(root)?;
        let mut cmd = Command::new(executable);
        if server.id == "rust" {
            cmd.env("RUSTUP_AUTO_INSTALL", "0");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut process = cmd
            .args(args)
            .current_dir(dunce::simplified(root))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Cannot start {program}. Install it on PATH"))?;
        let mut stdout = BufReader::new(process.stdout.take().unwrap());
        let mut stdin = process.stdin.take().unwrap();
        let diagnostics = startup::diagnostics(process.stderr.take().unwrap());
        let (send, rx) = mpsc::channel::<Value>();
        let (tx, events) = mpsc::sync_channel(128);
        thread::spawn(move || {
            while let Ok(v) = rx.recv() {
                let text = v.to_string();
                if write!(stdin, "Content-Length: {}\r\n\r\n{text}", text.len())
                    .and_then(|_| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let proxy = (server.id == "rust" && !stable_fallback).then(|| executable.to_owned());
        thread::spawn(move || {
            let mut starting = true;
            loop {
                match packet(&mut stdout) {
                    Ok(value) => {
                        starting = false;
                        if tx.send(Event::Message(value)).is_err() {
                            break;
                        }
                    }
                    Err(error) => {
                        // A short wait on the reader thread handles EOF races
                        // between stdout and stderr without blocking the UI.
                        let reason = diagnostics
                            .recv_timeout(Duration::from_millis(250))
                            .unwrap_or_default();
                        let event = if starting
                            && let Some(proxy) = &proxy
                            && let Some(bin) = startup::stable_analyzer(proxy, &workspace, &reason)
                        {
                            Event::RetryRust(bin)
                        } else if starting && !reason.is_empty() {
                            Event::Failed(error.context(format!("{program} · {reason}")))
                        } else {
                            Event::Failed(error.context(program))
                        };
                        let _ = tx.send(event);
                        break;
                    }
                }
            }
        });
        let client = Self {
            process,
            send,
            events,
            stable_fallback,
            path: path.to_owned(),
            root: root.to_owned(),
            server,
            uri,
            ready: false,
            version: 0,
            id: 1,
            language,
        };
        client.send.send(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "processId":std::process::id(),"rootUri":base,"workspaceFolders":[{"uri":base,"name":"workspace"}],
            "capabilities":{"general":{"positionEncodings":["utf-16"]},"textDocument":{"completion":{"completionItem":{"snippetSupport":false}}}}
        }}))?;
        Ok(client)
    }
    pub fn poll(&mut self) -> Result<Vec<Value>> {
        let mut messages = vec![];
        for _ in 0..48 {
            let v = match self.events.try_recv() {
                Ok(Event::Message(v)) => v,
                Ok(Event::Failed(error)) => return Err(error),
                Ok(Event::RetryRust(bin)) => {
                    *self = Self::spawn(&self.root, &self.path, "rs", &bin, true)?;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    bail!("{} reader stopped", self.server.program)
                }
            };
            if v.get("method").is_some() && v.get("id").is_some() {
                let result = match v["method"].as_str() {
                    Some("workspace/configuration") => {
                        json!(vec![
                            Value::Null;
                            v["params"]["items"].as_array().map_or(0, Vec::len)
                        ])
                    }
                    Some("workspace/applyEdit") => json!({"applied":false}),
                    _ => Value::Null,
                };
                self.send
                    .send(json!({"jsonrpc":"2.0","id":v["id"],"result":result}))?;
            } else if v["id"] == 1 {
                ensure!(
                    v["error"].is_null(),
                    "Initialization failed: {}",
                    v["error"]
                );
                self.send
                    .send(json!({"jsonrpc":"2.0","method":"initialized","params":{}}))?;
                self.ready = true;
            } else {
                messages.push(v)
            }
        }
        Ok(messages)
    }
    /// Keep the initialized workspace while switching between source tabs.
    pub fn attach(&mut self, path: &Path, ext: &str) -> Result<()> {
        let (language, _, _) = language(ext).context("Unsupported language")?;
        ensure!(
            for_extension(ext) == Some(self.server),
            "Incompatible language server"
        );
        if self.path == path && self.language == language {
            return Ok(());
        }
        let next = uri(path)?;
        if self.version > 0 {
            self.send.send(json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":self.uri}}}))?;
        }
        self.path = path.to_owned();
        self.uri = next;
        self.version = 0;
        self.language = language;
        Ok(())
    }
    pub fn sync(&mut self, text: &str) -> Result<()> {
        ensure!(self.ready, "Waiting for the language server");
        self.version += 1;
        let doc = json!({"uri":self.uri,"version":self.version});
        let message = if self.version == 1 {
            json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":self.uri,"version":1,"languageId":self.language,"text":text}}})
        } else {
            json!({"method":"textDocument/didChange","params":{"textDocument":doc,"contentChanges":[{"text":text}]}})
        };
        let mut message = message;
        message["jsonrpc"] = json!("2.0");
        self.send.send(message)?;
        Ok(())
    }
    pub fn request(
        &mut self,
        method: &str,
        line: usize,
        utf16_col: usize,
        name: &str,
    ) -> Result<u64> {
        ensure!(self.ready && self.version > 0, "Server is starting");
        self.id += 1;
        let mut params =
            json!({"textDocument":{"uri":self.uri},"position":{"line":line,"character":utf16_col}});
        if method == "rename" {
            params["newName"] = json!(name)
        }
        if method == "references" {
            params["context"] = json!({"includeDeclaration":true})
        }
        self.send.send(json!({"jsonrpc":"2.0","id":self.id,"method":format!("textDocument/{method}"),"params":params}))?;
        Ok(self.id)
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Translate a UTF-16 position, rejecting surrogate splits and invalid ranges.
fn offset(text: &str, position: &Value) -> Result<usize> {
    let row = position["line"].as_u64().context("No line")? as usize;
    let col = position["character"].as_u64().context("No column")? as usize;
    let start = if row == 0 {
        0
    } else {
        text.match_indices('\n')
            .nth(row - 1)
            .context("Invalid row")?
            .0
            + 1
    };
    let line = text[start..].split(['\n', '\r']).next().unwrap();
    let mut units = 0;
    for (i, c) in line.char_indices() {
        if units == col {
            return Ok(start + i);
        }
        units += c.len_utf16();
    }
    ensure!(units == col, "Invalid UTF-16 position");
    Ok(start + line.len())
}

pub fn edit(text: &str, edits: &[Value]) -> Result<String> {
    let mut spans = vec![];
    for e in edits {
        let start = offset(text, &e["range"]["start"])?;
        let end = offset(text, &e["range"]["end"])?;
        spans.push((
            start,
            end,
            e["newText"].as_str().context("Missing edit text")?,
        ));
    }
    spans.sort_by_key(|e| e.0);
    let mut result = text.to_owned();
    let mut boundary = result.len();
    for (start, end, insert) in spans.into_iter().rev() {
        ensure!(
            start <= end && end <= boundary,
            "Overlapping or invalid edits"
        );
        result.replace_range(start..end, insert);
        boundary = start;
    }
    Ok(result)
}
pub fn rename(root: &Path, v: &Value) -> Result<Batch> {
    let root = root.canonicalize()?;
    let mut changes = vec![];
    if let Some(files) = v["changes"].as_object() {
        for (key, edits) in files {
            changes.push((key.as_str(), edits))
        }
    } else if let Some(docs) = v["documentChanges"].as_array() {
        for doc in docs {
            changes.push((
                doc["textDocument"]["uri"]
                    .as_str()
                    .context("File operations are disabled")?,
                &doc["edits"],
            ))
        }
    } else {
        bail!("No rename edits")
    }
    let mut plan = Batch::default();
    for (uri, edits) in changes {
        let path = from_uri(uri)?.canonicalize()?;
        ensure!(path.starts_with(&root), "Rename outside the workspace");
        let before = read_indexable(&path).context("Unreadable rename target")?;
        let after = edit(&before, edits.as_array().context("Invalid edits")?)?;
        plan.0.push(Change {
            before,
            after,
            path,
            included: true,
        });
    }
    Ok(plan)
}
pub fn location(value: &Value) -> Option<Location> {
    let path = from_uri(
        value["uri"]
            .as_str()
            .or_else(|| value["targetUri"].as_str())?,
    )
    .ok()?;
    let row = value["range"]["start"]["line"]
        .as_u64()
        .or_else(|| value["targetRange"]["start"]["line"].as_u64())? as usize;
    Some(Location {
        label: format!("Line {}", row + 1),
        row,
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utf16_and_overlap() {
        let change = json!({"range":{"start":{"line":1,"character":2},"end":{"line":1,"character":3}},"newText":"Z"});
        assert_eq!(
            edit("A\r\n💡a", std::slice::from_ref(&change)).unwrap(),
            "A\r\n💡Z"
        );
        assert!(edit("A\r\n💡a", &[change.clone(), change]).is_err());
        assert!(offset("💡", &json!({"line":0,"character":1})).is_err());
    }
    #[test]
    fn framing() {
        assert_eq!(
            packet(&mut "Content-Length: 2\r\n\r\n{}".as_bytes()).unwrap(),
            json!({})
        );
        assert!(packet(&mut "Content-Length: 999999999\r\n\r\n".as_bytes()).is_err());
    }
}
