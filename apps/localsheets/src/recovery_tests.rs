use localsheets_engine::Session;
use localsheets_ui_egui::{Notice, NoticeKind, Services};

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
    let mut recovery = Recovery::new(dir.path().join("recovery"));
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
    recovery.tick(&mut app);
    assert_eq!(copies(&dir).len(), 2, "kept while they are unsaved");
    // One is saved, the other discarded.
    let kept = dir.path().join("Kept.xlsx");
    app.run("file.save", json!({"path": kept})).unwrap();
    recovery.tick(&mut app);
    assert_eq!(copies(&dir).len(), 1);
    app.session.set_active(app.session.documents().iter().position(|doc| doc.is_dirty()).unwrap());
    app.run("file.close", json!({"force": true, "document": true})).unwrap();
    recovery.close(&app);
    assert_eq!(copies(&dir).len(), 0);
}

/// Shutting down was called off, with no copies from time to time: this app's copies go, those of another one and those it opened with stay.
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
    (first.ui.recovery_copies, second.ui.recovery_copies) = (false, false);
    set(&mut second, "A1", "second");
    set(&mut first, "A2", "more");
    first.run("file.new", json!({})).unwrap();
    set(&mut first, "A1", "new");
    first_recovery.session_ending(&first, soon());
    second_recovery.session_ending(&second, soon());
    assert_eq!(copies(&dir).len(), 3);
    second_recovery.session_goes_on(&second);
    assert_eq!(copies(&dir).len(), 2, "only the second one's");
    first_recovery.session_goes_on(&first);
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
    let (mut app, mut recovery) = started(&dir);
    assert!(app.session.documents().iter().all(|doc| !doc.is_dirty()));
    recovery.tick(&mut app);
    recovery.session_goes_on(&app);
    recovery.close(&app);
    assert_eq!(copies(&dir).len(), 4);
    assert!(root.join("c").join("book.xlsx").exists());
    let said = app.message.take().expect("the person is told").1;
    // The title and the workbook, or what is known of them.
    let mut lines: Vec<_> = said.lines().skip(1).map(str::to_owned).collect();
    lines.sort();
    let mut told = [root.join("a"), root.join("b"), root.join("c").join("book.xlsx")].map(|path| path.to_string_lossy().into_owned());
    told[2].insert_str(0, "C: ");
    told.sort();
    assert_eq!(lines, told);
    recovery.tick(&mut app);
    assert!(app.message.is_none(), "once in each start");
}

/// Another message on the screen first: this one waits for it.
#[test]
fn what_was_not_opened_is_told_after_the_message_on_the_screen() {
    let dir = Folder::new("recovery-told-later");
    let copy = dir.path().join("recovery").join("a");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join(RECORD), "{").unwrap();
    let (mut app, mut recovery) = started(&dir);
    app.message = Some(("Local Sheets".into(), "No such file".into()));
    recovery.tick(&mut app);
    assert_eq!(app.message.take().unwrap().1, "No such file");
    recovery.tick(&mut app);
    assert!(app.message.unwrap().1.contains(&*copy.to_string_lossy()));
}

/// Leaves the copy of a workbook called `title` with `input` in A1, as the end of the session does.
fn leave_a_copy(dir: &Folder, title: &str, input: &str) {
    let mut app = SheetApp::new(Session::new(), Services::default());
    app.session.new_workbook();
    app.follow_active_window();
    app.session.active_mut().unwrap().title = title.into();
    set(&mut app, "A1", input);
    assert_eq!(Recovery::new(dir.path().join("recovery")).session_ending(&app, soon()), 0);
}

fn reopened(app: &SheetApp) -> Vec<String> {
    app.session.documents().iter().filter(|doc| doc.is_dirty()).map(|doc| doc.title.clone()).collect()
}

/// The first frames that draw it end the app: twice in a row, and the next start goes without it.
#[test]
fn a_copy_that_ends_the_app_is_not_opened_at_every_start() {
    let dir = Folder::new("recovery-crash");
    leave_a_copy(&dir, "Bad", "1");
    for start in 1..=2 {
        let (mut app, mut recovery) = started(&dir);
        assert_eq!(reopened(&app), ["Bad"], "start {start}");
        assert!(recovery.tick(&mut app), "the frames come by themselves");
        assert!(app.message.is_none());
        // The process ends here.
    }
    for _ in 0..2 {
        let (mut app, mut recovery) = started(&dir);
        assert!(reopened(&app).is_empty());
        assert!(!recovery.tick(&mut app));
        assert!(app.message.unwrap().1.contains(&*copies(&dir)[0].to_string_lossy()));
    }
    assert!(copies(&dir)[0].join("book.xlsx").exists());
}

