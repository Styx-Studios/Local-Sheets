use localsheets_engine::Session;
use localsheets_ui_egui::Services;

use super::*;
use crate::test_temp::Folder;

/// Long enough for a small workbook on a busy machine.
const TIME: Duration = Duration::from_secs(20);

fn soon() -> Instant {
    Instant::now() + TIME
}

/// An app that starts with the settings folder `dir`: the copies there, or a blank workbook.
fn started(dir: &Folder) -> (SheetApp, Recovery) {
    let mut app = SheetApp::new(Session::new(), Services::default());
    let mut recovery = Recovery::new(dir.path());
    recovery.reopen(&mut app);
    if app.session.documents().is_empty() {
        app.session.new_workbook();
    }
    app.follow_active_window();
    (app, recovery)
}

fn set(app: &mut SheetApp, cell: &str, input: &str) {
    app.run("cell.set", json!({"cell": cell, "input": input})).unwrap();
}

fn value(app: &mut SheetApp, cell: &str) -> Value {
    app.run("cell.get", json!({"cell": cell})).unwrap()["value"].clone()
}

fn copies(dir: &Folder) -> Vec<PathBuf> {
    std::fs::read_dir(dir.path().join("recovery")).map(|all| all.map(|e| e.unwrap().path()).collect()).unwrap_or_default()
}

