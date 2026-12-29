use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable as _;
use localsheets_engine::Session;
use localsheets_engine::core::{CellRef, Value};

use super::*;
use crate::Services;

type Harness = egui_kittest::Harness<'static, SheetApp>;

const THERE: &[u8] = b"somebody's file";

/// A folder of one test, gone with it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!("localsheets-save-to-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    fn path(&self, name: &str) -> String {
        // Put together as text: `join` is not what is on trial.
        format!("{}{}{name}", self.0.to_str().unwrap(), std::path::MAIN_SEPARATOR)
    }

    fn with(&self, name: &str) -> String {
        let path = self.path(name);
        std::fs::write(&path, THERE).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(why) = std::fs::remove_dir_all(&self.0) {
            eprintln!("left behind: {} ({why})", self.0.display());
        }
    }
}

/// An app with a change, whose save dialog answers `answer`.
fn app(answer: &str) -> SheetApp {
    let mut session = Session::new();
    session.new_workbook();
    let answer = answer.to_owned();
    let mut app = SheetApp::new(session, Services { pick_save: Some(Box::new(move |_| Some(answer.clone()))), ..Default::default() });
    app.ui.language = crate::i18n::Language::En;
    app.follow_active_window();
    app.run("cell.set", json!({"cell": "A1", "input": "12"})).unwrap();
    app
}