/// A start whose frames are drawn until nothing more of the copies comes, or until one of `bad` is drawn,
/// which ends the process: `None`.
fn drawn(dir: &Folder, bad: &[&str]) -> Option<(SheetApp, Recovery)> {
    let (mut app, mut recovery) = started(dir);
    for _ in 0..500 {
        let more = recovery.tick(&mut app);
        if reopened(&app).iter().any(|title| bad.contains(&title.as_str())) {
            return None;
        }
        if !more {
            return Some((app, recovery));
        }
    }
    panic!("the frames never end");
}

/// The bad copies are found one by one, and the good ones are never left behind with them.
#[test]
fn a_copy_that_ends_the_app_when_drawn_does_not_take_the_good_ones() {
    for (all, bad) in [
        (&["Bad", "B", "C"][..], &["Bad"][..]),
        (&["A", "Bad", "C"], &["Bad"]),
        (&["A", "B", "Bad"], &["Bad"]),
        (&["Bad", "B", "Worse", "D"], &["Bad", "Worse"]),
    ] {
        let dir = Folder::new("recovery-crash-many");
        for title in all {
            leave_a_copy(&dir, title, title);
        }
        for crash in 0..=bad.len() {
            assert!(drawn(&dir, bad).is_none(), "{all:?}, start {crash}");
        }
        for _ in 0..2 {
            let (mut app, _recovery) = drawn(&dir, bad).expect("a start without the bad ones");
            let mut titles = reopened(&app);
            titles.sort();
            let good: Vec<_> = all.iter().filter(|title| !bad.contains(title)).collect();
            assert_eq!(titles.iter().collect::<Vec<_>>(), good, "{all:?}");
            assert_eq!(app.session.documents().len(), good.len(), "no blank workbook beside them");
            let said = app.message.take().expect("the person is told").1;
            assert_eq!(said.lines().count(), 1 + bad.len(), "{said}");
            assert!(bad.iter().all(|title| said.contains(&format!("\n{title}: "))), "{said}");
            assert_eq!(copies(&dir).len(), all.len());
        }
    }
}

/// One of the suspects can't be read any more: the ones after it are still watched, one at a time.
#[test]
fn a_suspect_that_cannot_be_opened_does_not_hide_the_next() {
    let dir = Folder::new("recovery-suspects");
    for title in ["A", "Broken", "Bad"] {
        leave_a_copy(&dir, title, title);
    }
    assert!(drawn(&dir, &["Bad"]).is_none());
    for copy in copies(&dir) {
        if Record::read(&copy).unwrap().title == "Broken" {
            std::fs::write(copy.join("book.xlsx"), "not a workbook").unwrap();
        }
    }
    assert!(drawn(&dir, &["Bad"]).is_none());
    let (mut app, _recovery) = drawn(&dir, &["Bad"]).expect("only the good one");
    assert_eq!(reopened(&app), ["A"]);
    let said = app.message.take().unwrap().1;
    assert!(said.contains("\nBad: ") && said.contains("\nBroken: "), "{said}");
}

/// A computer turned off in the first frames counts once, and a start that goes well forgets it. One that
/// finds no graphics draws no frame, and says nothing about the copies.
#[test]
fn a_good_copy_survives_starts_that_did_not_end_well() {
    let dir = Folder::new("recovery-interrupted");
    leave_a_copy(&dir, "Good", "1");
    for _ in 0..3 {
        assert_eq!(reopened(&started(&dir).0), ["Good"], "no frame");
    }
    type Way = fn(&mut SheetApp, &mut Recovery);
    let ways: [Way; 3] = [
        |app, recovery| {
            let frames = (0..100).take_while(|_| recovery.tick(app)).count();
            assert!((3..100).contains(&frames), "{frames}");
        },
        |app, recovery| {
            recovery.tick(app);
            recovery.session_ending(app, soon());
        },
        |app, recovery| {
            recovery.tick(app);
            recovery.close(app);
        },
    ];
    for (i, goes_well) in ways.into_iter().enumerate() {
        let (mut app, mut recovery) = started(&dir);
        recovery.tick(&mut app);
        assert_eq!(tries(&copies(&dir)[0]), 1);
        drop((app, recovery));
        let (mut app, mut recovery) = started(&dir);
        assert_eq!(reopened(&app), ["Good"], "after one interrupted start, {i}");
        goes_well(&mut app, &mut recovery);
        // By name: on Windows a scanner may show a file of its own here for a few milliseconds.
        let copy = &copies(&dir)[0];
        assert!(!copy.join(OPENING).exists() && copy.join("book.xlsx").exists(), "{i}: {:?}", files(copy));
    }
}

