use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::Modifiers;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use localsheets_engine::Session;
use localsheets_engine::core::{CellRef, Value};
use serde_json::json;

use super::*;
use crate::macro_ui::Question;
use crate::{Services, SheetApp};

type App = Harness<'static, SheetApp>;

fn harness_with(services: Services) -> App {
    let mut session = Session::new();
    session.new_workbook();
    let mut app = SheetApp::new(session, services);
    // The Home tab has a Delete of its own.
    app.ui.ribbon_tab = "Automate".into();
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).build_ui_state(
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

fn harness() -> App {
    harness_with(Services::default())
}

fn run(h: &mut App, command: &str, params: serde_json::Value) {
    h.state_mut().run(command, params).unwrap();
}

/// The key goes down and stays down: the system repeats it.
fn hold(h: &mut App, key: Key) {
    for _ in 0..6 {
        h.key_down(key);
        h.run_steps(1);
    }
}

fn let_go(h: &mut App, key: Key) {
    h.key_up(key);
    h.run_steps(2);
}

fn press(h: &mut App, key: Key) {
    h.key_press(key);
    h.run_steps(3);
}

fn value(h: &App, cell: &str) -> Value {
    h.state().session.active().unwrap().wb.active().unwrap().value(CellRef::parse(cell).unwrap())
}

fn text(cell: &str) -> Value {
    Value::Text(cell.into())
}

fn active(h: &App) -> String {
    h.state().session.active().unwrap().selection.active.a1()
}

fn dialog(h: &App) -> Option<&str> {
    h.state().dialog.as_ref().map(|d| d.name.as_str())
}

/// "Put" writes B1, which has something in it, so that running it asks first.
fn a_macro_that_asks(h: &mut App) {
    run(h, "cell.set", json!({"cell": "B1", "input": "old"}));
    run(h, "macro.save", json!({"macro": {"name": "Put", "steps": [{"command": "cell.set", "params": {"cell": "B1", "input": "new"}}]}}));
    h.state_mut().open_dialog("macros", json!({}));
    h.run_steps(3);
}

/// The button of the list of macros and the default answer of its question read the same key.
#[test]
fn enter_on_run_asks_and_the_next_one_overwrites() {
    for key in [Key::Enter, Key::Space] {
        let mut h = harness();
        a_macro_that_asks(&mut h);
        h.get_by_label("Run").focus();
        h.run_steps(2);
        h.key_down(key);
        h.run_steps(1);
        assert!(h.state().macros.question.is_some(), "{key:?}: no question to read");
        assert_eq!(value(&h, "B1"), text("old"), "{key:?}: overwritten with no question read");
        hold(&mut h, key);
        assert!(h.state().macros.question.is_some(), "{key:?} held down");
        assert_eq!(value(&h, "B1"), text("old"), "{key:?} held down");
        let_go(&mut h, key);

        press(&mut h, Key::Enter);
        assert!(h.state().macros.question.is_none());
        assert_eq!(value(&h, "B1"), text("new"), "a new press is an answer");
    }
}

#[test]
fn enter_on_delete_asks_and_the_next_one_deletes() {
    let macros = |h: &App| h.state().session.active().unwrap().wb.macros.len();
    for key in [Key::Enter, Key::Space] {
        let mut h = harness();
        a_macro_that_asks(&mut h);
        h.get_by_label("Delete").focus();
        h.run_steps(2);
        hold(&mut h, key);
        assert_eq!(macros(&h), 1, "{key:?}: the macro went with no question read");
        assert!(h.state().macros.question.is_some(), "{key:?}");
        let_go(&mut h, key);

        press(&mut h, Key::Enter);
        assert_eq!(macros(&h), 0, "a new press is an answer");
        assert_eq!(dialog(&h), Some("macros"), "and the list is not run with it");
    }
}

/// The approval's Enter puts up the second question, whether to overwrite.
#[test]
fn the_enter_that_approves_a_macro_does_not_overwrite_too() {
    let mut h = harness();
    a_macro_that_asks(&mut h);
    let app = h.state_mut();
    app.dialog = None;
    app.macros.question = Some(Question {
        doc: app.session.active().unwrap().uid,
        title: "Run Macro".into(),
        text: "Run macro 'Put'?".into(),
        command: "macro.run".into(),
        params: json!({"name": "Put"}),
        choices: vec![("Run".into(), json!({"approve": true}))],
    });
    h.run_steps(3);
    hold(&mut h, Key::Enter);
    let first = |h: &App| h.state().macros.question.as_ref().map(|q| q.choices[0].0.clone());
    assert_eq!(first(&h).as_deref(), Some("Overwrite"));
    assert_eq!(value(&h, "B1"), text("old"));
    let_go(&mut h, Key::Enter);
    press(&mut h, Key::Enter);
    assert_eq!((first(&h), value(&h, "B1")), (None, text("new")));
}

/// Cancel is a button, and Enter on it is its click, not the default answer.
#[test]
fn enter_on_a_focused_cancel_cancels() {
    let mut h = harness();
    a_macro_that_asks(&mut h);
    h.get_by_label("Run").click();
    h.run_steps(3);
    // The list behind the question has a Cancel too.
    h.query_all_by_label("Cancel").last().unwrap().focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert!(h.state().macros.question.is_none());
    assert_eq!(value(&h, "B1"), text("old"));

    // The same in a form, whose OK Enter presses from anywhere else.
    let mut h = harness();
    let height = |h: &App| h.state().session.active().unwrap().wb.active().unwrap().row_height(0);
    let before = height(&h);
    h.state_mut().open_dialog("rowHeight", json!({}));
    h.run_steps(4);
    h.event(Event::Text("60".into()));
    h.query_all_by_label_contains("Cancel").last().unwrap().focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert_eq!((dialog(&h), height(&h)), (None, before));
}

/// Find's Enter finds nothing and says so: the message waits to be read, and the Enter that closes it
/// doesn't search again.
#[test]
fn the_enter_of_find_does_not_close_the_message_that_nothing_was_found() {
    let mut h = harness();
    h.state_mut().open_dialog("find", json!({}));
    h.run_steps(3);
    h.state_mut().dialog.as_mut().unwrap().values.insert("what".into(), json!("zzz"));
    h.run_steps(1);
    h.key_down(Key::Enter);
    h.run_steps(1);
    assert!(h.state().message.is_some(), "the message closed before it was drawn");
    hold(&mut h, Key::Enter);
    assert!(h.state().message.is_some(), "a held Enter closed it");
    let_go(&mut h, Key::Enter);

    hold(&mut h, Key::Enter);
    assert!(h.state().message.is_none(), "a new press is an answer");
    assert_eq!(dialog(&h), Some("find"));
    let_go(&mut h, Key::Enter);
    press(&mut h, Key::Enter);
    assert!(h.state().message.is_some(), "and the next one is Find's again");
}

/// Enter, Space or a letter held down when "Save changes?" comes up answers nothing, nor does it reach the
/// sheet behind.
#[test]
fn a_key_held_down_does_not_answer_save_changes() {
    for key in [Key::Enter, Key::Space, Key::S, Key::N, Key::D] {
        let saves = std::rc::Rc::new(std::cell::Cell::new(0));
        let asked = saves.clone();
        let mut h = harness_with(Services {
            pick_save: Some(Box::new(move |_| {
                asked.set(asked.get() + 1);
                None
            })),
            ..Default::default()
        });
        run(&mut h, "cell.set", json!({"cell": "A1", "input": "mine"}));
        h.key_down(key);
        h.run_steps(1);
        h.state_mut().open_dialog("saveChanges", json!({"title": "Book1"}));
        hold(&mut h, key);
        assert_eq!(dialog(&h), Some("saveChanges"), "{key:?}");
        assert_eq!(h.state().session.documents().len(), 1, "{key:?} closed the workbook");
        assert_eq!(value(&h, "A1"), text("mine"), "{key:?}");
        let_go(&mut h, key);
        assert_eq!((dialog(&h), saves.get()), (Some("saveChanges"), 0), "{key:?} saved");
    }
}

/// Quitting asks about one workbook after the other, with the same buttons in the same place: the key that
/// throws one away is not the answer about the next, which nobody has read.
#[test]
fn a_held_key_answers_about_one_workbook_only() {
    for key in [Key::Enter, Key::Space] {
        let mut h = harness();
        run(&mut h, "cell.set", json!({"cell": "A1", "input": "one"}));
        run(&mut h, "file.new", json!({}));
        run(&mut h, "cell.set", json!({"cell": "A1", "input": "two"}));
        let ctx = h.ctx.clone();
        h.state_mut().request_quit(&ctx);
        h.run_steps(3);
        assert_eq!(dialog(&h), Some("saveChanges"));
        h.get_by_label("Don't Save").focus();
        h.run_steps(2);
        hold(&mut h, key);
        assert_eq!(h.state().session.documents().len(), 1, "{key:?}: only the one that was read");
        assert_eq!(dialog(&h), Some("saveChanges"), "{key:?}: the other is still asked about");
        let_go(&mut h, key);
        press(&mut h, key);
        assert_eq!(dialog(&h), Some("saveChanges"), "{key:?}: no button of the new question has the focus yet");
    }
}

/// What has the keyboard, as a screen reader names it.
fn focused(h: &App) -> String {
    let named = |label: &&str| h.query_all_by_label(label).any(|node| node.accesskit_node().is_focused());
    ["Don't Save", "Cancel", "Save"].iter().find(|label| named(label)).map_or_else(|| "something else".to_owned(), |label| (*label).to_owned())
}

/// Asked about over the sheet and over the File view, with what they draw behind it.
#[test]
fn tab_goes_round_the_three_buttons_of_save_changes() {
    for from_file_view in [false, true] {
        let mut h = harness();
        run(&mut h, "cell.set", json!({"cell": "A1", "input": "mine"}));
        if from_file_view {
            h.state_mut().open_backstage(crate::backstage::Page::Home);
            h.run_steps(2);
        }
        h.state_mut().run_or_alert("file.close", json!({}));
        h.run_steps(3);
        assert_eq!(dialog(&h), Some("saveChanges"));
        let was = active(&h);
        let mut reached = Vec::new();
        for _ in 0..6 {
            press(&mut h, Key::Tab);
            reached.push(focused(&h));
        }
        assert_eq!(reached, ["Don't Save", "Cancel", "Save", "Don't Save", "Cancel", "Save"], "from the File view: {from_file_view}");
        assert_eq!(active(&h), was, "Tab moved the cell behind the question");
    }
}

/// Enter saves when the focus is on no button; on one it is that button's click. Escape cancels.
#[test]
fn enter_on_save_changes_saves_and_escape_cancels() {
    for (tabs, key, saves, open) in [(0, Key::Enter, 1, true), (0, Key::Escape, 0, false), (2, Key::Enter, 0, false), (2, Key::Escape, 0, false)] {
        let asked = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = asked.clone();
        let mut h = harness_with(Services {
            pick_save: Some(Box::new(move |_| {
                count.set(count.get() + 1);
                None
            })),
            ..Default::default()
        });
        run(&mut h, "cell.set", json!({"cell": "A1", "input": "mine"}));
        h.state_mut().run_or_alert("file.close", json!({}));
        h.run_steps(3);
        for _ in 0..tabs {
            press(&mut h, Key::Tab);
        }
        press(&mut h, key);
        assert_eq!((asked.get(), dialog(&h).is_some()), (saves, open), "{tabs} tabs, {key:?}");
        assert_eq!(value(&h, "A1"), text("mine"), "{tabs} tabs, {key:?}");
    }
}

/// A message over the question hears the keys alone, and the question hears them again after it.
#[test]
fn a_message_over_save_changes_answers_first() {
    let mut h = harness();
    run(&mut h, "cell.set", json!({"cell": "A1", "input": "mine"}));
    h.state_mut().run_or_alert("file.close", json!({}));
    h.run_steps(3);
    // The second time its layer is one egui knows already.
    for _ in 0..2 {
        h.state_mut().message = Some(("Local Sheets".into(), "Not saved".into()));
        h.run_steps(3);
        press(&mut h, Key::Escape);
        assert!(h.state().message.is_none());
        assert_eq!(dialog(&h), Some("saveChanges"), "one Escape closed both");
    }
    press(&mut h, Key::Escape);
    assert_eq!(dialog(&h), None);
}

/// A message over a dialog, and over the question of a macro: only the one on top hears each key.
#[test]
fn of_two_questions_the_one_on_top_answers() {
    let height = |h: &App| h.state().session.active().unwrap().wb.active().unwrap().row_height(0);
    for close in [Key::Enter, Key::Escape] {
        let mut h = harness();
        let before = height(&h);
        h.state_mut().open_dialog("rowHeight", json!({}));
        h.run_steps(4);
        h.event(Event::Text("60".into()));
        h.run_steps(2);
        h.state_mut().message = Some(("Local Sheets".into(), "Read this first.".into()));
        h.run_steps(3);
        hold(&mut h, close);
        assert!(h.state().message.is_none(), "{close:?}");
        assert_eq!((dialog(&h), height(&h)), (Some("rowHeight"), before), "{close:?} went through to the dialog");
        let_go(&mut h, close);
        press(&mut h, close);
        assert_eq!(dialog(&h), None, "{close:?}");
        assert_eq!(height(&h) != before, close == Key::Enter, "{close:?}");

        let mut h = harness();
        a_macro_that_asks(&mut h);
        h.get_by_label("Run").click();
        h.run_steps(3);
        h.state_mut().message = Some(("Local Sheets".into(), "Read this first.".into()));
        h.run_steps(3);
        hold(&mut h, close);
        assert!(h.state().message.is_none() && h.state().macros.question.is_some(), "{close:?} went through to the question");
        assert_eq!(value(&h, "B1"), text("old"), "{close:?}");
    }
}

/// A folder of one test, gone with it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!("localsheets-keys-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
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

/// Enter closes the system's Save As on a name that is already there and can't be written. The window has the
/// keyboard back with the key still down, which egui takes for a new press.
#[test]
fn the_enter_that_closed_save_as_does_not_close_what_went_wrong() {
    let folder = Folder::new();
    let taken = folder.0.join("taken.xlsx");
    // A folder has the name, so the save is refused on every system.
    std::fs::create_dir(&taken).unwrap();
    let name = taken.to_str().unwrap().to_owned();
    let mut h = harness_with(Services { pick_save: Some(Box::new(move |_| Some(name.clone()))), ..Default::default() });
    run(&mut h, "cell.set", json!({"cell": "A1", "input": "mine"}));
    h.state_mut().open_dialog("saveAs", json!({}));
    h.event(Event::WindowFocused(false));
    h.event(Event::WindowFocused(true));
    h.run_steps(1);
    assert!(h.state().message.is_some(), "the save went through");
    hold(&mut h, Key::Enter);
    assert!(h.state().message.is_some(), "the Enter of the system's dialog closed the message");
    let_go(&mut h, Key::Enter);
    press(&mut h, Key::Enter);
    assert!(h.state().message.is_none(), "a new press is an answer");
    assert_eq!(value(&h, "A1"), text("mine"));
    assert_eq!(active(&h), "A1", "nor did one of them reach the grid");
}

fn enter(pressed: bool) -> Event {
    Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }
}

