//! Exercise real command dispatch and hit testing without opening native dialogs.
use super::*;
use crate::canvas::Canvas;
use pathfinder_geometry::vector::vec2f;
use warpui::fonts::FamilyId;

fn wait_until(mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed().as_secs() < 60, "Worker did not finish");
        thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn hit_testing_uses_display_cells_and_returns_character_offsets() {
    let line = "a\t文é";
    assert_eq!(column_at(line, 3), 1);
    assert_eq!(column_at(line, 5), 2);
    assert_eq!(column_at(line, 6), 2);
    assert_eq!(column_at(line, 7), 3);
    assert_eq!(column_at(line, 99), 4);
}

fn editor() -> Workbench {
    let mut app = Workbench::empty(Fonts {
        ui: FamilyId(0),
        mono: FamilyId(0),
        terminal: FamilyId(0),
        terminal_advance: 0.6,
        nerd: false,
        bold: FamilyId(0),
        advance: 0.6,
    });
    app.session.font_size = Session::DEFAULT_FONT_SIZE;
    app.catalog.blocked = true;
    app
}

#[test]
fn toolbar_switches_search_modes_in_one_click_without_losing_state() -> Result<()> {
    let mut app = editor();
    app.doc_mut().edit("item1 item2");
    app.doc_mut().go(0, false);
    let click = |app: &mut Workbench, x, mode| -> Result<()> {
        let mut canvas = Canvas::default();
        app.draw(&mut canvas, 1190., 760.);
        app.handle(canvas.action_at(vec2f(x, 60.)).expect("toolbar target"))?;
        assert!(matches!(&app.prompt, Some(p) if p.mode == Mode::Command(mode)));
        Ok(())
    };
    click(&mut app, 390., Cmd::Find)?;
    app.handle(Action::Regex)?;
    app.handle(Action::Case)?;
    app.handle(Action::Text(r"item\d".into()))?;
    app.handle(Action::Search(SearchAction::Next))?;
    click(&mut app, 455., Cmd::Replace)?;
    app.handle(Action::Field(true))?;
    app.handle(Action::Text("replacement".into()))?;
    click(&mut app, 390., Cmd::Find)?;
    click(&mut app, 455., Cmd::Replace)?;
    let prompt = app.prompt.as_ref().unwrap();
    assert_eq!(prompt.query, r"item\d");
    assert_eq!(prompt.replacement, "replacement");
    assert!(!prompt.second && app.regex && app.case);
    assert_eq!(prompt.matches.current, 1);
    app.handle(Action::Search(SearchAction::Replace))?;
    assert_eq!(app.doc().text(), "item1 replacement");
    Ok(())
}

#[test]
fn consecutive_saves_publish_canonical_paths_without_manual_refresh() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let mut app = editor();
    app.session.root = root.clone();
    app.rescan();
    let settle = |app: &mut Workbench| {
        wait_until(|| {
            app.tick();
            app.scan.is_none() && !app.explorer.as_ref().unwrap().loading()
        })
    };
    settle(&mut app);
    assert!(app.explorer.as_ref().unwrap().rows.is_empty());
    let files = ["Destino.md", "Origen.md", "invalid.json", "prueba.xml"];
    for (i, name) in files.iter().enumerate() {
        if i > 0 {
            app.command(Cmd::New)?;
        }
        app.doc_mut()
            .edit(if i == 1 { "[[Destino]]" } else { "test" });
        // The native dialog returns a normal path even for a verbatim workspace.
        app.save_to(i, dir.path().join(name))?;
        if i == 0 {
            settle(&mut app);
            assert_eq!(app.index.files, [root.join(name)]);
            assert_eq!(app.explorer.as_ref().unwrap().rows.len(), 1);
        }
    }
    settle(&mut app);
    assert_eq!(app.index.files.len(), 4);
    assert_eq!(app.index.links[0].label, "Destino");
    let tree = app.explorer.as_ref().unwrap();
    assert_eq!(tree.rows.len(), 4);
    for file in files {
        assert!(tree.rows.iter().any(|r| r.entry.path == root.join(file)));
        assert!(app.index.files.contains(&root.join(file)));
    }
    std::fs::write(root.join(".gitignore"), "*.log\n")?;
    app.save_to(app.active, dir.path().join("ignore.log"))?;
    settle(&mut app);
    assert!(!app.index.files.contains(&root.join("ignore.log")));
    assert!(
        app.explorer
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .all(|r| !r.entry.path.ends_with("ignore.log"))
    );
    Ok(())
}

