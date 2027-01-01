//! Closing the app with something open in it: by an update, and by the question about saving.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use egui_kittest::kittest::Queryable as _;
use localsheets_engine::Session;
use serde_json::{Value as Json, json};

use super::*;
use crate::{Services, updates_ui};

/// A folder of one test, gone with it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!("localsheets-closing-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(why) = std::fs::remove_dir_all(&self.0) {
            eprintln!("left behind: {} ({why})", self.0.display());
        }
    }
}

/// An app with a workbook open, and nothing changed in it.
fn app() -> SheetApp {
    let mut session = Session::new();
    session.new_workbook();
    let mut app = SheetApp::new(session, Services::default());
    app.ui.language = crate::i18n::Language::En;
    app.follow_active_window();
    app
}

fn run(app: &mut SheetApp, command: &str, params: Json) -> Json {
    app.run(command, params).unwrap()
}

fn change(app: &mut SheetApp) {
    run(app, "cell.set", json!({"cell": "A1", "input": "12"}));
}

/// The workbook drawn, as it would be after a save.
fn saved(app: &mut SheetApp) {
    let doc = app.session.active_mut().unwrap();
    doc.saved = doc.wb.clone();
}

/// Another workbook in a window of its own, which is the one drawn from here on.
fn another_window(app: &mut SheetApp) {
    let before = app.ui_window();
    run(app, "file.new", json!({}));
    app.follow_active_window();
    assert!(before.is_some() && app.ui_window() != before);
}

/// One turn of the update card, with `answer` in the place of the real card's. Returns what the card was
/// told that holds the close of the app, and what the windows were asked.
fn held_by(app: &mut SheetApp, input: egui::RawInput, answer: Action) -> (Option<String>, Vec<egui::ViewportCommand>) {
    let ctx = egui::Context::default();
    let mut answer = Some(answer);
    let mut told = None;
    let mut output = ctx.run_ui(input, |ui| {
        if let Some(answer) = answer.take() {
            app.update_step(ui.ctx(), |_, _, held_by| {
                told = Some(held_by.map(str::to_owned));
                answer
            });
        }
    });
    // Nothing paints here.
    output.textures_delta.clear();
    // egui itself tells the window its theme in the first frame.
    let theirs = |command: &egui::ViewportCommand| matches!(command, egui::ViewportCommand::SetTheme(_));
    (told.unwrap(), output.viewport_output.into_values().flat_map(|view| view.commands).filter(|c| !theirs(c)).collect())
}

/// [`held_by`], for the tests that only ask whether the app can close.
fn update_step(app: &mut SheetApp, input: egui::RawInput, answer: Action) -> (bool, Vec<egui::ViewportCommand>) {
    let (held_by, asked) = held_by(app, input, answer);
    (held_by.is_none(), asked)
}

fn can_close(app: &mut SheetApp) -> bool {
    update_step(app, egui::RawInput::default(), Action::None).0
}

fn formula_request() -> localsheets_ai::Request {
    localsheets_ai::Request::Formula { question: "Sum".into(), cell: "A1".into(), context: String::new() }
}

// ── What an update waits for ────────────────────────────────────────────────────────────────────────────

/// Each kind of thing left open, one at a time in an app that could close.
#[test]
fn an_update_waits_for_what_a_close_would_lose() {
    type Open = fn(&mut SheetApp);
    fn typing(app: &mut SheetApp) {
        app.begin_edit(Some("12".into()), false);
        assert!(app.editor.is_some());
    }
    fn dialog(app: &mut SheetApp) {
        app.open_dialog("rowHeight", json!({}));
        assert!(app.dialog.is_some());
    }
    fn text_box(app: &mut SheetApp) {
        let id = run(app, "insert.textBox", json!({"at": "B2", "text": "One"}))["shape"].as_u64().unwrap();
        saved(app);
        assert!(app.begin_text_box_edit(u32::try_from(id).unwrap()));
    }
    fn reply(app: &mut SheetApp) {
        run(app, "review.newComment", json!({"cell": "A1", "text": "First"}));
        saved(app);
        app.grid.pane = Some("comments".into());
        let doc = app.session.active().unwrap();
        let key = (doc.uid, doc.wb.active().unwrap().uid.get(), "A1".to_string());
        app.replies.insert(key, "Typed".into());
    }
    let cases: [(&str, Open); 19] = [
        ("an unsaved workbook", change),
        ("a workbook in another window", |app| {
            change(app);
            another_window(app);
        }),
        ("a cell being typed", typing),
        ("a formula in the formula bar", |app| app.begin_edit(Some("=1+".into()), true)),
        ("a cell typed in another window", |app| {
            typing(app);
            // `file.new` would enter the cell first.
            app.session.new_workbook();
            app.follow_active_window();
            assert!(app.editor.is_none());
        }),
        ("a text box", text_box),
        ("a reply to a comment", reply),
        ("a dialog", dialog),
        ("a dialog in another window", |app| {
            dialog(app);
            another_window(app);
            assert!(app.dialog.is_none());
        }),
        ("an equation", |app| {
            app.open_dialog("equation", json!({}));
            assert!(app.dialog.is_some());
        }),
        ("a sheet being renamed", |app| app.grid.renaming_tab = Some(0)),
        ("steps of a macro", |app| {
            app.open_dialog("macroEditor", json!({"new": "Fresh"}));
            assert!(can_close(app), "an empty one that nobody touched");
            app.macros.editor.as_mut().unwrap().draft.description = "Typed".into();
        }),
        ("a macro being recorded", |app| {
            run(app, "macro.record", json!({"name": "Steps"}));
            assert!(can_close(app), "nothing recorded yet");
            change(app);
            saved(app);
        }),
        ("a question of a macro", |app| {
            let question = crate::macro_ui::Question {
                doc: 0,
                title: String::new(),
                text: String::new(),
                command: String::new(),
                params: Json::Null,
                choices: vec![],
            };
            app.macros.question = Some(question);
        }),
        ("the connections of the assistant", |app| app.ai.settings_open = true),
        ("what the assistant should write", |app| {
            app.ai.dialog =
                Some(crate::ai::Dialog::Generate { topic: "Costs".into(), rows: 3, preset: localsheets_ai::Preset::default(), error: None });
        }),
        ("an answer of the assistant", |app| std::mem::forget(app.ai.chat_by_hand())),
        ("a formula of the assistant", |app| std::mem::forget(app.ai.action_by_hand(formula_request()))),
        ("a print job", |app| {
            app.printing.printers = vec![crate::printing::Printer { name: "Test".into(), label: String::new(), default: true }];
            app.services.print_native = Some(Box::new(|_, _| {
                let (answer, rx) = std::sync::mpsc::channel();
                std::mem::forget(answer);
                rx
            }));
            change(app);
            saved(app);
            run(app, "ui.printSettings", json!({"printer": "Test"}));
            run(app, "ui.printSubmit", json!({"sheets": "active"}));
            assert!(app.printing.busy());
        }),
    ];
    let missed: Vec<_> = cases
        .iter()
        .filter(|(what, open)| {
            let mut app = app();
            assert!(can_close(&mut app), "{what}: before");
            open(&mut app);
            can_close(&mut app)
        })
        .map(|(what, _)| what)
        .collect();
    assert!(missed.is_empty(), "closes over {missed:?}");
}

