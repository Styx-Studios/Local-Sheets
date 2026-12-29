//! `Ctrl+Z` in the fields the app writes in too: what a click or a button put there is one step, and the text
//! of another cell never comes back.

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable as _;
use localsheets_engine::core::CellRef;
use serde_json::json;

use crate::common::Harness;
use crate::support::{blank_session, stepped_harness};

fn harness() -> Harness {
    stepped_harness(blank_session())
}

fn cell(h: &Harness, at: &str) -> Pos2 {
    let sheet = h.state().session.active().unwrap().wb.active().unwrap();
    h.state().grid.geo.as_ref().unwrap().cell_rect(sheet, CellRef::parse(at).unwrap()).center()
}

fn button(h: &mut Harness, pos: Pos2, pressed: bool) {
    h.input_mut()
        .events
        .extend([Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    h.step();
}

fn click(h: &mut Harness, at: &str) {
    let pos = cell(h, at);
    button(h, pos, true);
    button(h, pos, false);
    h.run_steps(2);
}

fn type_text(h: &mut Harness, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    h.run_steps(2);
}

fn undo(h: &mut Harness) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
}

fn text(h: &Harness) -> &str {
    h.state().editor.as_ref().expect("still editing").text.as_str()
}

#[test]
fn a_reference_that_a_click_put_in_a_formula_is_one_step() {
    for in_the_bar in [false, true] {
        let mut h = harness();
        h.state_mut().begin_edit(Some("=1".into()), in_the_bar);
        h.run_steps(2);
        type_text(&mut h, "+");
        click(&mut h, "C4");
        assert_eq!(text(&h), "=1+C4");
        type_text(&mut h, "+");
        click(&mut h, "D5");
        assert_eq!(text(&h), "=1+C4+D5");
        undo(&mut h);
        assert_eq!(text(&h), "=1+C4+", "in the bar: {in_the_bar}");
        for _ in 0..4 {
            undo(&mut h);
        }
        assert_eq!(text(&h), "=1", "in the bar: {in_the_bar}");
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        h.run_steps(2);
        assert!(text(&h).len() > 2, "and redo goes the other way");
    }
}

#[test]
fn a_drag_over_the_cells_keeps_what_was_typed_before_it() {
    let mut h = harness();
    h.state_mut().begin_edit(Some("=SUM".into()), false);
    h.run_steps(2);
    type_text(&mut h, "(");
    // Away from the tip with the arguments, under the cell.
    let (from, over, to) = (cell(&h, "H4"), cell(&h, "H6"), cell(&h, "H8"));
    button(&mut h, from, true);
    for pos in [over, to] {
        h.input_mut().events.push(Event::PointerMoved(pos));
        h.run_steps(2);
    }
    button(&mut h, to, false);
    h.run_steps(2);
    assert_eq!(text(&h), "=SUM(H4:H8");
    let mut seen = vec![];
    for _ in 0..8 {
        undo(&mut h);
        seen.push(text(&h).to_owned());
    }
    assert!(seen.iter().any(|text| text == "=SUM(") && seen.last().is_some_and(|text| text == "=SUM"), "{seen:?}");
}

#[test]
fn a_function_taken_from_the_list_is_one_step() {
    let mut h = harness();
    h.state_mut().begin_edit(Some("=".into()), false);
    h.run_steps(2);
    type_text(&mut h, "SUMI");
    assert!(!h.state().editor.as_ref().unwrap().autocomplete.is_empty());
    h.key_press(Key::Tab);
    h.run_steps(2);
    assert!(text(&h).ends_with('('), "{}", text(&h));
    undo(&mut h);
    assert_eq!(text(&h), "=SUMI");
}

/// The field is the same one in every cell, and keeps the keyboard from one to the next.
#[test]
fn undo_in_a_cell_does_not_bring_back_the_text_of_the_one_before() {
    for in_the_bar in [false, true] {
        let mut h = harness();
        h.state_mut().begin_edit(Some("o".into()), in_the_bar);
        h.run_steps(2);
        type_text(&mut h, "ne");
        // Entered, and the next one begun with no pass in between, as a fast typist or a control client does.
        assert!(h.state_mut().commit_edit(1, 0, false, false));
        h.state_mut().begin_edit(Some("t".into()), in_the_bar);
        h.run_steps(2);
        type_text(&mut h, "wo");
        assert_eq!(text(&h), "two");
        for _ in 0..4 {
            undo(&mut h);
            assert!("two".starts_with(text(&h)), "in the bar: {in_the_bar}: {}", text(&h));
        }
    }
}

#[test]
fn a_field_put_in_the_header_is_one_step_and_each_section_has_its_own() {
    let mut h = harness();
    h.state_mut().run("view.pageLayout", json!({})).unwrap();
    h.run_steps(3);
    localsheets_ui_egui::paper_view::start_editing(h.state_mut());
    h.run_steps(3);
    let header = |h: &Harness| h.state().grid.hf_edit.as_ref().expect("still editing").texts.clone();
    type_text(&mut h, "Report ");
    localsheets_ui_egui::paper_view::insert_field(h.state_mut(), "&[Page]");
    h.run_steps(2);
    assert_eq!(header(&h)[1], "Report &[Page]");
    undo(&mut h);
    assert_eq!(header(&h)[1], "Report ");
    undo(&mut h);
    assert_eq!(header(&h)[1], "");
    type_text(&mut h, "Centre");
    // The next section, in the same field.
    let sheet = h.state().session.active().unwrap().wb.active_sheet();
    let (page, footer) = h.state().grid.hf_edit.as_ref().map(|e| (e.page, e.footer)).unwrap();
    let sh = h.state().session.active().unwrap().wb.sheet(sheet).unwrap().clone();
    localsheets_ui_egui::paper_view::begin(h.state_mut(), sheet, &sh, page, localsheets_engine::paper::HfZone { footer, section: 2 });
    h.run_steps(2);
    type_text(&mut h, "Right");
    for _ in 0..4 {
        undo(&mut h);
    }
    assert_eq!(header(&h), ["", "Centre", ""]);
}

#[test]
fn a_piece_put_in_an_equation_by_its_button_is_one_step() {
    let mut h = harness();
    h.state_mut().open_dialog("equation", json!({}));
    h.run_steps(3);
    let latex = |h: &Harness| h.state().dialog.as_ref().unwrap().values["latex"].as_str().unwrap().to_owned();
    type_text(&mut h, "x+");
    let (label, _) = localsheets_ui_egui::equation::QUICK.iter().map(|(label, snippet, _)| (*label, *snippet)).next().unwrap();
    h.get_by_label(label).click();
    h.run_steps(3);
    assert!(latex(&h).len() > 2, "{}", latex(&h));
    undo(&mut h);
    assert_eq!(latex(&h), "x+");
    undo(&mut h);
    assert_eq!(latex(&h), "");
}

#[test]
fn what_is_typed_in_a_comment_is_undone() {
    let mut h = harness();
    h.state_mut().open_dialog("comment", json!({}));
    h.run_steps(3);
    let typed = |h: &Harness| h.state().dialog.as_ref().unwrap().values["text"].as_str().unwrap().to_owned();
    type_text(&mut h, "Check");
    assert_eq!(typed(&h), "Check");
    undo(&mut h);
    assert_eq!(typed(&h), "");
}