fn files(copy: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(copy).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// The whole way: the session ends with work in two windows, and the next start has it, unsaved, until
/// the person closes or saves it.
#[test]
fn the_end_of_the_session_keeps_the_unsaved_workbooks_of_every_window() {
    let dir = Folder::new("recovery-round");
    let original = dir.path().join("Budget.xlsx");
    let original = original.to_str().unwrap();
    {
        let (mut app, mut recovery) = started(&dir);
        assert!(!dir.path().join("recovery").exists(), "a start makes nothing");
        set(&mut app, "A1", "1");
        app.run("file.save", json!({"path": original})).unwrap();
        set(&mut app, "A1", "2");
        app.run("file.new", json!({})).unwrap();
        app.begin_edit(Some("typed".into()), false);
        assert_eq!(recovery.session_ending(&app, soon()), 0);
        assert_eq!(copies(&dir).len(), 2);
        assert!(copies(&dir).iter().all(|copy| files(copy) == ["book.xlsx", "owner.lock", "record.json"]));
        assert_eq!(recovery.session_ending(&app, soon()), 0, "the second phase finds them there");
        assert_eq!(copies(&dir).len(), 2);
        // The process ends here: `on_exit` does not run.
    }
    let saved = localsheets_engine::io::open_bytes("Budget.xlsx", &std::fs::read(original).unwrap()).unwrap().0;
    assert_eq!(saved.sheets[0].value(localsheets_engine::core::CellRef::default()), localsheets_engine::core::Value::Number(1.0), "their file");
    let (mut app, mut recovery) = started(&dir);
    assert_eq!(app.session.documents().len(), 2, "and no blank workbook");
    assert!(app.session.documents().iter().all(|doc| doc.is_dirty() && doc.path.is_none()));
    let titles: Vec<_> = app.session.documents().iter().map(|doc| doc.title.clone()).collect();
    assert!(titles.contains(&"Budget.xlsx".to_string()), "{titles:?}");
    for (title, holds) in [("Budget.xlsx", json!(2.0)), ("Book1", json!("typed"))] {
        let at = app.session.documents().iter().position(|doc| doc.title == title).unwrap();
        app.session.set_active(at);
        assert_eq!(value(&mut app, "A1"), holds, "{title}");
    }
    recovery.tick(&app);
    assert_eq!(copies(&dir).len(), 2, "kept while they are unsaved");
    // One is saved, the other discarded.
    let kept = dir.path().join("Kept.xlsx");
    app.run("file.save", json!({"path": kept})).unwrap();
    recovery.tick(&app);
    assert_eq!(copies(&dir).len(), 1);
    app.session.set_active(app.session.documents().iter().position(|doc| doc.is_dirty()).unwrap());
    app.run("file.close", json!({"force": true, "document": true})).unwrap();
    recovery.close(&app);
    assert_eq!(copies(&dir).len(), 0);
}

/// Shutting down was called off: this app's copies go, those of another one and those it opened with stay.
#[test]
fn a_session_that_goes_on_leaves_only_the_copies_that_were_there() {
    let dir = Folder::new("recovery-cancelled");
    {
        let (mut app, mut recovery) = started(&dir);
        set(&mut app, "A1", "from before");
        recovery.session_ending(&app, soon());
    }
    let (mut first, mut first_recovery) = started(&dir);
    let (mut second, mut second_recovery) = started(&dir);
    assert_eq!(value(&mut second, "A1"), Value::Null, "the first one has it open");
    set(&mut second, "A1", "second");
    set(&mut first, "A2", "more");
    first.run("file.new", json!({})).unwrap();
    set(&mut first, "A1", "new");
    first_recovery.session_ending(&first, soon());
    second_recovery.session_ending(&second, soon());
    assert_eq!(copies(&dir).len(), 3);
    second_recovery.session_goes_on();
    assert_eq!(copies(&dir).len(), 2, "only the second one's");
    first_recovery.session_goes_on();
    assert_eq!(copies(&dir).len(), 1);
    drop((first, first_recovery));
    let (mut next, _recovery) = started(&dir);
    assert_eq!((value(&mut next, "A1"), value(&mut next, "A2")), (json!("from before"), json!("more")), "as the first one left it");
}

/// Nothing of a file with a password goes to the disk, and the rest does.
#[test]
fn a_workbook_from_a_file_with_a_password_has_no_copy() {
    let dir = Folder::new("recovery-password");
    let (mut app, mut recovery) = started(&dir);
    set(&mut app, "A1", "secret");
    app.session.active_mut().unwrap().encrypted = true;
    assert_eq!(recovery.session_ending(&app, soon()), 1);
    assert!(copies(&dir).is_empty());
    app.run("file.new", json!({})).unwrap();
    set(&mut app, "A1", "open");
    assert_eq!(recovery.session_ending(&app, soon()), 1);
    assert_eq!(copies(&dir).len(), 1);
}

/// A copy that can't be read stays for the person, and a folder that is being made is nobody's to clear.
#[test]
fn what_cannot_be_opened_stays_where_it_is() {
    let dir = Folder::new("recovery-broken");
    let root = dir.path().join("recovery");
    let broken = [("a", "{"), ("b", r#"{"file": "..\\..\\other.xlsx"}"#), ("c", r#"{"file": "book.xlsx", "title": "C"}"#)];
    for (name, record) in broken {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join(RECORD), record).unwrap();
    }
    std::fs::write(root.join("c").join("book.xlsx"), "not a workbook").unwrap();
    std::fs::create_dir_all(root.join("being made")).unwrap();
    let (app, mut recovery) = started(&dir);
    assert!(app.session.documents().iter().all(|doc| !doc.is_dirty()));
    recovery.tick(&app);
    recovery.session_goes_on();
    recovery.close(&app);
    assert_eq!(copies(&dir).len(), 4);
    assert!(root.join("c").join("book.xlsx").exists());
}

/// No time at all: the phase gives the system its answer, and the copy is there a moment later.
#[test]
fn a_phase_without_time_does_not_wait_and_the_next_finds_the_copy() {
    let dir = Folder::new("recovery-late");
    let (mut app, mut recovery) = started(&dir);
    for row in 1..400 {
        set(&mut app, &format!("A{row}"), "1");
    }
    assert_eq!(recovery.session_ending(&app, Instant::now()), 1);
    assert_eq!(recovery.session_ending(&app, soon()), 0);
    assert_eq!(copies(&dir).len(), 1);
    // Called off while one is being written: it goes when it is done.
    set(&mut app, "A1", "2");
    recovery.session_ending(&app, Instant::now());
    recovery.session_goes_on();
    recovery.wait(soon());
    assert!(copies(&dir).is_empty(), "{:?}", copies(&dir));
}

/// The interface does not pay for the size of the workbook. `LOCALSHEETS_RECOVERY_ROWS=50000` with
/// `--release` and `--nocapture` measures 500 thousand cells.
#[test]
fn a_big_workbook_is_written_off_the_thread_of_the_interface() {
    let rows = std::env::var("LOCALSHEETS_RECOVERY_ROWS").ok().and_then(|rows| rows.parse().ok()).unwrap_or(2_000);
    let dir = Folder::new("recovery-big");
    let mut book = localsheets_engine::model::Workbook::new();
    let sheet = std::sync::Arc::make_mut(&mut book.sheets[0]);
    for row in 0..rows {
        for col in 0..10 {
            let value = f64::from(row) * 1.5 + f64::from(col);
            sheet.set_value(localsheets_engine::core::CellRef { row, col }, localsheets_engine::core::Value::Number(value));
        }
    }
    let mut session = Session::new();
    session.add_document(localsheets_engine::DocState::new(book, None, "Big".into(), localsheets_engine::Trust::Local));
    let mut app = SheetApp::new(session, Services::default());
    app.follow_active_window();
    set(&mut app, "A1", "1");
    let mut recovery = Recovery::new(dir.path());
    let start = Instant::now();
    let work = app.unsaved();
    let looked = start.elapsed();
    drop(work);
    let missing = recovery.session_ending(&app, Instant::now());
    let asked = start.elapsed();
    assert!(asked < Duration::from_secs(1), "{asked:?}");
    assert_eq!(recovery.session_ending(&app, soon() + TIME), 0);
    println!("looked {looked:?}; started {asked:?} ({missing} missing); on disk {:?}", start.elapsed());
    let start = Instant::now();
    drop(recovery);
    assert!(started(&dir).0.session.active().unwrap().is_dirty());
    println!("opened again in {:?}", start.elapsed());
}
