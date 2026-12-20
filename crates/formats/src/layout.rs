//! File detection and lossless JSON whitespace edits for pasted data.
use anyhow::{Result, bail, ensure};

pub fn detect<'a>(text: &str, extension: &'a str) -> Result<&'a str> {
    if matches!(
        extension,
        "json" | "xml" | "svg" | "csv" | "yaml" | "yml" | "sql"
    ) {
        return Ok(extension);
    }
    let first = text.trim_start_matches(['\u{feff}', ' ', '\r', '\n', '\t']);
    ensure!(!first.is_empty(), "Paste data or open a data file first");
    if first.starts_with(['{', '[']) {
        return Ok("json");
    }
    if first.starts_with('<') {
        return Ok("xml");
    }
    let word = first
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    if matches!(
        word.as_str(),
        "SELECT"
            | "CREATE"
            | "DROP"
            | "WITH"
            | "UPDATE"
            | "INSERT"
            | "DELETE"
            | "ALTER"
            | "BEGIN"
            | "EXPLAIN"
            | "TRUNCATE"
            | "MERGE"
    ) || first.starts_with("--")
    {
        return Ok("sql");
    }
    if first.lines().next().is_some_and(|line| line.contains(','))
        && first.lines().nth(1).is_some_and(|line| line.contains(','))
    {
        return Ok("csv");
    }
    if first.starts_with("---")
        || first.starts_with("- ")
        || first
            .lines()
            .take(8)
            .any(|l| l.contains(": ") || l.trim_end().ends_with(':'))
    {
        return Ok("yaml");
    }
    if serde_json::from_str::<serde_json::Value>(first).is_ok() {
        return Ok("json");
    }
    bail!(
        "Expected JSON, XML, YAML, CSV or SQL. Check the file extension or paste structured data."
    )
}

/// Validate first. Formatting only changes insignificant whitespace, so repeated
/// keys, numeric spellings, escapes and original key order survive a round trip.
pub fn json_layout(text: &str, pretty: bool) -> Result<String> {
    let source = text.strip_prefix('\u{feff}').unwrap_or(text);
    serde_json::from_str::<serde_json::Value>(source)?;
    let mut output = String::with_capacity(text.len());
    if source.len() != text.len() {
        output.push('\u{feff}');
    }
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    let mut previous = ' ';
    let newline = |s: &mut String, depth: usize| {
        if pretty {
            s.push('\n');
            s.extend(std::iter::repeat_n(' ', depth * 2));
        }
    };
    for ch in source.chars() {
        if quoted {
            output.push(ch);
            if !escaped && ch == '"' {
                quoted = false;
            }
            escaped = !escaped && ch == '\\';
            continue;
        }
        if ch.is_ascii_whitespace() {
            continue;
        }
        if matches!(ch, ']' | '}') {
            depth = depth.saturating_sub(1);
            if !matches!(previous, '[' | '{') {
                newline(&mut output, depth);
            }
        } else if matches!(previous, ',' | '[' | '{') {
            newline(&mut output, depth);
        }
        output.push(ch);
        match ch {
            '[' | '{' => depth += 1,
            '"' => quoted = true,
            ':' if pretty => output.push(' '),
            _ => {}
        }
        previous = ch;
    }
    if text.ends_with('\n') {
        output.push('\n');
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scratch_data_detection() {
        for (sample, kind) in [
            (" {\"x\": 3}", "json"),
            ("<item/>", "xml"),
            ("name: ok", "yaml"),
            ("a,b\n1,2", "csv"),
            ("select 2", "sql"),
        ] {
            assert_eq!(detect(sample, "txt").unwrap(), kind);
            super::super::format(sample, "txt", true).unwrap();
        }
        assert!(detect("hello", "txt").is_err());
    }
    #[test]
    fn preserve_json_literals_and_duplicate_fields() {
        let src = r#"{"z":1.00,"a":[{},[]," \\ \" x , : } "],"z":-3e+4}"#;
        let pretty = json_layout(src, true).unwrap();
        assert!(pretty.contains("\n  \"z\": 1.00,"));
        assert_eq!(json_layout(&pretty, false).unwrap(), src);
        assert!(json_layout("{", true).is_err());
    }
}