/// One pass at `time`, `dialog` closed right before it: how many presses of Enter are left to answer with.
fn pass(ctx: &Context, time: f64, events: Vec<Event>, dialog: bool) -> usize {
    let mut left = 0;
    ctx.run_ui(egui::RawInput { time: Some(time), events, ..Default::default() }, |ui| {
        begin_pass(ui.ctx(), dialog);
        left = ui.input(|i| i.num_presses(Key::Enter));
    })
    .textures_delta
    .clear();
    left
}

const AWAY: Event = Event::WindowFocused(false);
const BACK: Event = Event::WindowFocused(true);

/// The key went up before the window had the keyboard back, so nothing says it did.
#[test]
fn enter_answers_again_some_time_after_a_system_dialog() {
    let ctx = Context::default();
    let pass = |time, events, dialog| pass(&ctx, time, events, dialog);
    pass(1.0, vec![Event::WindowFocused(false), Event::WindowFocused(true)], true);
    assert_eq!(pass(1.5, vec![enter(true)], false), 0, "it may be the one that closed the dialog");
    assert_eq!(pass(1.6, vec![enter(false), enter(true)], false), 1, "it went up");
    pass(2.9, vec![enter(false)], false);
    pass(3.0, vec![], true);
    assert_eq!(pass(4.3, vec![enter(true)], false), 1, "no key waits this long to repeat");
    // Another program had the keyboard, not a dialog of the app's.
    pass(5.0, vec![enter(false), Event::WindowFocused(false)], false);
    assert_eq!(pass(5.1, vec![Event::WindowFocused(true), enter(true)], false), 1);
}