fn tree_content(app: &mut Workbench) -> &Result<Vec<String>> {
    wait_until(|| {
        let Panel::Tree(tree) = &mut app.panel else {
            panic!("Document tree closed unexpectedly");
        };
        tree.poll(&app.docs[app.active]);
        tree.content.is_some()
    });
    let Panel::Tree(tree) = &app.panel else {
        unreachable!()
    };
    tree.content.as_ref().unwrap()
}

#[test]
fn tree_tracks_edits_parse_errors_undo_and_saves_without_a_server() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = editor();
    app.doc_mut().edit("<items><item/><item/></items>");
    app.save_to(0, dir.path().join("prueba.xml"))?;
    app.command(Cmd::Tree)?;
    let rows = tree_content(&mut app).as_ref().unwrap();
    assert_eq!(rows.len(), 3);
    app.handle(Action::Run(Cmd::All))?;
    app.handle(Action::Text("<items><new/></items>".into()))?;
    assert_eq!(app.panel_len(), 0);
    let rows = tree_content(&mut app).as_ref().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[1].contains("new"));
    app.handle(Action::Run(Cmd::Save))?;
    assert_eq!(app.panel_len(), 2);
    app.handle(Action::Run(Cmd::All))?;
    app.handle(Action::Text("<items>".into()))?;
    assert!(tree_content(&mut app).is_err());
    app.handle(Action::Run(Cmd::Undo))?;
    app.handle(Action::Run(Cmd::SaveAll))?;
    assert!(tree_content(&mut app).as_ref().unwrap()[1].contains("new"));
    Ok(())
}

#[test]
fn edits_invalidate_an_outstanding_json_parse_even_before_first_poll() -> Result<()> {
    let mut app = editor();
    app.doc_mut().edit(r#"{"old":true}"#);
    app.command(Cmd::Tree)?;
    app.handle(Action::Run(Cmd::All))?;
    app.handle(Action::Text(r#"{"current":123}"#.into()))?;
    let rows = tree_content(&mut app).as_ref().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[1].contains("current"));
    Ok(())
}

fn key(key: &str, ctrl: bool) -> Action {
    Action::Key(Keystroke {
        key: key.into(),
        ctrl,
        alt: false,
        shift: false,
        cmd: false,
        meta: false,
    })
}

#[test]
fn javascript_manual_completion_keeps_local_words_and_keywords_without_lsp() -> Result<()> {
    let mut app = editor();
    app.doc_mut().rename_tab("example.js")?;
    app.doc_mut().edit("const formatReport = 1;\nfo");
    app.handle(key(" ", true))?;
    let list = app.completion.as_mut().unwrap();
    assert!(list.manual);
    assert!(
        list.items
            .iter()
            .any(|s| s.label == "for" && s.kind == "Keyword")
    );
    list.selected = list
        .items
        .iter()
        .position(|s| s.label == "formatReport" && s.kind == "Document")
        .unwrap();
    app.handle(key("tab", false))?;
    assert!(app.doc().text().ends_with("\nformatReport"));
    Ok(())
}

#[test]
#[ignore = "requires gopls and Go on PATH"]
fn go_member_completions_are_semantic_and_tab_inserts_the_selection() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    std::fs::write(root.join("go.mod"), "module example.org/test\n\ngo 1.22\n")?;
    let path = root.join("main.go");
    let start = r#"package main
import (
    "fmt"
    "time"
)
type Persona struct { Nombre string }
func main() {
    p := Persona{}
"#;
    std::fs::write(&path, format!("{start}fmt.Println(p, time.Now())\n}}\n"))?;
    let mut app = editor();
    app.docs[0] = Document::open(&path)?;
    app.language.client = Some(lsp::Client::start(&root, &path, "go")?);
    app.language.checked = true;
    for (expr, expected, selected) in [
        ("p.N", &["Nombre"][..], "Nombre"),
        ("fmt.Pr", &["Print", "Printf", "Println"][..], "Printf"),
        ("time.Now().Y", &["Year", "YearDay"][..], "YearDay"),
    ] {
        app.doc_mut().replace(&format!("{start}{expr}\n}}\n"));
        let end = start.len() + expr.len();
        app.doc_mut().go(end, false);
        app.suggest(false);
        wait_until(|| {
            app.check_lsp().unwrap();
            let items = &app.completion.as_ref().unwrap().items;
            expected.iter().all(|name| {
                items
                    .iter()
                    .any(|s| s.label == *name && matches!(s.kind, "Method" | "Field" | "Function"))
            })
        });
        let list = app.completion.as_mut().unwrap();
        list.selected = list.items.iter().position(|s| s.label == selected).unwrap();
        app.handle(key("tab", false))?;
        let (base, _) = expr.rsplit_once('.').unwrap();
        assert!(app.doc().text().contains(&format!("{base}.{selected}")));
        app.language.changed = None;
    }
    Ok(())
}