const SENTENCES: [&str; 5] = [
    "Answer or close the open dialog first; the update restarts the app.",
    "Save or cancel the macro you are recording or editing first; the update restarts the app.",
    "Finish or cancel what you are drawing or typing first; the update restarts the app.",
    "Save or close your workbooks first; the update restarts the app.",
    "Wait for the work in progress to finish first; the update restarts the app.",
];

/// The card says what to do about what holds the update: "your open work" sent people to look for a
/// workbook to save. With more than one thing, the one on top: a dialog can only be left first.
#[test]
fn the_card_says_what_holds_the_update() {
    let says = |open: fn(&mut SheetApp)| {
        let mut app = app();
        open(&mut app);
        held_by(&mut app, egui::RawInput::default(), Action::None).0.unwrap()
    };
    let [dialog, recording, typing, unsaved, working] = SENTENCES;
    assert_eq!(says(|app| app.open_dialog("rowHeight", json!({}))), dialog);
    assert_eq!(says(|app| app.begin_edit(Some("12".into()), false)), typing);
    assert_eq!(says(change), unsaved);
    assert_eq!(says(|app| std::mem::forget(app.ai.chat_by_hand())), working);
    let recorded = |app: &mut SheetApp| {
        run(app, "macro.record", json!({"name": "Steps"}));
        change(app);
    };
    assert_eq!(says(recorded), recording, "the workbook is not saved either, but saving it leaves the macro");
    let both = |app: &mut SheetApp| {
        change(app);
        app.begin_edit(Some("12".into()), false);
    };
    assert_eq!(says(both), typing);
    let three = |app: &mut SheetApp| {
        change(app);
        app.grid.renaming_tab = Some(0);
        app.open_dialog("rowHeight", json!({}));
    };
    assert_eq!(says(three), dialog);
}

#[test]
fn what_holds_the_update_is_said_in_every_language() {
    for language in crate::i18n::Language::ALL.into_iter().filter(|language| *language != crate::i18n::Language::En) {
        for sentence in SENTENCES {
            assert_ne!(language.tr(sentence), sentence, "{language:?}");
        }
    }
    let mut app = app();
    change(&mut app);
    app.ui.language = crate::i18n::Language::PtBr;
    let says = held_by(&mut app, egui::RawInput::default(), Action::None).0.unwrap();
    assert_eq!(says, "Salve ou feche suas pastas de trabalho primeiro; a atualização reinicia o app.");
}

/// The dialogs that hold an update. A new one goes here or into `ONLY_SHOW`.
const ASK: [&str; 61] = [
    "advancedFilter",
    "allowEditRanges",
    "analysisToolPak",
    "arrangeAll",
    "cfQuick",
    "chartTitle",
    "columnWidth",
    "comment",
    "dataValidation",
    "defaultWidth",
    "defineName",
    "deleteCells",
    "equation",
    "find",
    "forecastSheet",
    "formatCells",
    "goTo",
    "goToSpecial",
    "goalSeek",
    "headerFooter",
    "insertCells",
    "insertFunction",
    "insertLink",
    "insertPaste",
    "insertPicture",
    "macroEditor",
    "manageRules",
    "moveSheet",
    "nameManager",
    "openLink",
    "openPassword",
    "outlineSettings",
    "pageSetup",
    "pasteName",
    "pasteSpecial",
    "pickList",
    "pivotCalculatedField",
    "protectSheet",
    "protectWorkbook",
    "recommendedCharts",
    "recordMacro",
    "removeDuplicates",
    "renameSheet",
    "rowHeight",
    "saveChanges",
    "saveCopy",
    "selectData",
    "series",
    "solver",
    "solverResults",
    "sort",
    "sparkline",
    "spelling",
    "subtotal",
    "tableResize",
    "textToColumns",
    "unhideSheet",
    "unprotectSheet",
    "unprotectWorkbook",
    // By a name that says nothing: it holds.
    "",
    "not known yet",
];