/// The dialog was confirmed with the mouse. Coming back from another program later is not coming back from it.
#[test]
fn enter_answers_when_the_window_comes_back_from_somewhere_else() {
    // What the pass told of the dialog has: its focus events, or none (it never took the keyboard).
    for of_dialog in [vec![AWAY, BACK], vec![]] {
        let ctx = Context::default();
        pass(&ctx, 1.0, of_dialog.clone(), true);
        pass(&ctx, 10.0, vec![AWAY], false);
        pass(&ctx, 12.0, vec![BACK], false);
        assert_eq!(pass(&ctx, 12.5, vec![enter(true)], false), 1, "{of_dialog:?}: a real Enter was taken out");
    }
    // Nor is it right after the dialog.
    let ctx = Context::default();
    pass(&ctx, 1.0, vec![AWAY, BACK], true);
    pass(&ctx, 1.3, vec![AWAY], false);
    assert_eq!(pass(&ctx, 1.6, vec![BACK, enter(true)], false), 1);
}

/// The keyboard comes back in the pass that is told of the dialog or in a later one, whole or in halves, and
/// the clock of the pass that was held by the dialog is from before it.
#[test]
fn the_enter_that_closed_a_system_dialog_answers_nothing_until_it_goes_up() {
    for (told, then, at) in
        [(vec![AWAY, BACK], vec![], 1.1), (vec![AWAY], vec![BACK], 1.1), (vec![], vec![AWAY, BACK], 1.1), (vec![], vec![AWAY, BACK], 30.0)]
    {
        let ctx = Context::default();
        let case = format!("{told:?}, {then:?} at {at}");
        pass(&ctx, 1.0, told, true);
        pass(&ctx, at, then, false);
        for held in 0..5 {
            assert_eq!(pass(&ctx, at + 0.8 + f64::from(held), vec![enter(true)], false), 0, "{case}: press {held}");
        }
        pass(&ctx, at + 5.0, vec![enter(false)], false);
        assert_eq!(pass(&ctx, at + 5.1, vec![enter(true)], false), 1, "{case}: a new press");
    }
}

