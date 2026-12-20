use pulldown_cmark::{Event, Options, Parser, Tag};

#[derive(Default, Debug, Clone)]
pub struct PreviewLine {
    pub heading: bool,
    pub task: Option<bool>,
    pub code: bool,
    pub text: String,
}
/// Preserve source row numbers for synchronized scrolling. Do not load
/// remote resources or render active HTML in the notes pane.
pub fn markdown(text: &str) -> Vec<PreviewLine> {
    let mut rows = Vec::new();
    let mut fence = false;
    for line in text.split('\n') {
        let mut row = PreviewLine::default();
        if line.trim_start().starts_with("~~~") || line.trim_start().starts_with("```") {
            fence = !fence;
        } else if fence {
            row.text = line.to_owned();
            row.code = true;
        } else {
            for event in Parser::new_ext(
                line,
                Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH,
            ) {
                match event {
                    Event::Start(Tag::Heading { .. }) => row.heading = true,
                    Event::Start(Tag::Item) => row.text.push_str("•  "),
                    Event::Text(s) | Event::Code(s) => row.text.push_str(&s),
                    Event::TaskListMarker(done) => {
                        row.text.clear();
                        row.task = Some(done);
                        row.text.push_str(if done { "[x]  " } else { "[ ]  " })
                    }
                    Event::Rule => row.text.push_str("────────────────────────"),
                    _ => {}
                }
            }
        }
        rows.push(row);
    }
    rows
}
#[cfg(test)]
mod tests {
    #[test]
    fn preview_rows() {
        let rows = super::markdown("# Notes\n\n- [ ] **Test**\n- [x] Done");
        assert!(rows[0].heading);
        assert_eq!(rows[2].task, Some(false));
        assert!(rows[2].text.contains("Test"));
        assert_eq!(rows[3].task, Some(true));
    }
}
