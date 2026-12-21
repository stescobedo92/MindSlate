//! Highlight the visible rows once per edit or viewport change. Parse a bounded
//! prefix for multiline constructs and horizontally scrolled strings.
use crate::themes::Tokens;
use slate_editor::{ColorScheme, Document};
use syntect::{easy::HighlightLines, highlighting::Theme, parsing::SyntaxSet};
use warpui::elements::{Highlight, HighlightedRange};

#[derive(PartialEq, Eq)]
struct Viewport {
    revision: u64,
    extension: String,
    top: usize,
    left: usize,
    rows: usize,
    columns: usize,
}

pub struct Syntax {
    set: SyntaxSet,
    theme: Theme,
    style: Option<(ColorScheme, bool)>,
    viewport: Option<Viewport>,
    spans: Vec<Vec<HighlightedRange>>,
}

impl Default for Syntax {
    fn default() -> Self {
        Self {
            set: SyntaxSet::load_defaults_newlines(),
            theme: Theme::default(),
            style: None,
            viewport: None,
            spans: Vec::new(),
        }
    }
}

impl Syntax {
    pub fn invalidate(&mut self) {
        self.viewport = None;
    }

    pub(super) fn visible(
        &mut self,
        d: &Document,
        rows: usize,
        columns: usize,
        style: (ColorScheme, bool),
        fg: u32,
    ) -> &[Vec<HighlightedRange>] {
        if self.style != Some(style) {
            self.theme = Tokens::for_scheme(style.0, style.1).theme(fg);
            self.style = Some(style);
            self.invalidate();
        }
        let viewport = Viewport {
            revision: d.revision(),
            extension: d.extension(),
            top: d.top,
            left: d.left,
            rows,
            columns,
        };
        if self.viewport.as_ref() == Some(&viewport) {
            return &self.spans;
        }

        let ext = crate::languages::grammar(&viewport.extension);
        let syntax = self
            .set
            .find_syntax_by_extension(ext)
            .unwrap_or_else(|| self.set.find_syntax_plain_text());
        let mut highlighter = HighlightLines::new(syntax, &self.theme);
        self.spans.clear();
        // No full-file parse during painting, even for a single-line log.
        for row in d.top.saturating_sub(32)..(d.top + rows).min(d.lines()) {
            let visible = row >= d.top;
            let left = if visible {
                d.left.saturating_sub(2048)
            } else {
                0
            };
            let prefix = if visible { d.left - left } else { 0 };
            let mut text = d.segment(row, left, if visible { prefix + columns } else { 1024 });
            let skip = text
                .chars()
                .take(prefix)
                .map(|c| if c == '\t' { 4 } else { 1 })
                .sum::<usize>();
            text = text.replace('\t', "    ");
            text.push('\n');
            let spans = highlighter.highlight_line(&text, &self.set);
            if !visible {
                continue;
            }
            let mut ranges = Vec::new();
            if let Ok(spans) = spans {
                let mut pos: usize = 0;
                for (style, word) in spans {
                    let next = pos + word.trim_end_matches('\n').chars().count();
                    let color = style.foreground;
                    if next > pos.max(skip) && Some(color) != self.theme.settings.foreground {
                        ranges.push(HighlightedRange {
                            highlight: Highlight::new().with_foreground_color(
                                pathfinder_color::ColorU::new(color.r, color.g, color.b, 255),
                            ),
                            highlight_indices: (pos.saturating_sub(skip)..next - skip).collect(),
                        });
                    }
                    pos = next;
                }
            }
            self.spans.push(ranges);
        }
        self.viewport = Some(viewport);
        &self.spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solution_tags_attributes_and_values_use_different_colors_in_each_theme() {
        let mut cache = Syntax::default();
        let mut doc = Document::default();
        doc.rename_tab("Demo.SLNX").unwrap();
        doc.edit("<Project Path=\"src/Hello.csproj\" />");
        for &(family, light, name) in crate::themes::PRESETS {
            let first = &cache.visible(&doc, 10, 90, (family, light), 0xffffff)[0];
            let at = |column| {
                first
                    .iter()
                    .find(|span| span.highlight_indices.contains(&column))
                    .unwrap_or_else(|| panic!("missing {column} in {name}"))
                    .highlight
            };
            assert_ne!(at(1), at(9), "{name}");
            assert_ne!(at(9), at(16), "{name}");
        }
    }

    #[test]
    fn a_scrolled_multiline_comment_preserves_its_scope_and_clips_tab_offsets() {
        let mut doc = Document::default();
        doc.rename_tab("script.rs").unwrap();
        doc.edit("/* start\n\tinside 🦀\n*/");
        doc.top = 1;
        doc.left = 1;
        let mut cache = Syntax::default();
        let spans = &cache.visible(&doc, 1, 6, (ColorScheme::Darcula, false), 0xffffff)[0];
        assert_eq!(
            spans
                .iter()
                .flat_map(|s| s.highlight_indices.clone())
                .collect::<Vec<_>>(),
            (0..6).collect::<Vec<_>>()
        );
    }
}
