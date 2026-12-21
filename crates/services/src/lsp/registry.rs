//! One mapping for language IDs, project markers, installed tools and UI.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Server {
    pub id: &'static str,
    pub name: &'static str,
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub extensions: &'static [&'static str],
    pub markers: &'static [&'static str],
}
macro_rules! server {
    ($id:literal,$name:literal,$bin:literal,$args:expr,$ext:expr,$markers:expr) => {
        Server {
            id: $id,
            name: $name,
            program: $bin,
            args: $args,
            extensions: $ext,
            markers: $markers,
        }
    };
}
pub const SERVERS: &[Server] = &[
    server!(
        "csharp",
        "C#",
        "csharp-ls",
        &[],
        &["cs", "csx"],
        &[".csproj", ".sln", ".slnx"]
    ),
    server!(
        "rust",
        "Rust",
        "rust-analyzer",
        &[],
        &["rs"],
        &["cargo.toml"]
    ),
    server!(
        "python",
        "Python",
        "pyright-langserver",
        &["--stdio"],
        &["py", "pyi", "pyw"],
        &["pyproject.toml", "requirements.txt", "pyrightconfig.json"]
    ),
    server!(
        "typescript",
        "TypeScript",
        "typescript-language-server",
        &["--stdio"],
        &["ts", "tsx", "mts", "cts"],
        &["tsconfig.json"]
    ),
    server!(
        "javascript",
        "JavaScript",
        "typescript-language-server",
        &["--stdio"],
        &["js", "jsx", "mjs", "cjs"],
        &["jsconfig.json", "package.json"]
    ),
    server!("go", "Go", "gopls", &[], &["go"], &["go.mod", "go.work"]),
    server!(
        "php",
        "PHP",
        "intelephense",
        &["--stdio"],
        &["php", "phtml"],
        &["composer.json"]
    ),
    server!(
        "cpp",
        "C++",
        "clangd",
        &[],
        &[
            "cpp", "cc", "cxx", "c++", "cppm", "ccm", "cxxm", "ixx", "mpp", "hpp", "hxx", "hh",
            "h++", "ipp", "tpp", "inl"
        ],
        &["cmakelists.txt", "compile_commands.json"]
    ),
    server!("c", "C", "clangd", &[], &["c", "h"], &[]),
    server!(
        "json",
        "JSON",
        "vscode-json-language-server",
        &["--stdio"],
        &["json", "jsonc"],
        &[]
    ),
    server!(
        "yaml",
        "YAML",
        "yaml-language-server",
        &["--stdio"],
        &["yaml", "yml"],
        &[]
    ),
    server!(
        "html",
        "HTML",
        "vscode-html-language-server",
        &["--stdio"],
        &["html", "htm"],
        &[]
    ),
    server!(
        "css",
        "CSS",
        "vscode-css-language-server",
        &["--stdio"],
        &["css", "less", "scss"],
        &[]
    ),
];

pub fn for_extension(ext: &str) -> Option<&'static Server> {
    SERVERS
        .iter()
        .find(|s| s.extensions.iter().any(|e| e.eq_ignore_ascii_case(ext)))
}

pub fn marker(path: &Path) -> Option<&'static Server> {
    let file = path.file_name()?.to_str()?.to_ascii_lowercase();
    SERVERS.iter().find(|s| {
        s.markers.iter().any(|m| {
            if m.starts_with('.') {
                file.ends_with(m)
            } else {
                file == *m
            }
        })
    })
}

/// Prefer markers nearest the root. Source files override project inference.
pub fn project(files: &[PathBuf]) -> Option<(&'static Server, PathBuf)> {
    files
        .iter()
        .filter_map(|p| Some((marker(p)?, p)))
        .min_by_key(|(s, p)| (p.components().count(), s.id == "javascript"))
        .map(|(s, p)| (s, p.to_owned()))
}

pub fn language(ext: &str) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    let server = for_extension(ext)?;
    let id = match ext {
        "tsx" => "typescriptreact",
        "jsx" => "javascriptreact",
        "jsonc" => "jsonc",
        "less" => "less",
        "scss" => "scss",
        _ => server.id,
    };
    Some((id, server.program, server.args))
}

impl Server {
    /// Resolve at launch or when refreshing the list, never for every frame.
    pub fn executable(&self) -> Option<PathBuf> {
        use crate::program::{executable, installed};
        if let Some(p) = installed(self.program, true) {
            return Some(p);
        }
        let home = std::env::var_os(if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "HOME"
        })?;
        let mut tool = PathBuf::from(home)
            .join(".mindslate")
            .join("tools")
            .join(self.program);
        if cfg!(windows) {
            tool.set_extension("exe");
        }
        executable(&tool).then_some(tool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_and_project_mapping() {
        assert_eq!(language("cs").unwrap().0, "csharp");
        assert_eq!(language("tsx").unwrap().0, "typescriptreact");
        assert_eq!(for_extension("CS").unwrap().name, "C#");
        assert_eq!(
            marker(Path::new("Demo.CSPROJ")).unwrap().program,
            "csharp-ls"
        );
        assert_eq!(
            project(&["src/app.csproj".into(), "Cargo.toml".into()])
                .unwrap()
                .0
                .id,
            "rust"
        );
        assert_eq!(
            project(&["package.json".into(), "tsconfig.json".into()])
                .unwrap()
                .0
                .id,
            "typescript"
        );
        assert!(project(&["build.txt".into()]).is_none());
        assert!(language("txt").is_none());
    }
}