fn drawn(app: SheetApp) -> Harness {
    let builder = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 900.0));
    let mut h = builder.build_ui_state(
        |ui, app: &mut SheetApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

fn press(h: &mut Harness, key: Key) {
    for pressed in [true, false] {
        h.input_mut().events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(1);
}

fn click(h: &mut Harness, label: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, label).click();
    h.run_steps(3);
}

#[test]
fn one_function_says_the_name_that_is_written() {
    let folder = Folder::new();
    let (or, only) = (Type::Or("xlsx"), Type::Only("csv"));
    for (answered, kind, written) in [
        ("Book", or, "Book.xlsx"),
        ("Book", Type::Or("xlsm"), "Book.xlsm"),
        ("Book.", or, "Book.xlsx"),
        ("Book..xlsx", or, "Book.xlsx"),
        ("Book...", or, "Book.xlsx"),
        ("Book.XLSX", or, "Book.XLSX"),
        ("Book.pdf", or, "Book.pdf"),
        // Refused by the command: it may be a slip.
        ("Book.cvs", or, "Book.cvs"),
        ("Book", only, "Book.csv"),
        ("Book.CSV", only, "Book.csv"),
        ("Book.xlsx", only, "Book.csv"),
        ("Book..csv", only, "Book.csv"),
        ("Q1 v1.2", only, "Q1 v1.2.csv"),
        ("...", or, "..."),
    ] {
        assert_eq!(saved_path(&folder.path(answered), kind), folder.path(written), "{answered}, {kind:?}");
    }
    // The dialog asked about a file of this very name (Windows drops a dot only at the very end).
    let there = folder.with("Kept..xlsx");
    assert_eq!(saved_path(&there, or), there);
}

/// Every way to a file whose final name isn't the one the save dialog asked about, or that had no dialog.
#[test]
fn a_file_in_the_way_is_not_replaced_without_a_question() {
    type Way = (&'static str, &'static str, &'static str, fn(&mut SheetApp, &str));
    let ways: [Way; 7] = [
        ("Save As", "Book", "Book.xlsx", |app, _| app.open_dialog("saveAs", json!({}))),
        ("Save As, a dot at the end", "Book..xlsx", "Book.xlsx", |app, _| app.open_dialog("saveAs", json!({}))),
        ("Save", "Book", "Book.xlsx", |app, _| app.run_or_alert("file.save", json!({}))),
        ("the PDF command", "Book.xlsx", "Book.pdf", |app, _| app.run_or_alert("file.exportPdf", json!({}))),
        ("Export, CSV", "Book.xlsx", "Book.csv", |app, _| assert!(!crate::backstage::export_as(app, "csv"))),
        ("Export, web page", "Book", "Book.html", |app, _| assert!(!crate::backstage::export_as(app, "html"))),
        ("a path typed", "", "Book.csv", |app, path| {
            let save = Save { command: "file.exportCsv", params: json!({}) };
            assert!(!app.save_at(path, false, Type::Only("csv"), save));
        }),
    ];
    let mut wrong = Vec::new();
    for (way, answered, written, save) in ways {
        for replace in [false, true] {
            let folder = Folder::new();
            let there = folder.with(written);
            let mut app = app(&folder.path(answered));
            save(&mut app, &there);
            let untouched = std::fs::read(&there).unwrap() == THERE;
            let asks = app.replace.as_ref().is_some_and(|r| r.path == there);
            app.answer_replace(replace, &egui::Context::default());
            let now = std::fs::read(&there).unwrap() == THERE;
            if !untouched || !asks || now == replace || app.replace.is_some() || app.message.is_some() {
                wrong.push(format!("{way}, {replace}: untouched {untouched}, asks {asks}, after {now}, {:?}", app.message));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What the person sees of the file is the name it has on the disk.
#[test]
fn the_title_and_the_recent_list_have_the_name_written() {
    for in_the_way in [false, true] {
        let folder = Folder::new();
        let written = folder.path("Book.xlsx");
        if in_the_way {
            folder.with("Book.xlsx");
        }
        let mut app = app(&folder.path("Book..xlsx"));
        app.open_dialog("saveAs", json!({}));
        assert_eq!(app.replace.is_some(), in_the_way);
        app.answer_replace(true, &egui::Context::default());
        let doc = app.session.active().unwrap();
        assert_eq!((doc.path.as_deref(), doc.display_title().as_str(), doc.is_dirty()), (Some(written.as_str()), "Book.xlsx", false));
        assert_eq!(app.ui.recent, [written]);
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1, "nothing under the name typed");
    }
}

/// The system's dialog has already asked about the name it answers with.
#[test]
fn what_the_save_dialog_asked_about_is_not_asked_again() {
    let folder = Folder::new();
    let there = folder.with("Book.xlsx");
    let mut app = app(&there);
    app.open_dialog("saveAs", json!({}));
    assert!(app.replace.is_none() && app.message.is_none());
    assert!(!app.session.active().unwrap().is_dirty());
    // The same file in other letters, where the disk doesn't tell them apart.
    let other = folder.with("Data.CSV");
    if exists(&folder.path("Data.csv")) {
        let mut app = super::tests::app(&other);
        assert!(crate::backstage::export_as(&mut app, "csv") && app.replace.is_none());
    }
}

/// The Enter that closed the system's dialog, held or repeated, answers nothing, and one given to the question
/// answers only with a button in focus. Escape is Cancel.
#[test]
fn no_key_replaces_the_file_by_itself() {
    let folder = Folder::new();
    let there = folder.with("Book.xlsx");
    let mut h = drawn(app(&folder.path("Book")));
    h.state_mut().open_dialog("saveAs", json!({}));
    for repeat in [false, true, true] {
        h.input_mut().events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.input_mut().events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert!(h.state().replace.is_some() && std::fs::read(&there).unwrap() == THERE, "Enter answered");
    // Nor does a key reach the sheet behind it.
    press(&mut h, Key::Delete);
    assert!(h.state().editor.is_none() && h.state().session.active().unwrap().wb.active().unwrap().value(CellRef::default()) == Value::Number(12.0));
    press(&mut h, Key::Escape);
    assert!(h.state().replace.is_none() && std::fs::read(&there).unwrap() == THERE);
    assert!(h.state().session.active().unwrap().is_dirty());
    h.state_mut().open_dialog("saveAs", json!({}));
    h.run_steps(3);
    click(&mut h, "Replace");
    assert!(h.state().replace.is_none() && std::fs::read(&there).unwrap() != THERE);
}

/// The File view under a question hears nothing: Escape is the question's, and the next one the view's.
#[test]
fn escape_on_a_question_over_the_file_view_leaves_the_view() {
    let folder = Folder::new();
    folder.with("Book.xlsx");
    for asked in ["the file in the way", "a macro"] {
        let mut h = drawn(app(&folder.path("Book")));
        h.state_mut().open_backstage(crate::backstage::Page::SaveAs);
        h.run_steps(2);
        let app = h.state_mut();
        if asked == "a macro" {
            app.macros.question = Some(crate::macro_ui::Question {
                doc: app.session.active().unwrap().uid,
                title: "Run Macro".into(),
                text: "Run macro 'Put'?".into(),
                command: "macro.run".into(),
                params: json!({"name": "Put"}),
                choices: vec![("Run".into(), json!({"approve": true}))],
            });
        } else {
            app.run_or_alert("file.save", json!({}));
        }
        h.run_steps(3);
        assert!(h.state().asks() && h.state().message.is_none(), "{asked}: {:?}", h.state().message);
        press(&mut h, Key::Escape);
        assert!(h.state().backstage.is_some(), "{asked}: the view closed");
        assert!(!h.state().asks(), "{asked}: the question stayed");
        press(&mut h, Key::Escape);
        assert!(h.state().backstage.is_none(), "{asked}: the next Escape is the view's");
    }
}

/// Two workbooks on one file would undo each other's saves, so the second is refused, before any question about
/// replacing the file, which stays as it is.
#[test]
fn a_file_open_in_another_window_is_not_offered_to_be_replaced() {
    for (command, kind) in [("file.save", Type::Or("xlsx")), ("file.saveAs", Type::Or("xlsx")), ("file.exportCsv", Type::Only("csv"))] {
        let folder = Folder::new();
        let ext = if command == "file.exportCsv" { "csv" } else { "xlsx" };
        let theirs = folder.path(&format!("Theirs.{ext}"));
        let mut app = app(&theirs);
        app.run("file.save", json!({"path": theirs})).unwrap();
        if ext == "csv" {
            app.run("file.open", json!({"path": theirs})).unwrap();
        }
        let bytes = std::fs::read(&theirs).unwrap();
        app.run("file.new", json!({})).unwrap();
        app.run("cell.set", json!({"cell": "A1", "input": "mine"})).unwrap();
        // Typed in the dialog that asks nothing, in other letters and without the type.
        for (name, asked) in [("Theirs", true), ("Theirs", false), (&*format!("Theirs.{ext}"), true)] {
            let save = Save { command, params: json!({}) };
            assert!(!app.save_at(&folder.path(name), asked, kind, save), "{command}, {name}");
            assert!(app.replace.is_none(), "{command}, {name}: asked about");
            let (_, says) = app.message.take().unwrap();
            assert!(says.starts_with(&format!("Theirs.{ext} is open in another window.")), "{says}");
            let shown = crate::i18n::Language::PtBr.tr_error(&says);
            assert!(shown.contains("está aberto em outra janela"), "{shown}");
        }
        assert_eq!(std::fs::read(&theirs).unwrap(), bytes, "{command}");
        assert!(app.session.active().unwrap().path.is_none() && app.session.active().unwrap().is_dirty());
    }
}

/// The question about saving waits behind this one: Replace answers both, Cancel leaves it there, and a copy
/// is told from a save.
#[test]
fn a_quit_that_saves_waits_for_the_answer_about_the_file() {
    for (name, answer, closes) in [("Book.xlsx", "Cancel", false), ("Book.xlsx", "Replace", true), ("Book.csv", "Replace", false)] {
        let folder = Folder::new();
        folder.with(name);
        let stem = name.replace('.', "..");
        let mut h = drawn(app(&folder.path(&stem)));
        let ctx = h.ctx.clone();
        h.state_mut().request_quit(&ctx);
        h.run_steps(3);
        click(&mut h, "Save");
        assert!(h.state().replace.is_some() && !h.state().allow_close, "{name}");
        h.state_mut().answer_replace(answer == "Replace", &ctx);
        h.run_steps(3);
        let app = h.state();
        assert_eq!(app.allow_close, closes, "{name}, {answer}");
        assert_eq!(app.dialog.as_ref().is_some_and(|d| d.name() == "saveChanges"), !closes, "{name}, {answer}");
        let told = app.message.as_ref().is_some_and(|(_, says)| says.starts_with("Book.csv was saved, but"));
        assert_eq!(told, name == "Book.csv", "{:?}", app.message);
    }
}

#[test]
fn the_questions_are_in_every_language() {
    for says in [
        "{name} already exists. Do you want to replace it?",
        "{name} was saved, but its format does not hold the whole workbook. To keep everything, save the workbook as .xlsx.",
    ] {
        let words = [says, "Replace"];
        for language in crate::i18n::Language::ALL.into_iter().filter(|language| *language != crate::i18n::Language::En) {
            let [said, button] = words.map(|text| language.tr(text));
            assert!(said != says && said.contains("{name}") && button != "Replace", "{language:?}: {said}, {button}");
        }
    }
}

/// A new way to save that shows the dialog by itself would write over a file again.
#[test]
fn nothing_else_shows_the_save_dialog() {
    let mut others = Vec::new();
    for name in crate::system_tests::sources().iter().filter(|name| name.starts_with("crates/ui-egui/src/")) {
        if name.ends_with("/save_to.rs") || name.ends_with("/services.rs") {
            continue;
        }
        let text = crate::system_tests::source(name);
        let code = text.strip_suffix(crate::system_tests::tests_of(name, &text)).unwrap();
        let code = crate::system_tests::squeezed(code);
        for (at, word) in code.match_indices("pick_save") {
            let after = &code[at + word.len()..];
            if !after.starts_with(".is_some()") && !after.starts_with(".is_none()") {
                others.push(format!("{name}: {}", after.chars().take(60).collect::<String>()));
            }
        }
    }
    assert!(others.is_empty(), "{others:#?}");
}