/// One dialog after the other, each told in its pass or both in the same one.
#[test]
fn the_enter_of_the_second_of_two_system_dialogs_answers_nothing() {
    let ctx = Context::default();
    pass(&ctx, 1.0, vec![AWAY, BACK], true);
    pass(&ctx, 8.0, vec![AWAY, BACK], true);
    assert_eq!(pass(&ctx, 9.0, vec![enter(true)], false), 0);

    let ctx = Context::default();
    pass(&ctx, 1.0, vec![AWAY, BACK, AWAY, BACK], true);
    assert_eq!(pass(&ctx, 2.0, vec![enter(true)], false), 0);
}

/// Enter was still down when the dialog opened: Windows tells the window that it went up, as it loses the
/// keyboard.
#[test]
fn a_key_does_not_go_up_because_the_window_lost_the_keyboard_to_a_dialog() {
    let ctx = Context::default();
    pass(&ctx, 1.0, vec![enter(false), AWAY, BACK], true);
    assert_eq!(pass(&ctx, 1.5, vec![enter(true)], false), 0);
}

// ── One key, two windows ────────────────────────────────────────────────────────────────────────────────

fn key(key: Key, pressed: bool) -> Vec<Event> {
    let text = (pressed && key == Key::Space).then(|| Event::Text(" ".into()));
    std::iter::once(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }).chain(text).collect()
}