/// Every dialog the app can open is on one side or the other.
#[test]
fn every_dialog_is_one_that_shows_or_one_that_holds() {
    let text = crate::system_tests::source("crates/ui-egui/src/dialogs.rs");
    let from = text.find("let d = match name {").unwrap();
    let body = &text[from..];
    let body = &body[..body.find("\n        };").unwrap()];
    let mut opened = BTreeSet::new();
    for line in body.lines().filter(|line| line.starts_with("            \"")) {
        let Some((names, _)) = line.split_once(" =>") else { continue };
        opened.extend(names.split('|').map(|name| name.trim().trim_matches('"').to_string()));
    }
    assert!(opened.len() > 60, "{opened:?}");
    let known: BTreeSet<_> = ASK.iter().chain(&ONLY_SHOW).map(|name| (*name).to_string()).collect();
    // The task panes, which open by the same way and are no dialogs.
    let panes = ["comments", "formatChart", "selectionPane", "watch"].map(str::to_string);
    let unknown: Vec<_> = opened.difference(&known).filter(|name| !panes.contains(name)).collect();
    assert!(unknown.is_empty(), "neither here nor in ONLY_SHOW: {unknown:?}");
    let gone: Vec<_> = known.difference(&opened).filter(|name| !["", "not known yet"].contains(&name.as_str())).collect();
    assert!(gone.is_empty(), "no longer opened: {gone:?}");
}

/// The rule itself, with the dialogs that a new workbook opens.
#[test]
fn an_update_waits_for_a_dialog_with_something_in_it() {
    let mut app = app();
    for (names, waits) in [(&ASK[..], true), (&ONLY_SHOW[..], false)] {
        for name in names.iter().filter(|name| **name != "macroEditor") {
            app.dialog = Dialog::open(&mut app, name, json!({}));
            if app.dialog.as_ref().is_some_and(|d| d.name == *name) {
                assert_eq!(!can_close(&mut app), waits, "{name}");
            }
        }
    }
    // One that only shows, over one that holds, which comes back when it closes.
    app.dialog = Dialog::open(&mut app, "about", json!({}));
    assert!(can_close(&mut app));
    let below = Dialog::open(&mut app, "sort", json!({}));
    app.dialog.as_mut().unwrap().open_from_for_test(below);
    assert!(!can_close(&mut app));
}

/// A server that never answers does not hold updates for good; an answer that still arrives does,
/// however long.
#[test]
fn work_that_stopped_moving_holds_an_update_for_a_while_only() {
    let mut app = app();
    let ctx = egui::Context::default();
    let minutes = |n: u32| f64::from(n) * 60_000.0;
    let answer = app.ai.chat_by_hand();
    assert!(app.open_work(&ctx, 0.0).is_some() && app.open_work(&ctx, minutes(9)).is_some());
    answer(Some("One more sentence."));
    app.ai.tick(&mut app.session);
    assert!(app.open_work(&ctx, minutes(12)).is_some() && app.open_work(&ctx, minutes(21)).is_some(), "it moved at 12");
    assert!(app.open_work(&ctx, minutes(23)).is_none(), "nothing new in 11 minutes");
    answer(None);
    app.ai.tick(&mut app.session);
    assert!(app.open_work(&ctx, minutes(24)).is_none());
    // The next piece of work starts anew.
    let action = app.ai.action_by_hand(formula_request());
    assert!(app.open_work(&ctx, minutes(25)).is_some() && app.open_work(&ctx, minutes(36)).is_none());
    action("{");
    app.ai.tick(&mut app.session);
    assert!(app.open_work(&ctx, minutes(37)).is_some());
}

#[test]
fn an_update_waits_for_a_drag_only_while_the_button_is_down() {
    let mut app = app();
    let pos = egui::pos2(10.0, 10.0);
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let input = |events| egui::RawInput { events, ..Default::default() };
    assert!(!update_step(&mut app, input(vec![egui::Event::PointerMoved(pos), button(true)]), Action::None).0);
    assert!(update_step(&mut app, input(vec![egui::Event::PointerMoved(pos), button(true), button(false)]), Action::None).0);
}

/// A reply whose comment is gone, or whose pane is closed, is nowhere for the person to send: it does
/// not hold an update out of sight.
#[test]
fn a_reply_holds_an_update_while_it_can_be_seen() {
    let mut app = app();
    run(&mut app, "review.newComment", json!({"cell": "A1", "text": "First"}));
    saved(&mut app);
    let doc = app.session.active().unwrap();
    let key = |cell: &str| (doc.uid, doc.wb.active().unwrap().uid.get(), cell.to_string());
    let (here, gone) = (key("A1"), key("B7"));
    app.grid.pane = Some("comments".into());
    app.replies.insert(gone, "Typed".into());
    assert!(can_close(&mut app));
    app.replies.insert(here, "Typed".into());
    assert!(!can_close(&mut app));
    app.grid.pane = None;
    app.session.comments_pane = false;
    assert!(can_close(&mut app));
}

// ── The close itself ────────────────────────────────────────────────────────────────────────────────────