/// A panic while one is read: the others open, and this one stays and is told. What ends the process there
/// has been written down before, against that copy alone.
#[test]
fn a_copy_that_panics_does_not_take_the_start_with_it() {
    let dir = Folder::new("recovery-panic");
    for title in ["First", "Bad", "Last"] {
        leave_a_copy(&dir, title, title);
    }
    let mut app = SheetApp::new(Session::new(), Services::default());
    let mut recovery = Recovery::new(dir.path().join("recovery"));
    let bad = std::cell::RefCell::new(PathBuf::new());
    recovery.reopen_with(&mut app, |app, file, record| {
        let marked: Vec<_> = copies(&dir).into_iter().filter(|copy| tries(copy) > 0).collect();
        assert_eq!(marked, [file.parent().unwrap()], "this one alone");
        if record.title == "Bad" {
            *bad.borrow_mut() = file.parent().unwrap().to_owned();
            panic!("a panic of the test");
        }
        app.open_recovered(&file.to_string_lossy(), &record.title, None)
    });
    let mut titles = reopened(&app);
    titles.sort();
    assert_eq!(titles, ["First", "Last"]);
    assert!(copies(&dir).iter().all(|copy| tries(copy) == 0), "the start went on");
    recovery.tick(&mut app);
    let said = app.message.take().unwrap().1;
    assert_eq!(said.lines().skip(1).collect::<Vec<_>>(), [format!("Bad: {}", bad.borrow().join("book.xlsx").display())]);
    assert_eq!(copies(&dir).len(), 3);
}

/// The workbook the writer fails on keeps the copy it had, and the others get theirs.
#[test]
fn a_panic_while_one_copy_is_written_leaves_the_others() {
    let dir = Folder::new("recovery-write-panic");
    leave_a_copy(&dir, "Bad", "before");
    let (mut app, mut recovery) = started(&dir);
    set(&mut app, "A1", "after");
    for title in ["Second", "Third"] {
        app.run("file.new", json!({})).unwrap();
        app.session.active_mut().unwrap().title = title.into();
        set(&mut app, "A1", title);
    }
    recovery.fill =
        Arc::new(|dir, work| if ["Bad", "Second"].contains(&work.title.as_str()) { panic!("a panic of the test") } else { fill(dir, work) });
    assert_eq!(recovery.session_ending(&app, soon()), 2);
    assert_eq!(copies(&dir).len(), 2, "the one that was there and the third, and no folder of the second");
    // What was there is still this process's: it goes with its workbook.
    let bad = app.session.documents().iter().position(|doc| doc.title == "Bad").unwrap();
    app.session.set_active(bad);
    app.run("file.close", json!({"force": true, "document": true})).unwrap();
    recovery.tick(&mut app);
    assert_eq!(copies(&dir).len(), 1);
}

#[test]
fn copies_that_nobody_writes_are_still_known() {
    let dir = Folder::new("recovery-no-thread");
    leave_a_copy(&dir, "Book", "before");
    let (mut app, mut recovery) = started(&dir);
    set(&mut app, "A1", "after");
    recovery.write_on(app.unsaved(), |_| Err(std::io::Error::other("no thread")));
    assert!(recovery.writing.is_none());
    app.run("file.close", json!({"force": true, "document": true})).unwrap();
    recovery.tick(&mut app);
    assert!(copies(&dir).is_empty());
}