/// One pass of the window `window` at `time`: how many presses and spaces are left there. `answers`: a question
/// of that window hears this key.
fn pass_in(ctx: &Context, window: &str, time: f64, events: Vec<Event>, answers: Option<Key>) -> usize {
    let window = ViewportId::from_hash_of(window);
    let mut input = egui::RawInput { viewport_id: window, time: Some(time), events, ..Default::default() };
    input.viewports = std::iter::once((window, egui::ViewportInfo::default())).collect();
    let mut left = 0;
    ctx.run_ui(input, |ui| {
        begin_pass(ui.ctx(), false);
        left = ui.input(|i| i.events.iter().filter(|e| matches!(e, Event::Key { pressed: true, .. } | Event::Text(_))).count());
        if let Some(key) = answers {
            used(ui.ctx(), key);
        }
    })
    .textures_delta
    .clear();
    left
}

/// The key answers in window B at 1.0 and nobody lets it go; the next question is in window C.
#[test]
fn a_key_that_answered_in_one_window_is_the_same_press_in_the_next() {
    for k in KEYS {
        // B is gone with the answer, only loses the keyboard, or says as well that every key went up.
        for leaving in [vec![], vec![AWAY], [key(k, false), vec![AWAY]].concat()] {
            let ctx = Context::default();
            let case = format!("{k:?}, {leaving:?}");
            assert!(pass_in(&ctx, "B", 1.0, key(k, true), Some(k)) > 0, "{case}");
            pass_in(&ctx, "B", 1.1, leaving, None);
            assert_eq!(pass_in(&ctx, "C", 1.2, [vec![BACK], key(k, true)].concat(), None), 0, "{case}: the first repeat there");
            // And on to a third one, for as long as it is held.
            assert_eq!(pass_in(&ctx, "C", 2.1, key(k, true), None), 0, "{case}");
            assert_eq!(pass_in(&ctx, "D", 3.0, [vec![BACK], key(k, true)].concat(), None), 0, "{case}: held through C");
            pass_in(&ctx, "D", 3.1, key(k, false), None);
            assert!(pass_in(&ctx, "D", 3.2, key(k, true), None) > 0, "{case}: a new press");
        }
    }
}

