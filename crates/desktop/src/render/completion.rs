//! Place suggestions on the side of the caret that has enough room. They
//! never create a split view or change the editor's scroll position.
use super::*;

const HEIGHT: f32 = 27.;

impl Workbench {
    pub(super) fn suggestions(&self, c: &mut Canvas, p: Colors) {
        let Some(list) = &self.completion else { return };
        let m = &self.layout;
        let doc = self.doc();
        if list.items.is_empty()
            || !list.current(doc)
            || self.prompt.is_some()
            || self.term_focus
            || matches!(self.panel, Panel::Diff(_))
            || !(doc.top..doc.top + m.rows).contains(&doc.row())
        {
            return;
        }
        let top = m.editor_top + (doc.row() - doc.top) as f32 * m.step;
        let below = m.bottom - top - m.step;
        let above = top - m.editor_top;
        let wanted = list.items.len().min(8);
        let flip = below < wanted as f32 * HEIGHT + 12. && above > below;
        let space = if flip { above } else { below };
        let count = (((space - 12.) / HEIGHT) as usize).min(wanted);
        let w = (m.end - m.x - 18.).min(378.);
        if count == 0 || w < 160. {
            return;
        }
        let h = count as f32 * HEIGHT + 8.;
        let before = doc.segment(doc.row(), doc.left, doc.column().saturating_sub(doc.left));
        let cursor = m.x + 66. + before.replace('\t', "    ").width() as f32 * m.cell;
        let x = (cursor - 6.).clamp(m.x + 6., m.end - w - 8.);
        let y = if flip {
            top - h - 2.
        } else {
            top + m.step + 2.
        };
        let first = (list.selected + 1).saturating_sub(count);
        c.next();
        c.rounded([x + 2., y + 3., w, h], p.bg, 6.);
        c.rounded([x - 1., y - 1., w + 2., h + 2.], p.quiet, 6.);
        c.rounded([x, y, w, h], p.chrome, 5.);
        c.hit([x, y, w, h], Action::Disabled);
        for (i, item) in list.items.iter().enumerate().skip(first).take(count) {
            let top = y + 4. + (i - first) as f32 * HEIGHT;
            let b = [x + 4., top, w - 8., HEIGHT];
            let hover = c.hit(b, Action::Accept(i));
            let selected = list.selected == i;
            if hover || selected {
                c.rounded(b, if selected { p.tint } else { p.edge }, 3.);
            }
            let (symbol, color) = match item.kind {
                "Keyword" => ("K", p.orange),
                "Document" => ("Aa", p.soft),
                "Method" | "Function" => ("fn", p.blue),
                "Class" | "Struct" | "Interface" => ("C", p.accent),
                _ => ("•", p.blue),
            };
            c.label(
                [x + 10., top + 5., 22.],
                symbol,
                self.fonts.mono,
                12.,
                color,
            );
            c.label(
                [x + 36., top + 3., w - 136.],
                &item.label,
                self.fonts.mono,
                14.,
                if selected { p.accent } else { p.fg },
            );
            c.label(
                [x + w - 87., top + 5., 80.],
                item.kind,
                self.fonts.ui,
                12.,
                p.soft,
            );
        }
        if list.items.len() > count {
            let track = h - 8.;
            let thumb = (count as f32 * track / list.items.len() as f32).max(10.);
            let offset = first as f32 * (track - thumb) / (list.items.len() - count) as f32;
            c.rounded([x + w - 4., y + 4. + offset, 2., thumb], p.quiet, 1.);
        }
    }
}