/// The card closed the window it was drawn in: with another one open, the app stayed, and the update
/// waited for it for good.
#[test]
fn the_close_of_an_update_ends_the_app_with_every_window() {
    let mut app = app();
    app.native_windows = true;
    another_window(&mut app);
    let link = "https://example.invalid/";
    assert_eq!(update_step(&mut app, egui::RawInput::default(), Action::OpenUrl(link.into())), (true, vec![]));
    assert!(!app.allow_close);
    let (told, asked) = update_step(&mut app, egui::RawInput::default(), Action::Close);
    assert!(told && app.allow_close, "every window goes");
    assert_eq!(asked, [egui::ViewportCommand::Close], "the first window alone, which ends the app");
}

/// The workbook changed between the card's answer and the close: the question of every close comes up,
/// nothing is lost.
#[test]
fn the_close_of_an_update_still_asks_about_an_unsaved_workbook() {
    let mut app = app();
    change(&mut app);
    assert_eq!(update_step(&mut app, egui::RawInput::default(), Action::Close), (false, vec![]));
    assert!(!app.allow_close && app.dialog.as_ref().is_some_and(|d| d.name == "saveChanges"));
}

fn a_release() -> craft_update::Release {
    // No file of it is for any system: not even an app that forgets to refuse gets to the network or to a
    // file.
    let nothing = craft_update::Asset { name: "nothing.txt".into(), size: 0, url: String::new(), sha256: None };
    craft_update::Release {
        tag: "v99.0.0".into(),
        version: None,
        name: "Local Sheets v99.0.0".into(),
        published_at: None,
        html_url: "https://example.invalid/v99.0.0".into(),
        notes: String::new(),
        prerelease: false,
        assets: vec![nothing],
    }
}

fn harness(app: SheetApp) -> egui_kittest::Harness<'static, SheetApp> {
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

/// The real card, as each frame shows it: over an unsaved workbook, UPDATE AND RESTART is refused and
/// nothing is installed.
///
/// A program run by cargo is offered only the download, unless a variable says otherwise, and a debug
/// build alone reads it: the test runs itself again with that variable.
#[cfg(debug_assertions)]
#[test]
fn the_update_card_of_the_frame_refuses_over_an_unsaved_workbook() {
    const NAME: &str = "closing::tests::the_update_card_of_the_frame_refuses_over_an_unsaved_workbook";
    if std::env::var_os(craft_update::self_update::DEV_VAR).is_none() {
        let mut again = std::process::Command::new(std::env::current_exe().unwrap());
        again.args(["--exact", NAME, "--nocapture"]).env(craft_update::self_update::DEV_VAR, "1").env_remove("CRAFT_UPDATE_TEST_DIR");
        let again = again.output().unwrap();
        let said = String::from_utf8_lossy(&again.stdout);
        assert!(again.status.success() && said.contains("1 passed"), "{said}\n{}", String::from_utf8_lossy(&again.stderr));
        return;
    }
    let folder = Folder::new();
    let mut app = app();
    change(&mut app);
    app.updates_rt.updater = updates_ui::updater_in(&folder.0);
    let mut h = harness(app);
    h.state_mut().updates_rt.updater.offer(a_release());
    h.run_steps(3);
    h.get_by_label("UPDATE AND RESTART").click();
    h.run_steps(3);
    h.get_by_label_contains("Save or close your workbooks first");
    assert!(h.state().session.documents().iter().any(localsheets_engine::DocState::is_dirty) && !h.state().allow_close);
}

/// What is typed while the card is open goes to no cell behind it.
#[test]
fn the_grid_takes_no_key_under_the_update_card() {
    let mut h = harness(app());
    h.state_mut().updates_rt.updater.offer(a_release());
    h.run_steps(3);
    h.input_mut().events.push(egui::Event::Text("x".into()));
    h.run_steps(2);
    let app = h.state();
    assert!(app.editor.is_none() && !app.session.active().unwrap().is_dirty() && app.updates_rt.updater.prompt_open());
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
}

