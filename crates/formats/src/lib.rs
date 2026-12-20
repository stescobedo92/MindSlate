//! Pure transformations. The desktop layer places results in an undoable
//! buffer and only writes to disk when the user explicitly saves.
mod markdown;
mod xml;
use anyhow::{Context, Result, bail, ensure};
pub use markdown::*;
use serde_json::Value;
use sqlparser::{dialect::GenericDialect, parser::Parser};
use std::collections::BTreeSet;

pub fn format(text: &str, ext: &str, pretty: bool) -> Result<String> {
    match ext {
        "json" | "txt" => json(&serde_json::from_str(text)?, pretty),
        "yaml" | "yml" => {
            let value: Value = yaml_serde::from_str(text)?;
            if pretty {
                Ok(yaml_serde::to_string(&value)?)
            } else {
                json(&value, false)
            }
        }
        "sql" => {
            let statements = Parser::parse_sql(&GenericDialect {}, text)?;
            ensure!(!statements.is_empty(), "No SQL statement");
            let items: Vec<_> = statements
                .iter()
                .map(|s| {
                    if pretty {
                        format!("{s:#}")
                    } else {
                        s.to_string()
                    }
                })
                .collect();
            Ok(items.join(if pretty { ";\n\n" } else { ";" }) + ";")
        }
        "xml" | "svg" => xml::format(text, pretty),
        "csv" => write_table(&table(text)?),
        _ => bail!("Supported formats: JSON, YAML, CSV, XML and SQL"),
    }
}

pub fn json(value: &Value, pretty: bool) -> Result<String> {
    Ok(if pretty {
        serde_json::to_string_pretty(value)?
    } else {
        serde_json::to_string(value)?
    })
}

pub fn canonical(text: &str, ext: &str) -> Result<String> {
    match ext {
        "xml" | "svg" => xml::canonical(text),
        "json" | "txt" => format(text, "json", true),
        _ => bail!("Semantic comparison requires JSON or XML"),
    }
}
pub fn to_yaml(text: &str) -> Result<String> {
    Ok(yaml_serde::to_string(&serde_json::from_str::<Value>(
        text,
    )?)?)
}

/// Accept JSON Pointer or a simple root path with field and array selectors.
pub fn extract(text: &str, path: &str) -> Result<String> {
    let root: Value = serde_json::from_str(text)?;
    let mut value = &root;
    if path.starts_with('/') {
        value = value.pointer(path).context("Path not found")?;
    } else {
        let mut tail = path.strip_prefix('$').context("Start a path with $ or /")?;
        while !tail.is_empty() {
            if let Some(field) = tail.strip_prefix('.') {
                let end = field.find(['.', '[']).unwrap_or(field.len());
                ensure!(end > 0, "Empty key");
                value = value.get(&field[..end]).context("Missing key")?;
                tail = &field[end..];
            } else if let Some(index) = tail.strip_prefix('[') {
                let (n, rest) = index.split_once(']').context("Unclosed index")?;
                value = value
                    .get(n.parse::<usize>()?)
                    .context("Invalid array index")?;
                tail = rest;
            } else {
                bail!("Invalid selector")
            }
        }
    }
    json(value, true)
}

pub type Table = Vec<Vec<String>>;
pub fn table(text: &str) -> Result<Table> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(text.as_bytes());
    let mut rows = vec![];
    for record in reader.records() {
        rows.push(record?.iter().map(String::from).collect());
    }
    ensure!(!rows.is_empty(), "Empty CSV");
    Ok(rows)
}
pub fn write_table(rows: &[Vec<String>]) -> Result<String> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    for row in rows {
        writer.write_record(row)?
    }
    Ok(String::from_utf8(writer.into_inner()?)?)
}
pub fn to_csv(text: &str) -> Result<String> {
    let entries: Vec<serde_json::Map<String, Value>> = serde_json::from_str(text)?;
    let keys: Vec<_> = entries
        .iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    ensure!(!keys.is_empty(), "Expected an array of objects");
    let mut rows = vec![keys.clone()];
    for record in entries {
        rows.push(
            keys.iter()
                .map(|k| match record.get(k) {
                    Some(Value::String(s)) => s.clone(),
                    Some(v) => v.to_string(),
                    None => String::new(),
                })
                .collect(),
        );
    }
    write_table(&rows)
}

pub fn tree(text: &str, ext: &str) -> Result<Vec<String>> {
    if matches!(ext, "xml" | "svg") {
        return Ok(xml::canonical(text)?.lines().map(str::to_string).collect());
    }
    fn visit(value: &Value, key: &str, depth: usize, rows: &mut Vec<String>) {
        let title = match value {
            Value::Object(m) => format!("+  {key}  ·  {} fields", m.len()),
            Value::Array(a) => format!("+  {key}  ·  {} items", a.len()),
            _ => format!("{key}    {value}"),
        };
        rows.push(format!("{}{title}", "    ".repeat(depth)));
        match value {
            Value::Object(m) => {
                for (k, v) in m {
                    visit(v, k, depth + 1, rows)
                }
            }
            Value::Array(a) => {
                for (i, v) in a.iter().enumerate() {
                    visit(v, &format!("[{i}]"), depth + 1, rows)
                }
            }
            _ => {}
        }
    }
    let mut rows = vec![];
    visit(&serde_json::from_str(text)?, "$", 0, &mut rows);
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths() {
        assert_eq!(
            extract(r#"{"rows":[{"x":42}]}"#, "$.rows[0].x").unwrap(),
            "42"
        );
        assert!(extract("[]", "$[4]").is_err());
    }
    #[test]
    fn csv_quoting() {
        let s = to_csv(r#"[{"a":"one,two"},{"b":"four"}]"#).unwrap();
        assert_eq!(table(&s).unwrap()[1], ["one,two", ""]);
    }
    #[test]
    fn semantic_comparison() {
        assert_eq!(
            canonical("<x b='1' a='2'/>", "xml").unwrap(),
            canonical("<x a='2' b='1'></x>", "xml").unwrap()
        );
        assert!(format("<x></y>", "xml", true).is_err());
        assert!(format("SELECT * FROM", "sql", true).is_err());
        assert!(format("x: [", "yaml", true).is_err());
    }
}
