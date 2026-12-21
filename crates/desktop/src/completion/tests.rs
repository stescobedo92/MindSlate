use super::*;
use serde_json::json;

fn document(name: &str, text: &str) -> Document {
    let mut doc = Document::default();
    doc.rename_tab(name).unwrap();
    doc.edit(text);
    doc
}

#[test]
fn local_candidates_work_without_a_server_and_accept_in_one_undo() {
    let mut doc = document("demo.cs", "class Prison {}\npri");
    let mut list = Completion::start(&doc, false).unwrap();
    assert_eq!(list.items[0].label, "private");
    assert!(list.items.iter().any(|s| s.label == "Prison"));
    list.step(-1);
    assert_eq!(list.selected, list.items.len() - 1);
    list.step(1);
    let before = (doc.text(), doc.cursor());
    list.apply(&mut doc, list.selected);
    assert_eq!(doc.text(), "class Prison {}\nprivate");
    doc.undo();
    assert_eq!((doc.text(), doc.cursor()), before);
    assert!(doc.selection().is_empty());
}

#[test]
fn triggers_distinguish_manual_input_tags_numbers_and_members() {
    assert!(Completion::start(&document("t.cs", "a"), false).is_none());
    assert!(Completion::start(&document("t.cs", "a"), true).is_some());
    assert!(Completion::start(&document("t.cs", "42"), false).is_none());
    assert!(Completion::start(&document("t.cs", "catalog."), false).is_some());
    assert!(Completion::start(&document("t.cs", "<"), false).is_none());
    let doc = document("test.slnx", "<");
    assert!(
        Completion::start(&doc, false)
            .unwrap()
            .items
            .iter()
            .any(|i| i.label == "Project")
    );
}

#[test]
fn server_items_handle_utf16_replacement_ranges_and_deduplicate() {
    let mut doc = document("demo.cs", "first\n🦀.CouX");
    doc.go(doc.len() - 1, false);
    let mut list = Completion::start(&doc, false).unwrap();
    let before = doc.cursor();
    let range = json!({"start":{"line":1,"character":3},"end":{"line":1,"character":7}});
    list.merge(
        &doc,
        &json!({"items":[
            {"label":"Count","kind":10,"textEdit":{"replace":range,"newText":"Count"}},
            {"label":"Count"}, {"label":"NotAMatch"},
            {"label":"Counter","insertTextFormat":2,"insertText":"${1:Counter}"}
        ]}),
    );
    assert_eq!(list.items.len(), 1);
    assert_eq!(list.items[0].kind, "Property");
    list.apply(&mut doc, 0);
    assert_eq!(doc.text(), "first\n🦀.Count");
    assert_eq!(doc.cursor(), doc.len());
    doc.undo();
    assert_eq!(doc.cursor(), before);
    assert_eq!(doc.text(), "first\n🦀.CouX");
}

#[test]
fn a_late_response_or_invalid_edit_cannot_replace_text() {
    let mut doc = document("example.txt", "🦀.xyz");
    let mut list = Completion::start(&doc, false).unwrap();
    for (row, start, end) in [(0, 1, 6), (0, 3, 5), (1, 0, 6), (0, 3, 7)] {
        list.merge(
            &doc,
            &json!([{"label":"xyzTest","textEdit":{
                "range":{"start":{"line":row,"character":start},"end":{"line":row,"character":end}},
                "newText":"danger"
            }}]),
        );
        assert!(list.items.is_empty());
    }
    list.merge(&doc, &json!([{"label":"xyzTest","insertText":"xyzWord"}]));
    assert_eq!(list.items.len(), 1);
    doc.go(0, false);
    list.apply(&mut doc, 0);
    assert_eq!(doc.text(), "🦀.xyz");
    doc.edit("!");
    doc.go(list.cursor, false);
    list.apply(&mut doc, 0);
    assert_eq!(doc.text(), "!🦀.xyz");
}
