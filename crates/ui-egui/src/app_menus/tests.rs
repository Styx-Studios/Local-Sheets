use egui::{Event, Key, Modifiers, PointerButton, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use localsheets_engine::Session;
use localsheets_engine::core::{CellRef, RangeRef, Value};
use serde_json::json;

use super::*;
use crate::Services;

type App = Harness<'static, SheetApp>;

/// A sheet with a list, a table and a cell that takes one of two words, on the cell with the "Red".
fn harness() -> App {
    let mut session = Session::new();
    session.new_workbook();
    let mut app = SheetApp::new(session, Services::default());
    for (command, params) in [
        ("range.setValues", json!({"range": "A1", "values": [["Name", "Qty"], ["Red", 1], ["Blue", 2]]})),
        ("data.filter", json!({"range": "A1:B3"})),
        ("data.validation", json!({"range": "A2", "type": "list", "formula1": "\"Red,Blue\""})),
        ("selection.set", json!({"cell": "A2"})),
    ] {
        app.run(command, params).unwrap();
    }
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

fn value(h: &App, cell: &str) -> Value {
    h.state().session.active().unwrap().wb.active().unwrap().value(CellRef::parse(cell).unwrap())
}

fn active(h: &App) -> String {
    h.state().session.active().unwrap().selection.active.a1()
}

fn press(h: &mut App, key: Key) {
    h.key_press(key);
    h.run_steps(2);
}

/// Every key that writes, deletes or moves, each with the character it types.
fn use_the_keyboard(h: &mut App) {
    for key in [Key::Delete, Key::Backspace, Key::F2, Key::Enter, Key::Tab, Key::ArrowDown, Key::Num7, Key::X] {
        h.key_down(key);
        if let Some(typed) = match key {
            Key::Num7 => Some("7"),
            Key::X => Some("x"),
            _ => None,
        } {
            h.event(Event::Text(typed.into()));
        }
        h.key_up(key);
        h.run_steps(1);
    }
}

fn right_click(h: &mut App, pos: egui::Pos2) {
    h.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(2);
}

/// Opens each menu, by the id of its area.
fn open(h: &mut App, area: &str) {
    let at = pos2(500.0, 400.0);
    let range = |a1: &str| RangeRef::parse(a1).unwrap();
    let grid = &mut h.state_mut().grid;
    match area {
        "filter_menu" => grid.filter_menu = Some((0, 0, at)),
        "cell_context" => grid.context_menu = Some(at),
        "fill_menu" => grid.fill_menu = Some((range("A2"), range("A2:A3"), at)),
        "object_context" => grid.object_menu = Some((at, "shape", 1)),
        "header_menu" => grid.header_menu = Some((at, true)),
        "dv_list" => grid.list_picker = Some(CellRef::parse("A2").unwrap()),
        other => panic!("{other}: this test does not know how to open it"),
    }
    h.run_steps(2);
    assert!(drawn_open(h.state()), "{area} did not open");
}

#[test]
fn the_keys_of_an_open_menu_do_not_reach_the_sheet_and_escape_closes_it() {
    let mut wrong = Vec::new();
    for menu in MENUS {
        // Enter in the filter's menu is its Apply, and its search takes the letters.
        if menu.area != "filter_menu" {
            let mut h = harness();
            open(&mut h, menu.area);
            use_the_keyboard(&mut h);
            let now = (value(&h, "A2"), active(&h), h.state().editor.is_some());
            if now != (Value::Text("Red".into()), "A2".into(), false) || !drawn_open(h.state()) {
                wrong.push(format!("{}: {now:?}, open {}", menu.area, drawn_open(h.state())));
            }
        }

        let mut h = harness();
        open(&mut h, menu.area);
        press(&mut h, Key::Escape);
        if drawn_open(h.state()) {
            wrong.push(format!("{}: Escape left it open", menu.area));
        }
        press(&mut h, Key::Delete);
        if value(&h, "A2") != Value::Empty {
            wrong.push(format!("{}: closed, and Delete is still nobody's", menu.area));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// egui's own menus, which take no focus when the mouse opens them.
#[test]
fn the_keys_of_a_menu_of_egui_do_not_reach_the_sheet() {
    let mut h = harness();
    let bottom = h.ctx.content_rect().bottom();
    right_click(&mut h, pos2(400.0, bottom - 12.0));
    assert!(egui::Popup::is_any_open(&h.ctx), "the menu of the status bar");
    use_the_keyboard(&mut h);
    assert_eq!((value(&h, "A2"), active(&h).as_str(), h.state().editor.is_some()), (Value::Text("Red".into()), "A2", false));
    press(&mut h, Key::Escape);
    assert!(!egui::Popup::is_any_open(&h.ctx));
    press(&mut h, Key::Delete);
    assert_eq!(value(&h, "A2"), Value::Empty);
}

#[test]
fn a_command_with_ctrl_still_runs_with_the_cell_menu_open() {
    let mut h = harness();
    open(&mut h, "cell_context");
    h.key_press_modifiers(Modifiers::COMMAND, Key::B);
    h.run_steps(2);
    let doc = h.state().session.active().unwrap();
    let style = doc.wb.active().unwrap().style_id(CellRef::parse("A2").unwrap());
    assert!(doc.wb.styles.get(style).font.bold, "Ctrl+B");
}

/// The window is asked to close with a menu open: the first Escape is the question's.
#[test]
fn a_question_closes_the_menus_it_comes_up_over() {
    for menu in MENUS {
        let mut h = harness();
        open(&mut h, menu.area);
        h.state_mut().run_or_alert("file.close", json!({}));
        h.run_steps(3);
        assert_eq!(h.state().dialog.as_ref().map(|d| d.name.as_str()), Some("saveChanges"));
        assert!(!drawn_open(h.state()), "{} stayed open under the question", menu.area);
    }
    let mut h = harness();
    let bottom = h.ctx.content_rect().bottom();
    right_click(&mut h, pos2(400.0, bottom - 12.0));
    h.state_mut().message = Some(("Local Sheets".into(), "Something went wrong.".into()));
    h.run_steps(3);
    assert!(!egui::Popup::is_any_open(&h.ctx));
}

/// The ticks and the search of a filter menu that a question closed are not in the next one.
#[test]
fn a_filter_menu_that_a_question_closed_opens_anew() {
    let mut h = harness();
    open(&mut h, "filter_menu");
    h.get_by_label("(Select All)").click();
    h.run_steps(2);
    h.state_mut().message = Some(("Local Sheets".into(), "Something went wrong.".into()));
    h.run_steps(3);
    press(&mut h, Key::Enter);
    assert!(h.state().message.is_none());
    open(&mut h, "filter_menu");
    press(&mut h, Key::Enter);
    let sheet = h.state().session.active().unwrap().wb.active().unwrap();
    assert!((1..=2).all(|row| !sheet.is_row_hidden(row)));
    assert!(!drawn_open(h.state()), "with every value ticked Enter applies, and closes it");
}

/// The areas that aren't menus, by the first text of their id, and why.
const NOT_MENUS: &[(&str, &str)] = &[
    ("ac", "the functions that match what is typed: the editor keeps the focus, and so the keys"),
    ("dv_input", "the message of a cell with a rule, which takes no pointer either"),
    ("note", "the note of a cell, under the pointer"),
    ("toast", "a notice, which asks nothing"),
];

fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.to_string_lossy().contains("tests") {
            out.push(path);
        }
    }
}

#[test]
fn every_menu_the_app_draws_has_a_row() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    let mut found = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        let pieces: Vec<&str> = text.split("Area::new(").collect();
        for pair in pieces.windows(2) {
            // A `ScrollArea` is no window, and a comment draws nothing.
            if pair[0].ends_with("Scroll") || pair[0].lines().last().is_some_and(|line| line.trim_start().starts_with("//")) {
                continue;
            }
            found.push(pair[1].split('"').nth(1).unwrap_or_default().to_owned());
        }
    }
    found.sort();
    let mut known: Vec<String> = NOT_MENUS.iter().map(|(area, _)| *area).chain(MENUS.iter().map(|menu| menu.area)).map(str::to_owned).collect();
    known.sort();
    assert_eq!(found, known, "a menu drawn with an area needs its row in MENUS, anything else in NOT_MENUS");
}
