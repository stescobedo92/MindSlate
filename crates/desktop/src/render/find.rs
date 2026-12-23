//! Document search reserves its own rows, keeping the current match visible.
use super::*;
use slate_editor::SearchAction::*;

impl Workbench {
    pub(super) fn find_bar(&self, c: &mut Canvas, p: Colors, prompt: &Prompt) {
        let m = &self.layout;
        let w = m.end - m.x;
        let compact = w < 680.;
        let x = m.x + 12.;
        let y = TOP + 9.;
        let buttons = m.end - if compact { 110. } else { 234. };
        let options = buttons - if compact { 83. } else { 204. };
        let save_icon = !prompt.double() || compact;
        let fields = (options - x - if save_icon { 42. } else { 10. }).max(32.);
        c.next();
        // Keep the menus and toolbar reachable while searching the document.
        c.hit([0., 80., m.width, m.height - 80.], Action::Escape);
        c.rect(m.x, TOP, w, m.editor_top - TOP, p.chrome);
        c.rect(m.x, m.editor_top - 1., w, 1., p.edge);
        for second in [false, true] {
            if second && !prompt.double() {
                break;
            }
            let top = if second { y + 40. } else { y };
            let active = prompt.second == second;
            let (value, hint) = if second {
                (&prompt.replacement, "Replace with…")
            } else {
                (&prompt.query, "Find…")
            };
            let area = [x, top, fields, 32.];
            c.hit(area, Action::Field(second));
            c.rounded(area, if active { p.accent } else { p.edge }, 5.);
            c.rounded([x + 1., top + 1., fields - 2., 30.], p.bg, 4.);
            let count = &prompt.matches;
            let total = count.ranges.len();
            let has_count = !second && !prompt.query.is_empty() && fields >= 146.;
            let limit = fields - 20. - if has_count { 91. } else { 0. };
            let advance = self.fonts.advance * 14.;
            let mut start = value.len();
            let mut width = 0.;
            for (idx, ch) in value.char_indices().rev() {
                let next = width
                    + unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0) as f32 * advance;
                if next > limit {
                    break;
                }
                width = next;
                start = idx;
            }
            if active && prompt.select_all && width > 0. {
                c.rect(x + 9., top + 5., width, 22., p.selection);
            }
            c.label(
                [x + 10., top + 6., limit],
                if value.is_empty() {
                    hint
                } else {
                    &value[start..]
                },
                self.fonts.mono,
                14.,
                if value.is_empty() { p.quiet } else { p.fg },
            );
            if active {
                c.rect(x + 10. + width, top + 6., 1.5, 20., p.accent);
            }
            if has_count {
                let text = if count.error.is_some() {
                    "Invalid regex".into()
                } else if total == 0 {
                    "No matches".into()
                } else {
                    format!("{} of {}", count.current + 1, total)
                };
                c.label(
                    [x + fields - 94., top + 7., 90.],
                    text,
                    self.fonts.ui,
                    12.,
                    if total == 0 { p.orange } else { p.accent },
                );
            }
        }
        if save_icon {
            self.icon_button(
                c,
                [options - 37., y, 32., 32.],
                ico::SAVE,
                Action::SavePattern,
            );
        }
        let a = if compact { 38. } else { 81. };
        self.button(
            c,
            [options, y, a, 32.],
            if compact { ".*" } else { ".*  Regex" },
            Action::Regex,
            self.regex,
        );
        self.button(
            c,
            [options + a + 2., y, buttons - options - a - 4., 32.],
            if compact { "Aa" } else { "Aa  Match case" },
            Action::Case,
            self.case,
        );
        let unit = if compact { 34. } else { 96. };
        for (idx, name, icon, op) in [
            (0., "Previous", ico::UP, Previous),
            (1., "Next", ico::DOWN, Next),
        ] {
            self.control(
                c,
                [buttons + idx * unit, y, unit - 2., 32.],
                if compact { "" } else { name },
                Some(icon),
                Action::Search(op),
                false,
            );
        }
        self.icon_button(c, [m.end - 40., y, 32., 32.], ico::CLOSE, Action::Escape);
        if prompt.double() {
            let top = y + 40.;
            if !compact {
                self.button(
                    c,
                    [options, top, 115., 32.],
                    "Save pattern",
                    Action::SavePattern,
                    false,
                );
            }
            let right = if compact { options } else { buttons };
            let half = (m.end - right - 9.) * 0.5;
            self.button(
                c,
                [right, top, half - 3., 32.],
                "Replace",
                Action::Search(Replace),
                true,
            );
            self.button(
                c,
                [right + half, top, half, 32.],
                "Replace all",
                Action::Search(All),
                false,
            );
        }
    }
}
