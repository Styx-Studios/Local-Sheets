//! Renaming a sheet tab: the name field must let go of the keyboard when the user is done (#145).

use egui::{Event, Key, Modifiers, PointerButton};
use localsheets_engine::Session;
use localsheets_engine::core::CellRef;
use localsheets_ui_egui::{SheetApp, grid::Geo};

fn harness() -> egui_kittest::Harness<'static, SheetApp> {
    let mut s = Session::new();
    s.new_workbook();
    let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        crate::common::app(s),
    );
    h.run_steps(4);
    h
}

fn start_rename(h: &mut egui_kittest::Harness<'static, SheetApp>, new_name: &str) {
    h.state_mut().grid.renaming_tab = Some(0);
    h.state_mut().grid.rename_text = new_name.to_string();
    h.run_steps(3);
}

fn sheet_name(h: &egui_kittest::Harness<'static, SheetApp>) -> String {
    h.state().session.active().unwrap().wb.sheets[0].name.clone()
}

#[test]
fn enter_saves_the_sheet_name_and_closes_the_field() {
    let mut h = harness();
    start_rename(&mut h, "Budget");
    h.input_mut().events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.input_mut().events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
    assert_eq!(h.state().grid.renaming_tab, None, "Enter must close the rename field");
    assert_eq!(sheet_name(&h), "Budget");
}

#[test]
fn clicking_a_cell_saves_the_sheet_name_and_closes_the_field() {
    let mut h = harness();
    start_rename(&mut h, "Ledger");
    let app = h.state();
    let sheet = app.session.active().unwrap().wb.active().unwrap();
    let geo = Geo::new(sheet, app.grid.rect.unwrap(), app.view().scroll);
    let pos = geo.cell_rect(sheet, CellRef::parse("B2").unwrap()).center();
    h.input_mut().events.extend([
        Event::PointerMoved(pos),
        Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ]);
    h.run_steps(3);
    assert_eq!(h.state().grid.renaming_tab, None, "clicking elsewhere must close the rename field");
    assert_eq!(sheet_name(&h), "Ledger");
}

/// As in Excel: what was typed stays in the field, to be corrected, and Escape gives it up.
#[test]
fn a_refused_name_stays_to_be_corrected() {
    let press = |h: &mut egui_kittest::Harness<'static, SheetApp>, key: Key| {
        h.key_press(key);
        h.run_steps(4);
    };
    for corrected in [true, false] {
        let mut h = harness();
        let before = sheet_name(&h);
        start_rename(&mut h, "a/b");
        press(&mut h, Key::Enter);
        assert!(h.state().message.is_some(), "it is refused");
        press(&mut h, Key::Enter);
        assert!(h.state().message.is_none());
        let grid = &h.state().grid;
        assert_eq!((grid.renaming_tab, grid.rename_text.as_str()), (Some(0), "a/b"));
        if corrected {
            press(&mut h, Key::Backspace);
            press(&mut h, Key::Backspace);
            press(&mut h, Key::Enter);
        } else {
            press(&mut h, Key::Escape);
        }
        assert_eq!(h.state().grid.renaming_tab, None, "corrected: {corrected}");
        assert_eq!(sheet_name(&h), if corrected { "a".to_owned() } else { before });
        assert!(h.state().message.is_none());
    }
}