/// The app is closed right after the shutdown was called off, with a copy still being written.
#[test]
fn an_exit_waits_for_the_copy_it_has_to_delete() {
    let dir = Folder::new("recovery-exit");
    let (mut app, mut recovery) = started(&dir);
    app.ui.recovery_copies = false;
    set(&mut app, "A1", "1");
    recovery.fill = Arc::new(|dir, work| {
        std::thread::sleep(WAIT + Duration::from_millis(300));
        fill(dir, work)
    });
    assert_eq!(recovery.session_ending(&app, Instant::now()), 1);
    recovery.session_goes_on(&app);
    app.run("file.close", json!({"force": true, "document": true})).unwrap();
    recovery.close(&app);
    assert!(copies(&dir).is_empty());
}

/// Every workbook was closed while their copies were in line: the exit waits for the one being written, not for
/// the others, and none stays, new or old.
#[test]
fn an_exit_does_not_wait_for_the_copies_still_in_line() {
    let dir = Folder::new("recovery-exit-line");
    let (mut app, mut recovery) = started(&dir);
    app.run("file.new", json!({})).unwrap();
    app.run("file.new", json!({})).unwrap();
    let change = |app: &mut SheetApp, input: &str| {
        for doc in 0..3 {
            app.session.set_active(doc);
            set(app, "A1", input);
        }
    };
    change(&mut app, "1");
    assert_eq!(recovery.session_ending(&app, soon()), 0);
    assert_eq!(copies(&dir).len(), 3);
    change(&mut app, "2");
    // The first copy is not done before the exit calls the others off.
    let (called_off, begun) = (Arc::new(std::sync::OnceLock::<Arc<AtomicBool>>::new()), Arc::new(std::sync::atomic::AtomicU32::new(0)));
    let (off, count) = (called_off.clone(), begun.clone());
    recovery.fill = Arc::new(move |dir, work| {
        count.fetch_add(1, Ordering::Relaxed);
        let until = soon();
        while !off.get().is_some_and(|off| off.load(Ordering::Relaxed)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        fill(dir, work)
    });
    assert_eq!(recovery.session_ending(&app, Instant::now()), 3);
    called_off.set(recovery.called_off.clone()).unwrap();
    while !app.session.documents().is_empty() {
        app.run("file.close", json!({"force": true, "document": true})).unwrap();
    }
    recovery.close(&app);
    assert!(begun.load(Ordering::Relaxed) <= 1, "{} copies were written for nobody", begun.load(Ordering::Relaxed));
    assert!(copies(&dir).is_empty(), "{:?}", copies(&dir));
}

/// No time at all: the phase gives the system its answer, and the copy is there a moment later.
#[test]
fn a_phase_without_time_does_not_wait_and_the_next_finds_the_copy() {
    let dir = Folder::new("recovery-late");
    let (mut app, mut recovery) = started(&dir);
    app.ui.recovery_copies = false;
    set(&mut app, "A1", "1");
    // Nothing is written before the test says so.
    let (go, gate) = std::sync::mpsc::channel::<()>();
    let gate = std::sync::Mutex::new(gate);
    recovery.fill = Arc::new(move |dir, work| {
        gate.lock().unwrap().recv().map_err(|e| e.to_string())?;
        fill(dir, work)
    });
    assert_eq!(recovery.session_ending(&app, Instant::now()), 1);
    go.send(()).unwrap();
    assert_eq!(recovery.session_ending(&app, soon()), 0);
    assert_eq!(copies(&dir).len(), 1);
    // Called off while one is being written: it goes when it is done.
    set(&mut app, "A1", "2");
    assert_eq!(recovery.session_ending(&app, Instant::now()), 1);
    recovery.session_goes_on(&app);
    go.send(()).unwrap();
    recovery.wait(soon());
    assert!(copies(&dir).is_empty(), "{:?}", copies(&dir));
}

/// An app with a workbook of `rows` by ten numbers, not saved.
fn big_app(rows: u32) -> SheetApp {
    let mut book = localsheets_engine::model::Workbook::new();
    let sheet = Arc::make_mut(&mut book.sheets[0]);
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
    app
}

/// The interface does not pay for the size of the workbook. `LOCALSHEETS_RECOVERY_ROWS=50000` with
/// `--release` and `--nocapture` measures 500 thousand cells.
#[test]
fn a_big_workbook_is_written_off_the_thread_of_the_interface() {
    let rows = std::env::var("LOCALSHEETS_RECOVERY_ROWS").ok().and_then(|rows| rows.parse().ok()).unwrap_or(2_000);
    let dir = Folder::new("recovery-big");
    let mut app = big_app(rows);
    set(&mut app, "A1", "1");
    let mut recovery = Recovery::new(dir.path().join("recovery"));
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

// ── The copies from time to time ────────────────────────────────────────────────────────────────────────

const INTERVAL: Duration = Duration::from_secs(5 * 60);

/// One frame at `now`, as the app draws it.
fn frame(app: &mut SheetApp, recovery: &mut Recovery, now: Instant) -> Option<Duration> {
    recovery.tick(app);
    recovery.keep_up(app, now)
}

/// The copies being written, done, and the frame that takes them.
fn written(app: &mut SheetApp, recovery: &mut Recovery, now: Instant) -> Option<Duration> {
    recovery.wait(soon());
    assert!(recovery.writing.is_none());
    frame(app, recovery, now)
}

/// The app ends with no goodbye, five minutes and a bit after the first change: the work comes back.
#[test]
fn an_unsaved_workbook_has_a_copy_after_the_interval_and_an_idle_app_sleeps() {
    let dir = Folder::new("recovery-timed");
    let start = Instant::now();
    {
        let (mut app, mut recovery) = started(&dir);
        assert_eq!(frame(&mut app, &mut recovery, start), None, "nothing to write, nothing to wake up for");
        assert_eq!(frame(&mut app, &mut recovery, start + INTERVAL * 3), None);
        let changed = start + INTERVAL * 4;
        set(&mut app, "A1", "1");
        assert_eq!(frame(&mut app, &mut recovery, changed), Some(INTERVAL), "the frame that writes is asked for");
        assert_eq!(frame(&mut app, &mut recovery, changed + INTERVAL / 2), Some(INTERVAL / 2));
        set(&mut app, "A2", "2");
        assert_eq!(frame(&mut app, &mut recovery, changed + INTERVAL * 3 / 4), Some(INTERVAL / 4), "a later change does not put it off");
        assert!(copies(&dir).is_empty());
        assert_eq!(frame(&mut app, &mut recovery, changed + INTERVAL), Some(LOOK_AGAIN));
        assert_eq!(written(&mut app, &mut recovery, changed + INTERVAL), None, "all of it is on the disk");
        assert_eq!(copies(&dir).len(), 1);
        assert_eq!(frame(&mut app, &mut recovery, changed + INTERVAL * 9), None);
        set(&mut app, "A2", "newer");
        // The process ends here.
    }
    let (mut app, _recovery) = started(&dir);
    assert_eq!((value(&mut app, "A1"), value(&mut app, "A2")), (json!(1.0), json!(2.0)));
    assert!(app.session.active().unwrap().is_dirty());
    let said = app.notice.unwrap().text;
    assert!(said.contains("may be missing"), "the last change is not in the copy, and nothing says so: {said}");
}

/// Only what changed since is written again, over its own copy.
#[test]
fn a_copy_is_written_again_only_when_its_workbook_changed() {
    let dir = Folder::new("recovery-timed-changed");
    let (mut app, mut recovery) = started(&dir);
    let wrote = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = wrote.clone();
    recovery.fill = Arc::new(move |dir, work| {
        log.lock().unwrap().push(work.title.clone());
        fill(dir, work)
    });
    let mut now = Instant::now();
    app.session.active_mut().unwrap().title = "First".into();
    set(&mut app, "A1", "1");
    app.run("file.new", json!({})).unwrap();
    app.session.active_mut().unwrap().title = "Second".into();
    set(&mut app, "A1", "1");
    let mut round = |app: &mut SheetApp, recovery: &mut Recovery| {
        frame(app, recovery, now);
        now += INTERVAL;
        frame(app, recovery, now);
        written(app, recovery, now);
        let mut titles = std::mem::take(&mut *wrote.lock().unwrap());
        titles.sort();
        titles
    };
    assert_eq!(round(&mut app, &mut recovery), ["First", "Second"]);
    assert!(round(&mut app, &mut recovery).is_empty());
    set(&mut app, "A1", "2");
    assert_eq!(round(&mut app, &mut recovery), ["Second"]);
    assert_eq!(copies(&dir).len(), 2, "over the copy it had");
}

#[test]
fn saving_or_closing_the_workbook_deletes_its_copy() {
    let dir = Folder::new("recovery-timed-saved");
    let (mut app, mut recovery) = started(&dir);
    let start = Instant::now();
    for way in ["saved", "closed", "saved while it is written"] {
        set(&mut app, "A1", way);
        frame(&mut app, &mut recovery, start);
        frame(&mut app, &mut recovery, start + INTERVAL);
        if way != "saved while it is written" {
            written(&mut app, &mut recovery, start + INTERVAL);
            assert_eq!(copies(&dir).len(), 1, "{way}");
        }
        if way == "closed" {
            app.run("file.close", json!({"force": true, "document": true})).unwrap();
            app.run("file.new", json!({})).unwrap();
        } else {
            app.run("file.save", json!({"path": dir.path().join("Kept.xlsx")})).unwrap();
        }
        frame(&mut app, &mut recovery, start + INTERVAL);
        written(&mut app, &mut recovery, start + INTERVAL);
        assert!(copies(&dir).is_empty(), "{way}: {:?}", copies(&dir));
        recovery.since = None;
    }
}

/// The write is cut short (the disk is full, the process ends): what was there is still whole.
#[test]
fn a_copy_that_fails_leaves_the_one_before_and_is_tried_again() {
    let dir = Folder::new("recovery-timed-failed");
    let start = Instant::now();
    {
        let (mut app, mut recovery) = started(&dir);
        set(&mut app, "A1", "good");
        frame(&mut app, &mut recovery, start);
        frame(&mut app, &mut recovery, start + INTERVAL);
        written(&mut app, &mut recovery, start + INTERVAL);
        set(&mut app, "A1", "better");
        // What a write that stops halfway leaves beside the workbook.
        recovery.fill =
            Arc::new(|dir, _| std::fs::write(dir.join(".book.xlsx.1.tmp"), b"PK").map_err(|e| e.to_string()).and(Err("no space left".into())));
        assert_eq!(frame(&mut app, &mut recovery, start + INTERVAL * 2), Some(INTERVAL));
        frame(&mut app, &mut recovery, start + INTERVAL * 3);
        assert_eq!(written(&mut app, &mut recovery, start + INTERVAL * 3), Some(INTERVAL), "to be tried again");
        assert_eq!(copies(&dir).len(), 1);
    }
    let (mut app, _recovery) = started(&dir);
    assert_eq!(value(&mut app, "A1"), json!("good"));
}

/// A disk with no room: said once, with the reason, and not at every interval. A copy that is written ends it.
#[test]
fn copies_that_are_not_written_are_told_once_until_they_are() {
    let dir = Folder::new("recovery-timed-told");
    let (mut app, mut recovery) = started(&dir);
    app.session.active_mut().unwrap().title = "Full".into();
    let start = Instant::now();
    let mut at = 0u32;
    // Another change, and its copy tried: what the person was told.
    let mut round = |app: &mut SheetApp, recovery: &mut Recovery| {
        for doc in 0..app.session.documents().len() {
            app.session.set_active(doc);
            set(app, "A1", &at.to_string());
        }
        for later in [at, at + 1] {
            frame(app, recovery, start + INTERVAL * later);
        }
        written(app, recovery, start + INTERVAL * (at + 1));
        at += 2;
        app.notice.take().map(|notice| notice.text)
    };
    let writes = recovery.fill.clone();
    let fails: Fill = Arc::new(|dir: &Path, work: &Unsaved| if work.title == "Full" { Err("no space left".into()) } else { fill(dir, work) });

    // Another notice is on the screen: this one waits for it.
    recovery.fill = fails.clone();
    app.notice = Some(Notice { text: "Another".into(), kind: NoticeKind::Info, action: None });
    assert_eq!(round(&mut app, &mut recovery).as_deref(), Some("Another"));
    recovery.tick(&mut app);
    let said = app.notice.take().expect("it is told").text;
    assert!(said.contains("Save often") && said.ends_with("no space left"), "{said}");
    assert_eq!(round(&mut app, &mut recovery), None, "told already");
    // Nor when the copy of another workbook is written.
    app.run("file.new", json!({})).unwrap();
    assert_eq!(round(&mut app, &mut recovery), None);
    assert_eq!(copies(&dir).len(), 1, "the other one's");
    assert_eq!(round(&mut app, &mut recovery), None);

    recovery.fill = writes;
    assert_eq!(round(&mut app, &mut recovery), None);
    assert_eq!(copies(&dir).len(), 2);
    recovery.fill = fails;
    assert!(round(&mut app, &mut recovery).is_some(), "it fails again after it worked");
}

/// An ordinary file has the name of the folder of the copies: it stays, and the person is told.
#[test]
fn a_file_in_the_place_of_the_folder_of_the_copies_is_told_of() {
    let dir = Folder::new("recovery-a-file");
    std::fs::write(dir.path().join("recovery"), b"mine").unwrap();
    let (mut app, mut recovery) = started(&dir);
    set(&mut app, "A1", "typed");
    let start = Instant::now();
    frame(&mut app, &mut recovery, start);
    frame(&mut app, &mut recovery, start + INTERVAL);
    written(&mut app, &mut recovery, start + INTERVAL);
    let said = app.notice.take().expect("it is told").text;
    assert!(said.contains("Save often"), "{said}");
    assert_eq!(std::fs::read(dir.path().join("recovery")).unwrap(), b"mine");
    assert_eq!(recovery.session_ending(&app, soon()), 1, "and the end of the session says it has no copy");
}

/// What failed is no longer unsaved when it could be said, or the person turned the copies off.
#[test]
fn a_copy_nobody_needs_any_more_is_not_told_of() {
    for off in [false, true] {
        let dir = Folder::new("recovery-timed-not-told");
        let (mut app, mut recovery) = started(&dir);
        let start = Instant::now();
        set(&mut app, "A1", "mine");
        recovery.fill = Arc::new(|_, _| Err("no space left".into()));
        frame(&mut app, &mut recovery, start);
        frame(&mut app, &mut recovery, start + INTERVAL);
        recovery.wait(soon());
        assert!(recovery.failed.is_some());
        app.notice = Some(Notice { text: "Another".into(), kind: NoticeKind::Info, action: None });
        if off {
            app.ui.recovery_copies = false;
        } else {
            app.run("file.save", json!({"path": dir.path().join("Kept.xlsx")})).unwrap();
        }
        frame(&mut app, &mut recovery, start + INTERVAL);
        app.notice = None;
        frame(&mut app, &mut recovery, start + INTERVAL);
        assert!(app.notice.is_none(), "off: {off}: {:?}", app.notice);
    }
}

/// The file with a password: nothing of it goes to the disk, and the person is told, once.
#[test]
fn a_workbook_with_a_password_gets_no_copy_and_the_app_says_so_once() {
    let dir = Folder::new("recovery-timed-password");
    let (mut app, mut recovery) = started(&dir);
    let start = Instant::now();
    let doc = app.session.active_mut().unwrap();
    (doc.encrypted, doc.title) = (true, "Salaries.xlsx".into());
    set(&mut app, "A1", "secret");
    assert_eq!(frame(&mut app, &mut recovery, start), Some(INTERVAL));
    assert!(app.notice.is_none());
    // Another notice is on the screen: this one waits for it.
    assert!(app.tell_no_copy(&app.unsaved()[0]));
    app.notice.as_mut().unwrap().text = "Another".into();
    frame(&mut app, &mut recovery, start + INTERVAL);
    assert_eq!(app.notice.as_ref().unwrap().text, "Another");
    app.notice = None;
    frame(&mut app, &mut recovery, start + INTERVAL);
    let said = app.notice.take().expect("it is told").text;
    assert!(said.starts_with("Salaries.xlsx") && said.contains("password"), "{said}");
    set(&mut app, "A1", "more");
    for later in 2..5 {
        assert_eq!(frame(&mut app, &mut recovery, start + INTERVAL * later), None, "and never again");
    }
    assert!(app.notice.is_none() && copies(&dir).is_empty());
}

/// The option off: no copy, and the one there goes, but not one that the app opened with. The end of the
/// session writes them all the same.
#[test]
fn turned_off_there_is_no_copy_but_at_the_end_of_the_session() {
    let dir = Folder::new("recovery-timed-off");
    leave_a_copy(&dir, "Before", "1");
    let (mut app, mut recovery) = started(&dir);
    while recovery.tick(&mut app) {}
    let start = Instant::now();
    app.run("file.new", json!({})).unwrap();
    set(&mut app, "A1", "1");
    frame(&mut app, &mut recovery, start);
    frame(&mut app, &mut recovery, start + INTERVAL);
    written(&mut app, &mut recovery, start + INTERVAL);
    assert_eq!(copies(&dir).len(), 2);
    app.ui.recovery_copies = false;
    assert_eq!(frame(&mut app, &mut recovery, start + INTERVAL), None);
    assert_eq!(copies(&dir).len(), 1, "the one from before");
    set(&mut app, "A1", "2");
    assert_eq!(frame(&mut app, &mut recovery, start + INTERVAL * 9), None);
    assert_eq!(recovery.session_ending(&app, soon()), 0);
    // A frame between the two phases of the end.
    assert_eq!(frame(&mut app, &mut recovery, start + INTERVAL * 9), None);
    assert_eq!(copies(&dir).len(), 2);
}

/// With the copies kept from time to time, a shutdown that was called off deletes none.
#[test]
fn a_session_that_goes_on_keeps_the_copies_it_would_have_anyway() {
    let dir = Folder::new("recovery-timed-cancelled");
    let (mut app, mut recovery) = started(&dir);
    set(&mut app, "A1", "1");
    assert_eq!(recovery.session_ending(&app, soon()), 0);
    recovery.session_goes_on(&app);
    assert_eq!(frame(&mut app, &mut recovery, Instant::now()), None);
    assert_eq!(copies(&dir).len(), 1);
}

/// A copy that was just opened is on the disk already.
#[test]
fn what_was_recovered_is_not_written_again_until_it_changes() {
    let dir = Folder::new("recovery-timed-reopened");
    leave_a_copy(&dir, "Before", "1");
    let (mut app, mut recovery) = started(&dir);
    while recovery.tick(&mut app) {}
    let start = Instant::now();
    assert_eq!(frame(&mut app, &mut recovery, start), None);
    set(&mut app, "A2", "2");
    assert_eq!(frame(&mut app, &mut recovery, start), Some(INTERVAL));
}

/// What the copies cost the thread of the interface, with `LOCALSHEETS_RECOVERY_ROWS=50000`, `--release` and
/// `--nocapture`: a frame that writes, one after it, and an edit while the copy holds the workbook.
#[test]
fn a_frame_that_writes_a_big_workbook_does_not_wait_for_it() {
    let rows = std::env::var("LOCALSHEETS_RECOVERY_ROWS").ok().and_then(|rows| rows.parse().ok()).unwrap_or(2_000);
    let dir = Folder::new("recovery-timed-big");
    let mut app = big_app(rows);
    let mut recovery = Recovery::new(dir.path().join("recovery"));
    // The disk answers only after the frame: one that waited for it would never end in time.
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let wait = std::sync::Mutex::new(wait);
    recovery.fill = Arc::new(move |dir, work| {
        wait.lock().unwrap().recv_timeout(TIME).map_err(|e| e.to_string())?;
        fill(dir, work)
    });
    let edit = |app: &mut SheetApp, input: &str| {
        let at = Instant::now();
        set(app, "A1", input);
        at.elapsed()
    };
    let (first, second) = (edit(&mut app, "1"), edit(&mut app, "2"));
    let start = Instant::now();
    frame(&mut app, &mut recovery, start);
    let at = Instant::now();
    frame(&mut app, &mut recovery, start + INTERVAL);
    let writes = at.elapsed();
    go.send(()).unwrap();
    let while_written = edit(&mut app, "3");
    let at = Instant::now();
    recovery.wait(soon() + TIME);
    let took = at.elapsed();
    let at = Instant::now();
    frame(&mut app, &mut recovery, start + INTERVAL);
    let after = at.elapsed();
    let copied = edit(&mut app, "4");
    println!("the frame that writes {writes:?}, on disk {took:?} later, the next frame {after:?}");
    println!("an edit: first {first:?}, second {second:?}, while the copy is written {while_written:?}, after it {copied:?}");
    assert!(writes < Duration::from_secs(1), "{writes:?}");
    assert_eq!(copies(&dir).len(), 1);
}
