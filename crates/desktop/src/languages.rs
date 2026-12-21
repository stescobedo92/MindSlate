//! Automatic server selection follows the active file. With a project file
//! or an untouched empty tab we initialize the workspace without sending a
//! fake source document to the server.
use crate::app::{Language, Workbench};
use slate_services::lsp::{self, Server};
use std::{collections::BTreeMap, path::PathBuf, sync::mpsc, thread};

/// Reuse a bundled grammar for related formats regardless of LSP availability.
pub(crate) fn grammar(ext: &str) -> &str {
    match ext {
        "slnx" | "csproj" | "fsproj" | "vbproj" | "vcxproj" | "props" | "targets" | "config"
        | "xaml" | "resx" | "svg" | "nuspec" | "xml" => "xml",
        "csx" => "cs",
        "cc" | "cxx" | "c++" | "hpp" | "hh" | "hxx" | "h++" | "cppm" | "ccm" | "cxxm" | "mpp"
        | "ixx" | "inl" | "ipp" | "tpp" => "cpp",
        "mjs" | "cjs" | "ts" | "tsx" | "jsx" => "js",
        "jsonc" | "jsonl" => "json",
        "mdx" => "md",
        "yml" => "yaml",
        "bash" | "zsh" => "sh",
        _ => ext,
    }
}

type Tools = BTreeMap<&'static str, PathBuf>;
#[derive(Default)]
pub struct Catalog {
    pub tools: Tools,
    pub project: Option<(&'static Server, PathBuf)>,
    pub explicit: bool,
    pub blocked: bool,
    pending: Option<mpsc::Receiver<Tools>>,
}
impl Catalog {
    pub fn refresh(&mut self) {
        self.blocked = std::env::var_os("MINDSLATE_DISABLE_LSP").is_some();
        let (send, recv) = mpsc::channel();
        self.pending = Some(recv);
        thread::spawn(move || {
            let found = lsp::SERVERS
                .iter()
                .filter_map(|s| Some((s.id, s.executable()?)))
                .collect();
            let _ = send.send(found);
        });
    }
    pub fn scanning(&self) -> bool {
        self.pending.is_some()
    }
    pub fn poll(&mut self) -> bool {
        let Some(found) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) else {
            return false;
        };
        self.tools = found;
        self.pending = None;
        true
    }
}
pub struct Target {
    pub server: &'static Server,
    pub path: PathBuf,
    pub root: PathBuf,
    pub extension: String,
    pub source: bool,
}
impl Workbench {
    pub fn server_target(&self) -> Option<Target> {
        let doc = self.doc();
        let ext = doc.extension();
        let (server, path, source) = if let Some(path) = doc.path.as_ref() {
            if let Some(s) = lsp::for_extension(&ext) {
                (s, path, true)
            } else {
                (lsp::marker(path)?, path, false)
            }
        } else if doc.is_empty() && self.explorer.is_some() && self.catalog.explicit {
            let (s, path) = self.catalog.project.as_ref()?;
            (*s, path, false)
        } else {
            return None;
        };
        let root = if self.explorer.is_some() && path.starts_with(&self.session.root) {
            self.session.root.clone()
        } else {
            path.parent()?.to_path_buf()
        };
        Some(Target {
            server,
            root,
            path: path.clone(),
            extension: if source {
                ext
            } else {
                server.extensions[0].into()
            },
            source,
        })
    }
    pub fn enabled(&self, server: &Server) -> bool {
        !self.catalog.blocked
            && !self.session.lsp_paused
            && !self.session.disabled_languages.contains(server.id)
    }
    pub fn toggle_server(&mut self, server: &Server) {
        if !self.session.disabled_languages.remove(server.id) {
            self.session.disabled_languages.insert(server.id.into());
        }
        if self.server_target().is_some_and(|t| t.server == server) {
            self.reset_language();
        }
        self.status = format!(
            "{} · {}",
            server.name,
            if self.enabled(server) {
                "Automatic"
            } else {
                "Disabled"
            }
        );
    }
    pub fn reset_language(&mut self) {
        let client = self.language.client.take().filter(|c| {
            self.server_target()
                .is_some_and(|t| self.enabled(t.server) && c.server == t.server && c.root == t.root)
        });
        self.language = Language {
            client,
            ..Language::default()
        };
    }
    pub fn start_language(&mut self) -> anyhow::Result<()> {
        self.language.checked = true;
        let Some(target) = self.server_target() else {
            self.language.client = None;
            return Ok(());
        };
        if !self.enabled(target.server) {
            self.language.client = None;
            return Ok(());
        }
        let Some(bin) = self.catalog.tools.get(target.server.id) else {
            self.language.failure = Some(format!("Install {} on PATH", target.server.program));
            self.language.client = None;
            return Ok(());
        };
        if let Some(client) = self.language.client.as_mut()
            && client.root == target.root
            && client.server == target.server
        {
            client.attach(&target.path, &target.extension)?;
        } else {
            self.language.client = Some(lsp::Client::launch(
                &target.root,
                &target.path,
                &target.extension,
                bin,
            )?);
        }
        self.language.project_only = !target.source;
        Ok(())
    }
    pub fn lsp_label(&self) -> String {
        let Some(t) = self.server_target() else {
            return "LSP list".into();
        };
        let name = t.server.name;
        let state = if !self.enabled(t.server) {
            "Off".into()
        } else if let Some(c) = &self.language.client {
            if c.ready {
                if self.language.errors.is_empty() {
                    "Ready".into()
                } else {
                    format!("{} issues", self.language.errors.len())
                }
            } else {
                "Starting".into()
            }
        } else if self.catalog.scanning() {
            "Checking".into()
        } else if !self.catalog.tools.contains_key(t.server.id) {
            "Missing".into()
        } else if self.language.failure.is_some() {
            "Error".into()
        } else {
            "Auto".into()
        };
        format!("LSP  {name} · {state}")
    }
}
