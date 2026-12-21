//! Highlight the visible rows once per edit or viewport change. Parse a bounded
//! prefix for multiline constructs and horizontally scrolled strings.
use crate::{app::Comparison, themes::Tokens};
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

pub(super) struct StyledLine {
    pub text: String,
    pub colors: Vec<HighlightedRange>,
}

pub struct Syntax {
    set: SyntaxSet,
    theme: Theme,
    style: Option<(ColorScheme, bool)>,
    viewport: Option<Viewport>,
    spans: Vec<Vec<HighlightedRange>>,
    review: Option<Viewport>,
    pub(super) sides: [Vec<StyledLine>; 2],
}

impl Default for Syntax {
    fn default() -> Self {
        Self {
            set: SyntaxSet::load_defaults_newlines(),
            theme: Theme::default(),
            style: None,
            viewport: None,
            spans: Vec::new(),
            review: None,
            sides: Default::default(),
        }
    }
}

impl Syntax {
    pub fn invalidate(&mut self) {
        self.viewport = None;
        self.review = None;
    }

    fn set_theme(&mut self, style: (ColorScheme, bool), fg: u32) {
        if self.style != Some(style) {
            self.theme = Tokens::for_scheme(style.0, style.1).theme(fg);
            self.style = Some(style);
            self.invalidate();
        }
    }

    /// Cache the two highlighted columns independently of the active document.
    /// Loading another comparison invalidates this viewport even for the same path.
    pub(super) fn review(
        &mut self,
        diff: &Comparison,
        top: usize,
        size: [usize; 2],
        style: (ColorScheme, bool),
        fg: u32,
    ) {
        self.set_theme(style, fg);
        let [rows, columns] = size;
        let extension = std::path::Path::new(&diff.label)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let viewport = Viewport {
            revision: 0,
            extension,
            top,
            left: diff.column,
            rows,
            columns,
        };
        if self.review.as_ref() == Some(&viewport) {
            return;
        }
        let grammar = crate::languages::grammar(&viewport.extension);
        let syntax = self
            .set
            .find_syntax_by_extension(grammar)
            .unwrap_or_else(|| self.set.find_syntax_plain_text());
        for (side, source) in [&diff.left, &diff.right].into_iter().enumerate() {
            let mut lexer = HighlightLines::new(syntax, &self.theme);
            let lines = &mut self.sides[side];
            lines.clear();
            for display in top.saturating_sub(32)..(top + rows).min(diff.alignment.rows) {
                let Some((_, line, _)) = diff.alignment.line(side, display, source) else {
                    if display >= top {
                        lines.push(StyledLine {
                            text: String::new(),
                            colors: Vec::new(),
                        });
                    }
                    continue;
                };
                let start = diff.column.saturating_sub(2048);
                let skip = diff.column - start;
                let mut text = line
                    .chars()
                    .take(diff.column + columns)
                    .collect::<String>()
                    .replace('\t', "    ")
                    .chars()
                    .skip(start)
                    .take(skip + columns)
                    .collect::<String>();
                text.push('\n');
                let spans = lexer.highlight_line(&text, &self.set).unwrap_or_default();
                if display >= top {
                    let colors = ranges_for(&self.theme, spans, skip);
                    text.pop();
                    lines.push(StyledLine {
                        text: text.chars().skip(skip).collect(),
                        colors,
                    });
                }
            }
        }
        self.review = Some(viewport);
    }

    pub(super) fn visible(
        &mut self,
        d: &Document,
        rows: usize,
        columns: usize,
        style: (ColorScheme, bool),
        fg: u32,
    ) -> &[Vec<HighlightedRange>] {
        self.set_theme(style, fg);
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
            self.spans
                .push(ranges_for(&self.theme, spans.unwrap_or_default(), skip));
        }
        self.viewport = Some(viewport);
        &self.spans
    }
}

fn ranges_for(
    theme: &Theme,
    spans: Vec<(syntect::highlighting::Style, &str)>,
    skip: usize,
) -> Vec<HighlightedRange> {
    let mut ranges = Vec::new();
    let mut pos: usize = 0;
    for (style, word) in spans {
        let next = pos + word.trim_end_matches('\n').chars().count();
        let color = style.foreground;
        if next > pos.max(skip) && Some(color) != theme.settings.foreground {
            ranges.push(HighlightedRange {
                highlight: Highlight::new().with_foreground_color(pathfinder_color::ColorU::new(
                    color.r, color.g, color.b, 255,
                )),
                highlight_indices: (pos.saturating_sub(skip)..next - skip).collect(),
            });
        }
        pos = next;
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn git_review_highlights_both_sides_with_aligned_gaps_and_unicode() {
        use crate::app::Source;
        use slate_services::git::Version;
        let mut cache = Syntax::default();
        let mut diff = Comparison::new(
            "int a = 1;\n".into(),
            "// café\nint a = 1;\n".into(),
            "src/module.hpp".into(),
            Source::Changes {
                before: Version::Index,
                after: Version::Working,
            },
        );
        for light in [true, false] {
            let style = (ColorScheme::VsCode, light);
            cache.review(&diff, 0, [8, 25], style, 0xffffff);
            assert!(cache.sides[0][0].text.is_empty());
            assert_eq!(cache.sides[1][0].text, "// café");
            for side in &cache.sides {
                assert_eq!(side[1].text, "int a = 1;");
                assert!(!side[1].colors.is_empty());
            }
            diff.column = 3;
            cache.review(&diff, 0, [8, 25], style, 0xffffff);
            assert_eq!(cache.sides[1][0].text, "café");
            assert_eq!(cache.sides[0][1].text, " a = 1;");
            diff.column = 0;
        }
    }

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
