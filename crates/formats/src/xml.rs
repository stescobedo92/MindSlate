use anyhow::{Result, ensure};
use quick_xml::{Reader, Writer, events::Event};
use roxmltree::Document;
use std::fmt::Write;

/// Avoid adding whitespace inside mixed content. Reject DTDs using the
/// parser's default policy. Preserve lexical tokens in formatted output.
pub fn format(text: &str, pretty: bool) -> Result<String> {
    let doc = Document::parse(text)?;
    if doc.descendants().any(|n| {
        n.has_children()
            && n.children().any(|c| c.is_element())
            && (n
                .children()
                .any(|c| c.is_text() && c.text().is_some_and(|s| !s.trim().is_empty()))
                || n.attribute(("http://www.w3.org/XML/1998/namespace", "space"))
                    == Some("preserve"))
    }) {
        return Ok(text.to_owned());
    }
    let mut reader = Reader::from_str(text);
    let mut writer = if pretty {
        Writer::new_with_indent(Vec::new(), b' ', 2)
    } else {
        Writer::new(Vec::new())
    };
    let mut elements = vec![doc.root()];
    let mut nodes = doc.descendants().filter(|n| n.is_element());
    loop {
        let event = reader.read_event()?;
        match &event {
            Event::Eof => break,
            Event::Start(_) => {
                if let Some(n) = nodes.next() {
                    elements.push(n)
                }
            }
            Event::Empty(_) => {
                nodes.next();
            }
            Event::End(_) => {
                elements.pop();
            }
            Event::Text(t)
                if t.as_ref().iter().all(u8::is_ascii_whitespace)
                    && elements
                        .last()
                        .is_some_and(|n| n.children().any(|c| c.is_element())) =>
            {
                continue;
            }
            _ => {}
        }
        writer.write_event(event)?;
    }
    Ok(String::from_utf8(writer.into_inner())?)
}

/// Compare expanded names and sorted attributes, preserving sibling order.
/// This representation is for inspection only, never written as XML.
pub fn canonical(text: &str) -> Result<String> {
    let doc = Document::parse(text)?;
    let mut out = String::new();
    for node in doc.descendants().skip(1) {
        let depth = node.ancestors().take(258).count() - 2;
        ensure!(depth < 256, "XML exceeds tree depth limit");
        if node.is_element() {
            let tag = node.tag_name();
            let mut attrs: Vec<_> = node
                .attributes()
                .map(|a| {
                    format!(
                        "{}{}={:?}",
                        a.namespace()
                            .map(|ns| format!("{{{ns}}}"))
                            .unwrap_or_default(),
                        a.name(),
                        a.value()
                    )
                })
                .collect();
            attrs.sort();
            writeln!(
                out,
                "{}+  {}{}  {}",
                "    ".repeat(depth),
                tag.namespace()
                    .map(|ns| format!("{{{ns}}}"))
                    .unwrap_or_default(),
                tag.name(),
                attrs.join("  ")
            )?;
        } else if node.is_text()
            && let Some(t) = node.text()
            && !t.trim().is_empty()
        {
            writeln!(out, "{}{:?}", "    ".repeat(depth), t)?;
        }
    }
    Ok(out)
}
