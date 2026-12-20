//! Alignment for side-by-side review. Store one span per change and one
//! byte offset per source row, avoiding a second copy of the file contents.
use crate::Block;
use std::ops::Range;

#[derive(Debug)]
struct Span {
    display: Range<usize>,
    sides: [Range<usize>; 2],
}
#[derive(Debug)]
pub struct Alignment {
    offsets: [Vec<usize>; 2],
    spans: Vec<Span>,
    pub rows: usize,
}

impl Alignment {
    pub fn new(left: &str, right: &str, blocks: &[Block]) -> Self {
        let offsets = [left, right].map(|text| {
            let mut offsets = Vec::new();
            let mut position = 0;
            for line in text.split_inclusive('\n') {
                offsets.push(position);
                position += line.len();
            }
            offsets
        });
        let mut display = 0;
        let mut source = 0;
        let mut spans = Vec::with_capacity(blocks.len());
        for block in blocks {
            display += block.old.start - source;
            let end = display + block.old.len().max(block.new.len());
            spans.push(Span {
                display: display..end,
                sides: [block.old.clone(), block.new.clone()],
            });
            source = block.old.end;
            display = end;
        }
        let rows = display + offsets[0].len().saturating_sub(source);
        Self {
            offsets,
            spans,
            rows,
        }
    }
    pub fn start(&self, index: usize) -> usize {
        self.spans.get(index).map_or(0, |s| s.display.start)
    }
    /// A gap returns no source row. Unchanged rows have no change index.
    pub fn line<'a>(
        &self,
        side: usize,
        display: usize,
        text: &'a str,
    ) -> Option<(usize, &'a str, Option<usize>)> {
        let index = self.spans.partition_point(|s| s.display.start <= display);
        let (row, change) = if let Some(i) = index.checked_sub(1) {
            let span = &self.spans[i];
            let range = span.sides.get(side)?;
            if span.display.contains(&display) {
                let row = range.start + (display - span.display.start);
                if row >= range.end {
                    return None;
                }
                (row, Some(i))
            } else {
                (range.end + (display - span.display.end), None)
            }
        } else {
            (display, None)
        };
        let lines = self.offsets.get(side)?;
        let slice =
            text.get(*lines.get(row)?..lines.get(row + 1).copied().unwrap_or(text.len()))?;
        Some((row, slice.trim_end_matches(['\n', '\r']), change))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aligns_insertions_and_deletions() {
        let a = "a\nb\nc\nd\n";
        let b = "a\nnew\nb\nc\n";
        let layout = Alignment::new(a, b, &crate::blocks(a, b));
        assert_eq!(layout.rows, 5);
        assert_eq!(layout.line(0, 1, a), None);
        assert_eq!(layout.line(1, 1, b), Some((1, "new", Some(0))));
        assert_eq!(layout.line(0, 3, a), Some((2, "c", None)));
        assert_eq!(layout.line(1, 3, b), Some((3, "c", None)));
        assert_eq!(layout.start(1), 4);
        assert_eq!(layout.line(1, 4, b), None);
    }
}