/// Answering can take long (a file is written), and the time of that pass is from before it.
#[test]
fn a_slow_answer_does_not_make_the_held_key_a_new_press() {
    let ctx = Context::default();
    pass_in(&ctx, "B", 1.0, key(Key::Enter, true), Some(Key::Enter));
    assert_eq!(pass_in(&ctx, "C", 9.0, [vec![BACK], key(Key::Enter, true)].concat(), None), 0);
}

/// Where the next press is a real one.
#[test]
fn a_key_that_went_up_answers_the_first_time_in_any_window() {
    for k in KEYS {
        // It went up in B, before the keyboard went to C.
        let ctx = Context::default();
        pass_in(&ctx, "B", 1.0, key(k, true), Some(k));
        pass_in(&ctx, "B", 1.1, key(k, false), None);
        pass_in(&ctx, "B", 1.2, vec![AWAY], None);
        assert!(pass_in(&ctx, "C", 1.3, [vec![BACK], key(k, true)].concat(), None) > 0, "{k:?}: up in B");
        // It went up in C, right after the keyboard got there.
        let ctx = Context::default();
        pass_in(&ctx, "B", 1.0, key(k, true), Some(k));
        pass_in(&ctx, "C", 1.1, [vec![BACK], key(k, false)].concat(), None);
        assert!(pass_in(&ctx, "C", 1.2, key(k, true), None) > 0, "{k:?}: up in C");
        // Another program had the keyboard, and the same window has it back.
        let ctx = Context::default();
        pass_in(&ctx, "B", 1.0, key(k, true), Some(k));
        pass_in(&ctx, "B", 1.1, [key(k, false), vec![AWAY]].concat(), None);
        assert!(pass_in(&ctx, "B", 1.4, [vec![BACK], key(k, true)].concat(), None) > 0, "{k:?}: back in B");
        // Nobody said that it went up: egui is not told of one that goes up in a window where it did not go down.
        let ctx = Context::default();
        pass_in(&ctx, "B", 1.0, key(k, true), Some(k));
        pass_in(&ctx, "B", 1.1, vec![AWAY], None);
        pass_in(&ctx, "C", 1.2, vec![BACK], None);
        assert!(pass_in(&ctx, "C", 1.11 + LEFT_DOWN, key(k, true), None) > 0, "{k:?}: no key waits this long to repeat");
    }
}

// ── What goes on as it was ──────────────────────────────────────────────────────────────────────────────

#[test]
fn a_held_enter_goes_down_the_grid() {
    let mut h = harness();
    run(&mut h, "selection.set", json!({"cell": "A1"}));
    h.run_steps(2);
    hold(&mut h, Key::Enter);
    assert_eq!(active(&h), "A7", "one row for each of the six");
}

#[test]
fn enter_in_a_cell_commits_it_and_goes_down_also_when_held() {
    let mut h = harness();
    run(&mut h, "selection.set", json!({"cell": "A1"}));
    h.state_mut().begin_edit(Some("typed".into()), false);
    h.run_steps(3);
    hold(&mut h, Key::Enter);
    let_go(&mut h, Key::Enter);
    assert!(h.state().editor.is_none());
    assert_eq!(value(&h, "A1"), text("typed"));
    assert_eq!(active(&h), "A7");
}

