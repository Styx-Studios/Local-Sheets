//! The arrows at the ends of the grid's scroll bars: one row or column a click, more while held.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use localsheets_engine::core::CellRef;
use localsheets_ui_egui::i18n::Language;
use serde_json::json;

use crate::common::{Harness, app, builder, harness_with};
use crate::support::{blank_session, stepped_harness};

/// A blank sheet advancing 1/60 s a frame, after `commands`.
fn harness(commands: &[(&str, serde_json::Value)]) -> Harness {
    let mut session = blank_session();
    for (id, params) in commands {
        session.execute(id, params.clone()).unwrap();
    }
    stepped_harness(session)
}

fn arrow(h: &Harness, name: &str) -> Rect {
    h.get_by_label(name).rect()
}

fn button(h: &mut Harness, pos: Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

/// Presses the arrow for three frames and lets it go.
fn click(h: &mut Harness, name: &str) {
    let at = arrow(h, name).center();
    button(h, at, true);
    h.run_steps(3);
    button(h, at, false);
    h.run_steps(3);
}

/// The first row and column of the scrolled area.
fn first(h: &Harness) -> (u32, u32) {
    let app = h.state();
    let sheet = app.session.active().unwrap().wb.active().unwrap();
    let geo = app.grid.geo.as_ref().unwrap();
    (geo.row_at(sheet, geo.cells.top() + geo.frozen_h + 4.0), geo.col_at(sheet, geo.cells.left() + geo.frozen_w + 4.0))
}

/// How far the first row and column shown are cut off by the edge: nothing after a step.
fn cut_off(h: &Harness) -> (f32, f32) {
    let (row, col) = first(h);
    let app = h.state();
    let sheet = app.session.active().unwrap().wb.active().unwrap();
    let geo = app.grid.geo.as_ref().unwrap();
    (geo.cells.top() + geo.frozen_h - geo.y(sheet, row), geo.cells.left() + geo.frozen_w - geo.x(sheet, col))
}

fn disabled(h: &Harness, name: &str) -> bool {
    h.get_by_label(name).accesskit_node().is_disabled()
}

#[test]
fn a_click_scrolls_one_row_or_column_and_leaves_the_selection_and_the_keyboard() {
    let mut h = harness(&[]);
    let keyboard = h.ctx.memory(|m| m.focused());
    for name in ["Scroll up", "Scroll down", "Scroll left", "Scroll right"] {
        assert!(!h.get_by_label(name).accesskit_node().data().supports_action(egui::accesskit::Action::Focus), "{name} takes the keyboard");
    }
    assert_eq!(first(&h), (0, 0));
    click(&mut h, "Scroll down");
    assert_eq!(first(&h), (1, 0));
    click(&mut h, "Scroll down");
    click(&mut h, "Scroll right");
    assert_eq!(first(&h), (2, 1));
    let (row, col) = cut_off(&h);
    assert!(row.abs() < 0.1 && col.abs() < 0.1, "whole lines at the edges: {row}, {col}");
    click(&mut h, "Scroll up");
    click(&mut h, "Scroll left");
    assert_eq!(first(&h), (1, 0));

    assert_eq!(h.state().session.active().unwrap().selection.active, CellRef::new(0, 0));
    assert_eq!(h.ctx.memory(|m| m.focused()), keyboard, "the arrows don't take the keyboard");
    h.input_mut().events.push(Event::Text("7".into()));
    h.run_steps(2);
    assert!(h.state().editor.is_some(), "typing goes to the sheet");
}

#[test]
fn a_row_partly_scrolled_away_is_aligned_first() {
    let mut h = harness(&[]);
    let row = h.state().session.active().unwrap().wb.active().unwrap().row_height(0);
    h.state_mut().view_mut().unwrap().scroll.y = row * 2.5;
    h.run_steps(2);
    click(&mut h, "Scroll up");
    assert_eq!(h.state().view().scroll.y, row * 2.0);
    h.state_mut().view_mut().unwrap().scroll.y = row * 2.5;
    h.run_steps(2);
    click(&mut h, "Scroll down");
    assert_eq!(h.state().view().scroll.y, row * 3.0);
}

#[test]
fn holding_an_arrow_repeats_after_a_delay_and_stops_at_the_release() {
    for (name, along) in [("Scroll down", 0), ("Scroll right", 1)] {
        let line = |h: &Harness| if along == 0 { first(h).0 } else { first(h).1 };
        let mut h = harness(&[]);
        let at = arrow(&h, name).center();
        button(&mut h, at, true);
        h.run_steps(18);
        assert_eq!(line(&h), 1, "{name}: one step in the first 0.3 s");
        h.run_steps(42);
        let held = line(&h);
        assert!((6..=16).contains(&held), "{name}: several steps in one second, not one a frame: {held}");
        h.run_steps(60);
        assert!((14..=26).contains(&(line(&h) - held)), "{name}: and as many in each second after that: {}", line(&h) - held);

        // Off the arrow it waits, and goes on when the pointer is back.
        h.input_mut().events.push(Event::PointerMoved(at - egui::vec2(80.0, 80.0)));
        h.run_steps(2);
        let away = line(&h);
        h.run_steps(30);
        assert_eq!(line(&h), away, "{name}: no steps with the pointer elsewhere");
        h.input_mut().events.push(Event::PointerMoved(at));
        h.run_steps(20);
        assert!(line(&h) > away, "{name}: back on the arrow");

        button(&mut h, at, false);
        h.run_steps(3);
        let released = line(&h);
        h.run_steps(60);
        assert_eq!(line(&h), released, "{name}: released");
    }
}

#[test]
fn the_arrows_stop_at_the_ends_of_the_sheet() {
    let mut h = harness(&[]);
    assert!(disabled(&h, "Scroll up") && disabled(&h, "Scroll left"));
    assert!(!disabled(&h, "Scroll down") && !disabled(&h, "Scroll right"));
    click(&mut h, "Scroll up");
    click(&mut h, "Scroll left");
    assert_eq!(h.state().view().scroll, egui::Vec2::ZERO);

    // Past the end: the grid brings it back to the last offset there is.
    h.state_mut().view_mut().unwrap().scroll = egui::vec2(1.0e9, 1.0e9);
    h.run_steps(3);
    let end = h.state().view().scroll;
    assert!(disabled(&h, "Scroll down") && disabled(&h, "Scroll right"));
    click(&mut h, "Scroll down");
    click(&mut h, "Scroll right");
    assert_eq!(h.state().view().scroll, end);
    let (row, col) = first(&h);
    click(&mut h, "Scroll up");
    click(&mut h, "Scroll left");
    assert_eq!(first(&h), (row - 1, col - 1), "back one line, though offsets are coarse this far down");
}

#[test]
fn hidden_rows_and_columns_are_passed_over() {
    let mut h = harness(&[("home.hideRows", json!({"rows": "2:5"})), ("home.hideColumns", json!({"cols": "B:C"}))]);
    click(&mut h, "Scroll down");
    click(&mut h, "Scroll right");
    assert_eq!(first(&h), (5, 3), "row 6 and column D follow row 1 and column A");
    let (row, col) = cut_off(&h);
    assert!(row.abs() < 0.1 && col.abs() < 0.1, "{row}, {col}");
    click(&mut h, "Scroll down");
    assert_eq!(first(&h).0, 6);
    for _ in 0..2 {
        click(&mut h, "Scroll up");
    }
    click(&mut h, "Scroll left");
    assert_eq!(first(&h), (0, 0));
}

#[test]
fn frozen_panes_stay_and_the_rest_scrolls_by_one() {
    let mut h = harness(&[("view.freezePanes", json!({"cell": "B3"}))]);
    assert_eq!(first(&h), (2, 1));
    let geo = h.state().grid.geo.clone().unwrap();
    assert!(arrow(&h, "Scroll up").top() >= geo.cells.top() + geo.frozen_h - 0.5, "the bar starts below the frozen rows");
    click(&mut h, "Scroll down");
    click(&mut h, "Scroll right");
    assert_eq!(first(&h), (3, 2));
    let app = h.state();
    let sheet = app.session.active().unwrap().wb.active().unwrap();
    let geo = app.grid.geo.as_ref().unwrap();
    assert_eq!((geo.y(sheet, 0), geo.x(sheet, 0)), (geo.cells.top(), geo.cells.left()), "the frozen lines stay put");
    click(&mut h, "Scroll up");
    click(&mut h, "Scroll left");
    assert_eq!(first(&h), (2, 1));
    assert!(disabled(&h, "Scroll up") && disabled(&h, "Scroll left"));
}

#[test]
fn on_a_right_to_left_sheet_the_left_arrow_goes_on_to_the_next_column() {
    let mut h = harness(&[("view.rightToLeft", json!({"on": true}))]);
    assert!(disabled(&h, "Scroll right"), "column A is at the right edge");
    click(&mut h, "Scroll left");
    assert_eq!(first(&h).1, 1);
    click(&mut h, "Scroll right");
    assert_eq!(first(&h).1, 0);
}

#[test]
fn a_screen_reader_finds_the_arrows_by_name_and_clicks_them() {
    let mut h = harness(&[]);
    h.state_mut().run("app.language.set", json!({"language": "pt"})).unwrap();
    h.run_steps(3);
    for name in ["Scroll up", "Scroll left", "Scroll right"] {
        assert!(h.query_by_label(Language::PtBr.tr(name)).is_some(), "{name}");
    }
    h.get_by_label(Language::PtBr.tr("Scroll down")).click_accesskit();
    h.run_steps(3);
    assert_eq!(first(&h), (1, 0));
}

#[test]
fn a_bar_too_short_for_arrows_keeps_its_track() {
    let mut without = false;
    for height in [220.0, 260.0, 300.0, 340.0, 380.0, 420.0, 800.0] {
        let h = harness_with(builder().with_size(egui::vec2(900.0, height)), app(blank_session()), 4);
        let (up, down) = (h.query_by_label("Scroll up").map(|n| n.rect()), h.query_by_label("Scroll down").map(|n| n.rect()));
        match (up, down) {
            (Some(up), Some(down)) => assert!(down.top() - up.bottom() >= 32.0, "{height}: room for the thumb between {up:?} and {down:?}"),
            (None, None) => without = true,
            both => panic!("{height}: one arrow without the other: {both:?}"),
        }
        assert!(height < 800.0 || up.is_some(), "a usual window has the arrows");
    }
    assert!(without, "the shortest windows have none");
}

/// As in Excel: what is typed goes in the active cell, and the view goes back to it.
#[test]
fn typing_after_scrolling_away_shows_the_active_cell() {
    let mut h = harness(&[]);
    for (typed, shows) in [(Event::Text("7".into()), true), (Event::PointerGone, false)] {
        for _ in 0..40 {
            click(&mut h, "Scroll down");
        }
        assert!(first(&h).0 > 30, "{:?}", first(&h));
        h.event(typed);
        h.run_steps(20);
        assert_eq!(first(&h).0 == 0, shows, "{:?}", first(&h));
        if shows {
            assert_eq!(h.state().editor.as_ref().map(|e| (e.cell, e.text.as_str())), Some((CellRef::new(0, 0), "7")));
            h.state_mut().cancel_edit();
        }
    }
}
