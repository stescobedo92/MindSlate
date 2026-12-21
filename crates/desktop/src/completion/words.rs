//! Offline candidates come from a bounded section of the current rope and
//! language vocabulary. They never require a workspace scan or server.
use slate_editor::Document;
use std::collections::BTreeSet;

pub fn identifier(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

pub fn nearby(doc: &Document, prefix: &str) -> BTreeSet<String> {
    let mut words = BTreeSet::new();
    let row = doc.row();
    let folded = prefix.to_lowercase();
    // Do not offer the word the user is currently editing as its own completion.
    let mut current = prefix.to_owned();
    current.extend(
        doc.segment(row, doc.column(), 128)
            .chars()
            .take_while(|c| identifier(*c)),
    );
    let mut remaining = 32 * 1024usize;
    let rows = (0..=150).flat_map(|offset| {
        let prev = row.checked_sub(offset);
        let next = (offset != 0 && row + offset < doc.lines()).then_some(row + offset);
        prev.into_iter().chain(next)
    });
    for n in rows {
        let line = doc.segment(n, 0, 1024);
        remaining = remaining.saturating_sub(line.len());
        for word in line.split(|c| !identifier(c)) {
            if word.len() > 1
                && word.len() <= 128
                && word != current
                && word.chars().next().is_some_and(|c| !c.is_numeric())
                && (if word.is_ascii() {
                    word.get(..folded.len())
                        .is_some_and(|s| s.eq_ignore_ascii_case(&folded))
                } else {
                    word.to_lowercase().starts_with(&folded)
                })
            {
                words.insert(word.to_owned());
                if words.len() >= 128 {
                    return words;
                }
            }
        }
        if remaining == 0 {
            break;
        }
    }
    words
}

pub fn keywords(ext: &str) -> &'static str {
    match ext {
        "slnx" => {
            "Solution Folder Project Path Name Id File Configurations Platform BuildType Dependency Type"
        }
        "csproj" | "fsproj" | "vbproj" | "props" | "targets" => {
            "Project Sdk PropertyGroup ItemGroup OutputType TargetFramework TargetFrameworks PackageReference ProjectReference Include Version Condition Nullable ImplicitUsings RootNamespace"
        }
        "cs" | "csx" => {
            "abstract as async await bool break case catch char class const continue decimal default delegate do double else enum event explicit false finally float for foreach get if in init int interface internal is long namespace new null object operator out override params partial private protected public readonly record ref required return sealed set static string struct switch this throw true try typeof using var virtual void while yield"
        }
        "rs" => {
            "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while Option Result None Some Ok Err String Vec"
        }
        "py" | "pyw" => {
            "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None not or pass raise return True try while with yield print range len"
        }
        "ts" | "js" | "tsx" | "jsx" | "mjs" | "cjs" => {
            "async await break case catch class const continue default delete else enum export extends false finally for from function if import in instanceof interface let new null of private public readonly return static switch this throw true try type typeof undefined var void while yield console"
        }
        "go" => {
            "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var true false nil string error append make"
        }
        "java" | "php" | "c" | "cpp" | "h" | "hpp" => {
            "abstract auto bool break case catch char class const continue default do double else enum extends false finally float for foreach function if implements import include int interface long namespace new null private protected public return static string struct switch this throw true try using void while"
        }
        "sql" => {
            "SELECT DISTINCT FROM WHERE JOIN INNER LEFT RIGHT ORDER BY GROUP HAVING LIMIT INSERT INTO VALUES UPDATE SET DELETE CREATE ALTER TABLE PRIMARY KEY REFERENCES NULL AND OR NOT AS"
        }
        "json" | "jsonc" | "yaml" | "yml" => "true false null",
        "html" | "htm" => {
            "html body head div span title section article main header footer input button form class style script link table"
        }
        _ => "",
    }
}