/// Enter closes a dialog and is still down: its repeats are not the grid's.
#[test]
fn the_enter_that_confirmed_a_dialog_does_not_go_down_the_grid() {
    let mut h = harness();
    run(&mut h, "selection.set", json!({"cell": "A1"}));
    h.state_mut().open_dialog("rowHeight", json!({}));
    h.run_steps(4);
    hold(&mut h, Key::Enter);
    assert_eq!((dialog(&h), active(&h).as_str()), (None, "A1"));
    let_go(&mut h, Key::Enter);
    press(&mut h, Key::Enter);
    assert_eq!(active(&h), "A2");
}

/// The text of a note has lines, which Enter makes, held down too. The dialog confirms from its button.
#[test]
fn enter_in_a_text_of_several_lines_is_a_new_line() {
    let mut h = harness();
    h.state_mut().open_dialog("comment", json!({"threaded": false}));
    h.run_steps(4);
    assert_eq!(dialog(&h), Some("note"));
    h.event(Event::Text("a".into()));
    h.run_steps(2);
    hold(&mut h, Key::Enter);
    let lines = |h: &App| h.state().dialog.as_ref().and_then(|d| d.values["text"].as_str().map(|t| t.matches('\n').count()));
    assert_eq!(lines(&h), Some(6));
    let_go(&mut h, Key::Enter);
    h.get_by_label_contains("OK").click();
    h.run_steps(3);
    assert_eq!(dialog(&h), None);
}

// ── Buttons of the ribbon ───────────────────────────────────────────────────────────────────────────────

/// The texts that are one line: what a link shows, and what a cell has to contain.
#[test]
fn enter_in_a_text_of_one_line_confirms_the_dialog() {
    for (name, params) in [("insertLink", json!({})), ("cfQuick", json!({"type": "containsText"}))] {
        let mut h = harness();
        h.state_mut().open_dialog(name, params);
        h.run_steps(4);
        h.event(Event::Text("Total".into()));
        h.run_steps(2);
        assert_eq!(h.state().dialog.as_ref().unwrap().values.get("text"), Some(&json!("Total")), "{name}");
        press(&mut h, Key::Enter);
        assert_eq!(dialog(&h), None, "{name}: Enter did not confirm");
        assert!(h.state().message.is_none(), "{name}: {:?}", h.state().message);
        let sheet = h.state().session.active().unwrap().wb.active().unwrap();
        if name == "insertLink" {
            assert_eq!((value(&h, "A1"), sheet.hyperlinks.len()), (text("Total"), 1));
        } else {
            assert_eq!(sheet.cond_formats.len(), 1);
        }
    }
}

/// Enter on a button of the ribbon opens its dialog and confirms nothing; the next one is the dialog's, not
/// another click of the button behind it.
#[test]
fn enter_on_a_focused_ribbon_button_only_opens_its_dialog() {
    for key in [Key::Enter, Key::Space] {
        let mut h = harness();
        run(&mut h, "range.setValues", json!({"range": "A1", "values": [["Name"], ["b"], ["a"]]}));
        run(&mut h, "selection.set", json!({"cell": "A2"}));
        h.state_mut().ui.ribbon_tab = "Data".into();
        h.run_steps(3);
        h.get_by_label("Sort").focus();
        h.run_steps(2);
        hold(&mut h, key);
        assert_eq!(dialog(&h), Some("sort"), "{key:?}");
        assert_eq!(value(&h, "A2"), text("b"), "{key:?} sorted with the defaults");
        let_go(&mut h, key);

        press(&mut h, Key::Enter);
        assert_eq!(dialog(&h), None, "{key:?}: a new press is the dialog's");
        assert_eq!(value(&h, "A2"), text("a"), "{key:?}");
    }
}

/// A shortcut and an Enter that arrive together: a slow pass has both.
#[test]
fn an_enter_that_comes_with_the_shortcut_does_not_confirm_its_dialog() {
    let mut h = harness();
    run(&mut h, "range.setValues", json!({"range": "A1", "values": [["one"], ["two"]]}));
    run(&mut h, "selection.set", json!({"cell": "A1"}));
    h.run_steps(2);
    let minus = |pressed| Event::Key { key: Key::Minus, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND };
    h.input_mut().events.extend([minus(true), minus(false), enter(true), enter(false)]);
    h.run_steps(2);
    assert_eq!(dialog(&h), Some("deleteCells"));
    assert_eq!(value(&h, "A1"), text("one"), "deleted with no question read");
    press(&mut h, Key::Enter);
    assert_eq!((dialog(&h), value(&h, "A1")), (None, text("two")));
}