/// Everything being typed waits behind the card as it was, and goes on where it was when the card
/// leaves: a cell, the formula bar, code, a text box, the name of a sheet, a header.
#[test]
fn what_is_being_typed_waits_behind_the_update_card() {
    type Case = (&'static str, fn(&mut SheetApp), fn(&SheetApp) -> Option<&str>);
    fn cell(app: &SheetApp) -> Option<&str> {
        app.editor.as_ref().map(|ed| ed.text.as_str())
    }
    let cases: [Case; 6] = [
        ("a cell", |app| app.begin_edit(Some("One".into()), false), cell),
        ("the formula bar", |app| app.begin_edit(Some("One".into()), true), cell),
        (
            "code",
            |app| {
                app.begin_edit(Some("One".into()), true);
                app.toggle_python_mode();
            },
            cell,
        ),
        (
            "a text box",
            |app| {
                let id = run(app, "insert.textBox", json!({"at": "B2", "text": "One"}))["shape"].as_u64().unwrap();
                saved(app);
                assert!(app.begin_text_box_edit(u32::try_from(id).unwrap()));
            },
            |app| app.text_box_editor.as_ref().map(|ed| ed.text.as_str()),
        ),
        (
            "the name of a sheet",
            |app| {
                app.grid.renaming_tab = Some(0);
                app.grid.rename_text = "One".into();
            },
            |app| app.grid.renaming_tab.map(|_| app.grid.rename_text.as_str()),
        ),
        (
            "a header",
            |app| {
                crate::paper_view::start_editing(app);
                saved(app);
            },
            |app| app.grid.hf_edit.as_ref().map(|e| e.texts[1].as_str()),
        ),
    ];
    let mut wrong = Vec::new();
    for (what, open, text) in cases {
        let mut h = harness(app());
        open(h.state_mut());
        h.run_steps(4);
        h.input_mut().events.push(egui::Event::Text("a".into()));
        h.run_steps(2);
        let before = text(h.state()).unwrap_or_else(|| panic!("{what}: nothing is open")).to_owned();
        assert!(before.contains('a'), "{what}: {before}");
        h.state_mut().updates_rt.updater.offer_without_a_pause(a_release());
        h.run_steps(3);
        // Tab last: it walks the card, whose buttons Enter would press.
        for event in [egui::Event::Text("b".into()), key(egui::Key::Enter), key(egui::Key::Tab)] {
            h.input_mut().events.push(event);
            h.run_steps(2);
        }
        assert!(h.state().updates_rt.updater.prompt_open(), "{what}: the card is gone");
        let behind = text(h.state()).map(str::to_owned);
        h.input_mut().events.push(key(egui::Key::Escape));
        h.run_steps(4);
        let left = !h.state().updates_rt.updater.prompt_open();
        h.input_mut().events.push(egui::Event::Text("c".into()));
        h.run_steps(2);
        let after = text(h.state()).map(str::to_owned);
        let goes_on = after.as_ref().is_some_and(|after| after.contains('c') && after.replacen('c', "", 1) == before);
        if !left || behind.as_ref() != Some(&before) || !goes_on || h.state().session.active().unwrap().is_dirty() {
            wrong.push(format!("{what}: {before:?}, {behind:?} behind the card, {after:?} after it (gone: {left})"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A header left open behind Find does not take the keyboard when a message over Find closes, and has it
/// again when Find does. Escape on the message closes the message alone.
#[test]
fn a_header_behind_a_dialog_leaves_it_the_keyboard() {
    let mut h = harness(app());
    crate::paper_view::start_editing(h.state_mut());
    h.run_steps(4);
    let header = |app: &SheetApp| app.grid.hf_edit.as_ref().map(|e| e.texts[1].clone());
    let mut wrong = Vec::new();
    h.input_mut().events.push(egui::Event::Text("a".into()));
    h.run_steps(2);
    assert_eq!(header(h.state()).as_deref(), Some("a"));
    for close in [egui::Key::Enter, egui::Key::Escape] {
        h.state_mut().open_dialog("find", json!({}));
        h.run_steps(3);
        h.state_mut().dialog.as_mut().unwrap().values.insert("what".into(), json!("zzz"));
        h.run_steps(1);
        h.get_by_label("Find Next").click();
        h.run_steps(2);
        assert!(h.state().message.is_some(), "nothing found");
        h.input_mut().events.push(key(close));
        h.run_steps(4);
        assert!(h.state().message.is_none());
        h.input_mut().events.push(egui::Event::Text("b".into()));
        h.run_steps(2);
        if header(h.state()).as_deref() != Some("a") || h.state().dialog.is_none() {
            wrong.push(format!("{close:?}: header {:?}, dialog {}", header(h.state()), h.state().dialog.is_some()));
        }
        h.state_mut().dialog = None;
        h.run_steps(4);
    }
    h.input_mut().events.push(egui::Event::Text("c".into()));
    h.run_steps(2);
    if header(h.state()).as_deref() != Some("ac") {
        wrong.push(format!("after Find: {:?}", header(h.state())));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Enter on the card is the card's: the dialog behind is not confirmed with it.
#[test]
fn a_dialog_is_not_confirmed_by_enter_on_the_update_card() {
    let mut wrong = Vec::new();
    for name in ["rowHeight", "find", "pasteSpecial", "commandSearch"] {
        for card in [false, true] {
            let mut h = harness(app());
            run(h.state_mut(), "cell.set", json!({"cell": "C3", "input": "12"}));
            run(h.state_mut(), "edit.copy", json!({}));
            saved(h.state_mut());
            h.state_mut().open_dialog(name, json!({}));
            h.run_steps(3);
            if name == "find" {
                h.state_mut().dialog.as_mut().unwrap().values.insert("what".into(), json!("12"));
            }
            if card {
                h.state_mut().updates_rt.updater.offer(a_release());
                h.run_steps(3);
            }
            let state = |app: &SheetApp| {
                let doc = app.session.active().unwrap();
                (app.dialog.as_ref().map(|d| d.name.clone()), doc.selection.active, doc.is_dirty(), app.message.is_some())
            };
            let before = state(h.state());
            assert_eq!(before.0.as_deref(), Some(name));
            h.input_mut().events.push(key(egui::Key::Enter));
            h.run_steps(2);
            // Without the card Enter does something, or this shows nothing.
            if (state(h.state()) == before) != card {
                wrong.push(format!("{name}, card {card}: {:?}", state(h.state())));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn alt_shows_no_key_tips_behind_the_update_card() {
    for card in [false, true] {
        let mut h = harness(app());
        if card {
            h.state_mut().updates_rt.updater.offer(a_release());
            h.run_steps(3);
        }
        for pressed in [true, false] {
            let alt = egui::Event::Key { key: egui::Key::AltLeft, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
            h.input_mut().events.push(alt);
            h.run_steps(1);
        }
        h.run_steps(1);
        assert_eq!(h.state().keytips.prefix().is_none(), card, "card {card}");
    }
}

/// A field with the keyboard and nothing typed in it holds nothing once the card is there: the person
/// would click the card's button again and again, with nothing to close.
#[test]
fn a_field_left_with_the_keyboard_does_not_hold_the_card() {
    let mut app = app();
    run(&mut app, "review.newComment", json!({"cell": "A1", "text": "First"}));
    saved(&mut app);
    app.grid.pane = Some("comments".into());
    let mut h = harness(app);
    let send = h.get_by_label("Send").rect();
    let field = egui::pos2(send.left() - 30.0, send.center().y);
    for pressed in [true, false] {
        let button = egui::Event::PointerButton { pos: field, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        h.input_mut().events.extend([egui::Event::PointerMoved(field), button]);
        h.run_steps(1);
    }
    h.run_steps(2);
    assert!(h.ctx.text_edit_focused(), "the reply has the keyboard");
    h.state_mut().updates_rt.updater.offer_without_a_pause(a_release());
    h.run_steps(3);
    let ctx = h.ctx.clone();
    assert!(h.state_mut().open_work(&ctx, 0.0).is_none());
}

/// The offer is drawn over everything: it goes before the app asks whether to save, whichever way it is
/// closed.
#[test]
fn the_offer_of_an_update_leaves_before_the_question_about_saving() {
    type Way = (&'static str, fn(&mut SheetApp, &egui::Context));
    let ways: [Way; 3] = [
        ("Close", |app, _| {
            app.run("file.close", json!({})).ok();
        }),
        ("Exit", |app, ctx| app.request_quit(ctx)),
        ("Exit, with the workbook in another window", |app, ctx| {
            another_window(app);
            app.updates_rt.updater.offer(a_release());
            app.request_quit(ctx);
        }),
    ];
    for (way, close) in ways {
        let mut app = app();
        change(&mut app);
        app.updates_rt.updater.offer(a_release());
        assert!(app.updates_rt.updater.prompt_open());
        close(&mut app, &egui::Context::default());
        assert!(app.dialog.as_ref().is_some_and(|d| d.name == "saveChanges"), "{way}: nothing asked");
        assert!(!app.updates_rt.updater.prompt_open(), "{way}: the offer covers the question");
    }
}

/// Every question about saving is asked through the one way that puts the offer away.
#[test]
fn nothing_else_opens_the_question_about_saving() {
    let mut asking = Vec::new();
    for name in crate::system_tests::sources().iter().filter(|name| name.starts_with("crates/ui-egui/src/")) {
        let text = crate::system_tests::source(name);
        let code = text.strip_suffix(crate::system_tests::tests_of(name, &text)).unwrap();
        let code = crate::system_tests::squeezed(code);
        for (at, _) in code.match_indices("Dialog::open(") {
            asking.push(format!("{name}: {}", code[at..].chars().take(60).collect::<String>()));
        }
    }
    assert!(matches!(&asking[..], [one] if one.contains("Dialog::open(self,other,params)")), "not by `open_dialog`: {asking:#?}");
}

// ── What a close asked by the person does with it ───────────────────────────────────────────────────────

/// Something done to the app, with its name in what a test says.
type Act = (&'static str, fn(&mut SheetApp));

/// The ways the person closes: the workbook (`Ctrl+W`, File ▸ Close, the button of its window) and the app.
const CLOSES: [Act; 3] = [
    ("the workbook", |app| app.run_or_alert("file.close", json!({}))),
    ("its window", |app| {
        let window = app.session.active_window();
        app.run_or_alert("window.close", json!({"window": window}));
    }),
    ("the app", |app| app.request_quit(&egui::Context::default())),
];

fn asks_to_save(app: &SheetApp) -> bool {
    app.dialog.as_ref().is_some_and(|d| d.name == "saveChanges")
}

fn header_typed(app: &mut SheetApp) {
    crate::paper_view::start_editing(app);
    // The page is found, and the editor opened, as the sheet is drawn.
    let ctx = egui::Context::default();
    for _ in 0..4 {
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 900.0)));
        let mut output = ctx.run_ui(egui::RawInput { screen_rect, ..Default::default() }, |ui| {
            app.logic(ui.ctx());
            app.ui(ui);
        });
        output.textures_delta.clear();
    }
    saved(app);
    app.grid.hf_edit.as_mut().unwrap().texts[1] = "Typed".into();
}

fn sheet_name_typed(app: &mut SheetApp) {
    app.grid.renaming_tab = Some(0);
    app.grid.rename_text = "Typed".into();
}

/// A header and the name of a sheet were in no workbook yet, so a close with nothing else to save lost them
/// without a word.
#[test]
fn what_is_typed_over_the_sheet_is_part_of_what_a_close_asks_about() {
    type Kept = fn(&SheetApp) -> bool;
    type Case = (&'static str, fn(&mut SheetApp), Kept);
    let cases: [Case; 2] = [
        ("a header", header_typed, |app| {
            let sheet = app.session.active().unwrap().wb.active().unwrap();
            app.grid.hf_edit.is_none() && format!("{:?}", sheet.print).contains("Typed")
        }),
        ("the name of a sheet", sheet_name_typed, |app| {
            app.grid.renaming_tab.is_none() && app.session.active().unwrap().wb.active().unwrap().name == "Typed"
        }),
    ];
    let mut wrong = Vec::new();
    for (what, open, kept) in cases {
        for (way, close) in CLOSES {
            let mut app = app();
            open(&mut app);
            assert!(!app.session.active().unwrap().is_dirty(), "{what}: before");
            close(&mut app);
            if !asks_to_save(&app) || !kept(&app) {
                wrong.push(format!("{what}, closing {way}: {:?}", app.message));
            }
        }
        let mut app = app();
        open(&mut app);
        another_window_beside(&mut app);
        app.request_quit(&egui::Context::default());
        if !asks_to_save(&app) || !kept(&app) {
            wrong.push(format!("{what} in another window"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Another window comes forward without a command, which would settle what is typed in this one.
fn another_window_beside(app: &mut SheetApp) {
    app.session.new_workbook();
    app.follow_active_window();
}

/// A name the workbook refuses keeps the workbook open, with the name still there and the reason shown.
#[test]
fn a_sheet_name_that_is_refused_stops_the_close() {
    for (way, close) in CLOSES {
        let mut app = app();
        sheet_name_typed(&mut app);
        app.grid.rename_text = "a/b".into();
        close(&mut app);
        assert_eq!((app.session.documents().len(), app.allow_close, asks_to_save(&app)), (1, false, false), "{way}");
        assert_eq!((app.grid.renaming_tab, app.grid.rename_text.as_str()), (Some(0), "a/b"), "{way}");
        assert!(app.message.is_some(), "{way}: nothing said");
    }
}

/// Save that did not save: called off, to a place that can't be written, or a copy in another format, which says so. The
/// question used to go away with the quit, as if it had been answered.
#[test]
fn a_save_that_leaves_changes_brings_the_question_back() {
    let folder = Folder::new();
    let nowhere = folder.0.join("missing").join("Book.xlsx");
    let copy = folder.0.join("Book.csv");
    let book = folder.0.join("Book.xlsx");
    let answers =
        [("called off", None), ("not written", Some(nowhere)), ("a copy", Some(copy.clone())), ("its own CSV", None), ("saved", Some(book.clone()))];
    for (what, path) in answers {
        let mut app = app();
        change(&mut app);
        if what == "its own CSV" {
            // Opened from it: Save asks for no name.
            app.session.active_mut().unwrap().path = Some(copy.to_string_lossy().into_owned());
        }
        let told = path.is_some_and(|path| {
            let told = what != "saved";
            let path = path.to_string_lossy().into_owned();
            app.services.pick_save = Some(Box::new(move |_| Some(path.clone())));
            told
        });
        if app.services.pick_save.is_none() {
            app.services.pick_save = Some(Box::new(|_| None));
        }
        let told = told || what == "its own CSV";
        let mut h = harness(app);
        let ctx = h.ctx.clone();
        h.state_mut().request_quit(&ctx);
        h.run_steps(3);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Save").click();
        h.run_steps(3);
        let app = h.state();
        if what == "saved" {
            // The frames after the last workbook closed drew a new one.
            let left = app.session.documents().iter().any(|d| d.is_dirty() || d.path.is_some());
            assert_eq!((app.allow_close, left, book.exists(), &app.message), (true, false, true, &None));
        } else {
            assert!(asks_to_save(app) && !app.allow_close, "{what}: the question is gone");
            assert!(app.session.active().unwrap().is_dirty(), "{what}");
            assert_eq!(app.message.is_some(), told, "{what}: {:?}", app.message);
            // Still the quit's question: the answer goes on with it.
            h.state_mut().message = None;
            h.run_steps(2);
            h.get_by_role_and_label(egui::accesskit::Role::Button, "Don't Save").click();
            h.run_steps(3);
            assert!(h.state().allow_close, "{what}");
        }
    }
}

/// What neither goes into the workbook by itself nor has a question of its own: the close says so and waits.
#[test]
fn a_close_waits_for_what_nothing_would_ask_about() {
    fn reply(app: &mut SheetApp) {
        run(app, "review.newComment", json!({"cell": "A1", "text": "First"}));
        saved(app);
        app.grid.pane = Some("comments".into());
        let doc = app.session.active().unwrap();
        let key = (doc.uid, doc.wb.active().unwrap().uid.get(), "A1".to_string());
        app.replies.insert(key, "Typed".into());
    }
    type Case = (&'static str, fn(&mut SheetApp), &'static str);
    let cases: [Case; 3] = [
        ("a dialog", changed_dialog, "Answer or close the open dialog before closing."),
        (
            "a macro being recorded",
            |app| {
                run(app, "macro.record", json!({"name": "Steps"}));
                change(app);
                saved(app);
            },
            "Stop recording the macro before closing: its steps are not saved yet.",
        ),
        ("a reply to a comment", reply, "Send or clear the reply typed in the Comments pane before closing."),
    ];
    let mut wrong = Vec::new();
    for (what, open, says) in cases {
        for (way, close) in CLOSES {
            let mut app = app();
            open(&mut app);
            let dialog = app.dialog.as_ref().map(|d| d.name.clone());
            close(&mut app);
            let told = app.message.as_ref().map(|(_, says)| says.clone());
            let stays = app.session.documents().len() == 1 && !app.allow_close && app.dialog.as_ref().map(|d| d.name.clone()) == dialog;
            if told.as_deref() != Some(says) || !stays {
                wrong.push(format!("{what}, closing {way}: {told:?}"));
            }
        }
        for language in crate::i18n::Language::ALL.into_iter().filter(|language| *language != crate::i18n::Language::En) {
            assert_ne!(language.tr(says), says, "{language:?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Row Height with another number in it.
fn changed_dialog(app: &mut SheetApp) {
    app.open_dialog("rowHeight", json!({}));
    let dialog = app.dialog.as_mut().unwrap();
    dialog.touch();
    assert!(!dialog.changed());
    dialog.set_value("points", json!(77));
    assert!(dialog.changed());
}

/// Closing is Cancel for a dialog nobody typed or chose anything in, and goes on. What is typed holds it, until it
/// is as it was.
#[test]
fn only_a_dialog_with_something_typed_in_it_holds_a_close() {
    // With the box to type in, for those that open without the keyboard in one.
    const DIALOGS: [(&str, Option<&str>); 6] = [
        ("rowHeight", None),
        ("insertLink", None),
        ("comment", None),
        ("defineName", None),
        ("saveCopy", Some("Save a copy as .csv")),
        ("goalSeek", Some("To value:")),
    ];
    let mut wrong = Vec::new();
    for (name, label) in DIALOGS {
        for (way, close) in CLOSES {
            for typed in [false, true] {
                let mut h = harness(app());
                h.state_mut().open_dialog(name, json!({"format": "csv"}));
                h.run_steps(4);
                assert!(h.state().dialog.as_ref().is_some_and(|d| d.name == name), "{name} did not open");
                h.event(egui::Event::PointerMoved(egui::pos2(600.0, 400.0)));
                h.run_steps(2);
                if typed {
                    if let Some(label) = label {
                        h.get_by_role_and_label(egui::accesskit::Role::TextInput, label).focus();
                    }
                    h.run_steps(2);
                    h.event(egui::Event::Text("7".into()));
                    h.run_steps(2);
                }
                close(h.state_mut());
                let app = h.state();
                let closed = app.allow_close || app.session.documents().is_empty();
                if closed == typed || app.dialog.is_some() != typed || app.message.is_some() != typed {
                    wrong.push(format!("{name}, typed {typed}, closing {way}: closed {closed}, {:?}", app.message));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The question about saving comes in the place of a dialog left as it opened, and a question with no answer.
#[test]
fn a_close_with_changes_asks_about_them_over_an_untouched_dialog() {
    for (way, close) in CLOSES {
        let mut app = app();
        change(&mut app);
        app.open_dialog("rowHeight", json!({}));
        close(&mut app);
        assert!(asks_to_save(&app) && !app.allow_close, "{way}: {:?}", app.message);
    }
}

/// The dialogs of the assistant are over every window, so only the end of the app has to wait for them.
#[test]
fn the_assistant_holds_the_quit_only_with_something_typed() {
    type Case = (&'static str, bool, fn(&mut SheetApp));
    let opens: [Case; 4] = [
        ("the generate dialog", false, |app| app.ai.open_generate()),
        ("the connections", false, |app| app.ai.settings_open = true),
        ("a topic", true, |app| app.ai.open_generate()),
        ("an address", true, |app| app.ai.settings_open = true),
    ];
    for (what, typed, open) in opens {
        let mut h = harness(app());
        open(h.state_mut());
        h.run_steps(4);
        if typed {
            if let Some(crate::ai::Dialog::Generate { topic, .. }) = &mut h.state_mut().ai.dialog {
                topic.push('x');
            } else {
                h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Base URL").focus();
                h.run_steps(2);
                h.event(egui::Event::Text("x".into()));
            }
            h.run_steps(2);
        }
        let ctx = h.ctx.clone();
        h.state_mut().request_quit(&ctx);
        let app = h.state();
        let open = app.ai.dialog.is_some() || app.ai.settings_open;
        assert_eq!((app.allow_close, app.message.is_some(), open), (!typed, typed, typed), "{what}");
    }
}

/// The dialog is in a window behind: the quit brings it forward. Closing the window in front loses nothing of it.
#[test]
fn a_dialog_in_another_window_stops_the_quit_alone() {
    let mut app = app();
    let home = app.ui_window();
    changed_dialog(&mut app);
    another_window_beside(&mut app);
    app.request_quit(&egui::Context::default());
    assert_eq!((app.ui_window(), app.allow_close, app.message.is_some()), (home, false, true));
    assert!(app.dialog.as_ref().is_some_and(|d| d.name == "rowHeight"));
    app.message = None;
    let other = app.session.windows().iter().map(|window| window.id).find(|id| Some(*id) != home).unwrap();
    app.enter_window(other);
    app.run_or_alert("file.close", json!({}));
    assert_eq!((app.session.documents().len(), app.message.is_some()), (1, false));
}

/// Find stays open beside the work, and nothing is lost with it. A script's close is not the person's.
#[test]
fn a_close_does_not_wait_for_find_nor_for_a_script() {
    for (way, close) in CLOSES {
        let mut app = app();
        app.open_dialog("find", json!({}));
        close(&mut app);
        assert!(app.allow_close || app.session.documents().is_empty(), "{way}: {:?}", app.message);
    }
    let mut app = app();
    changed_dialog(&mut app);
    run(&mut app, "file.close", json!({}));
    assert!(app.session.documents().is_empty());
}

/// A click on the border that the active cell has already is a choice for the other cells, though no value changed.
#[test]
fn a_click_on_the_value_shown_in_format_cells_holds_a_close() {
    for (way, close) in CLOSES {
        for clicked in [false, true] {
            let mut h = harness(app());
            h.state_mut().open_dialog("formatCells", json!({"tab": "Border"}));
            h.run_steps(4);
            if clicked {
                h.get_by_role_and_label(egui::accesskit::Role::Button, "None").click();
                h.run_steps(3);
            }
            close(h.state_mut());
            let app = h.state();
            let closed = app.allow_close || app.session.documents().is_empty();
            assert_eq!((closed, app.dialog.is_some()), (!clicked, clicked), "clicked {clicked}, closing {way}");
        }
    }
}
