//! Copy/cut route rich tables to the host without a later egui text write replacing them.

use std::cell::RefCell;
use std::rc::Rc;

use egui::accesskit::Role;
use egui::{Event, Modifiers, OutputCommand, PointerButton};
use egui_kittest::kittest::Queryable as _;
use localsheets_engine::Session;
use localsheets_engine::core::{CellRef, Value};
use localsheets_ui_egui::{ClipboardBusy, CopyError, Services, SheetApp, grid};
use serde_json::json;

fn harness(services: Services) -> egui_kittest::Harness<'static, SheetApp> {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("range.setValues", json!({"range": "A1", "values": [["Name", "Score"], ["Ada", 42]]})).unwrap();
    session.execute("selection.set", json!({"range": "A1:B2"})).unwrap();
    let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        crate::common::prepare(SheetApp::new(session, services)),
    );
    h.run_steps(4);
    h
}

#[test]
fn copy_and_cut_publish_html_and_text_without_overwriting_rich_clipboard() {
    for event in [Event::Copy, Event::Cut] {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let received = calls.clone();
        let mut h = harness(Services {
            copy_html: Some(Box::new(move |html, text| {
                received.borrow_mut().push((html.to_string(), text.to_string()));
                Ok(())
            })),
            ..Default::default()
        });
        h.input_mut().events.push(event.clone());
        h.step();
        let calls = calls.borrow();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].0.contains("<table"));
        assert!(calls[0].0.contains("Ada"));
        assert_eq!(calls[0].1, "Name\tScore\nAda\t42\n");
        assert!(!h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(_))));
        assert_eq!(h.state().session.clipboard.as_ref().map(|c| c.cut), Some(matches!(event, Event::Cut)));
    }
}

#[test]
fn missing_or_failed_rich_clipboard_falls_back_to_plain_text() {
    for fail in [false, true] {
        let mut services = Services::default();
        if fail {
            services.copy_html = Some(Box::new(|_, _| Err(CopyError::Other("clipboard unavailable".into()))));
        }
        let mut h = harness(services);
        h.input_mut().events.push(Event::Copy);
        h.step();
        assert!(
            h.output().platform_output.commands.iter().any(|c| { matches!(c, OutputCommand::CopyText(text) if text == "Name\tScore\nAda\t42\n") })
        );
    }
}

#[test]
fn programmatic_copy_does_not_write_to_the_system_clipboard() {
    let calls = Rc::new(RefCell::new(0));
    let received = calls.clone();
    let mut h = harness(Services {
        copy_html: Some(Box::new(move |_, _| {
            *received.borrow_mut() += 1;
            Ok(())
        })),
        ..Default::default()
    });
    let copied = h.state_mut().run("edit.copy", json!({})).unwrap();
    assert!(copied.get("html").is_none(), "HTML is only built when requested");
    let copied = h.state_mut().run("edit.copy", json!({"html": true})).unwrap();
    assert!(copied["html"].is_string());
    assert_eq!(*calls.borrow(), 0);
    assert!(!h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(_))));
}

#[test]
fn pasting_reads_the_clipboard_html_for_the_numbers_behind_the_text() {
    // #257: currency text from another spreadsheet stays a number when the host offers the HTML.
    let mut h = harness(Services {
        paste_html: Some(Box::new(|| Ok(Some(r#"<table><tr><td x:num="10000">Rp10,000.00</td></tr></table>"#.to_string())))),
        ..Default::default()
    });
    h.state_mut().run("selection.set", json!({"cell": "D5"})).unwrap();
    h.input_mut().events.push(Event::Paste("Rp10,000.00".into()));
    h.run_steps(2);
    let value = h.state().session.active().and_then(|d| d.wb.active().map(|s| s.value(localsheets_engine::core::CellRef::new(4, 3))));
    assert_eq!(value, Some(localsheets_engine::core::Value::number(10000.0)));
}

#[test]
fn copying_multiple_areas_copies_lined_up_areas_and_explains_the_rest() {
    // Issue #348: lined-up areas copy as one block; others get Excel's message instead of nothing.
    let mut h = harness(Services::default());
    h.state_mut().session.execute("selection.set", json!({"range": "B1:B2,A1:A2"})).unwrap();
    h.input_mut().events.push(Event::Copy);
    h.step();
    assert!(h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(text) if text == "Name\tScore\nAda\t42\n")));
    assert!(h.state().message.is_none());
    assert_eq!(h.state().session.clipboard.as_ref().map(|c| c.areas.len()), Some(2));

    h.state_mut().session.execute("selection.set", json!({"range": "A1,B2"})).unwrap();
    h.input_mut().events.push(Event::Copy);
    h.step();
    assert!(!h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(_))));
    assert_eq!(h.state().message.as_ref().map(|(_, text)| text.as_str()), Some("This action won't work on multiple selections."));
    assert_eq!(h.state().session.clipboard.as_ref().map(|c| c.areas.len()), Some(2), "the earlier copy stays");
}

#[test]
fn enter_pastes_the_copied_cells_and_ends_copy_mode() {
    // #845: with the marching ants showing, Enter pastes into the selection and cancels the copy.
    let mut h = harness(Services::default());
    h.input_mut().events.push(Event::Copy);
    h.step();
    h.state_mut().run("selection.set", json!({"cell": "D5"})).unwrap();
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    let value = |r, c| h.state().session.active().and_then(|d| d.wb.active().map(|s| s.value(localsheets_engine::core::CellRef::new(r, c))));
    assert_eq!(value(4, 3), Some(localsheets_engine::core::Value::text("Name")));
    assert_eq!(value(5, 4), Some(localsheets_engine::core::Value::number(42.0)));
    assert!(h.state().session.clipboard.is_none(), "the marching ants are gone");
    assert_eq!(h.state().session.active().map(|d| d.selection.active.a1()), Some("D5".to_string()), "Enter does not also move down");

    // Copy mode is over: the next Enter just moves.
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().session.active().map(|d| d.selection.active.a1()), Some("D6".to_string()));
}

#[test]
fn clicking_the_ribbon_paste_button_or_its_menu_does_not_freeze() {
    // #273: a click on Paste deadlocked the UI thread (a click-state query inside the egui context
    // lock), so the frame never returned. Run the clicks on a worker and fail on a timeout instead of
    // hanging the test run if that comes back.
    let (done, finished) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let cell = value_at;
        let mut h = harness(Services::default());
        h.state_mut().run("edit.copy", json!({"range": "A1:B2"})).unwrap();
        h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
        // No host clipboard here (as on the web): Local Sheets's own copy is pasted.
        h.get_by_role_and_label(Role::Button, "Paste").click();
        h.run_steps(3);
        assert_eq!(cell(&h, "D4"), Some(Value::from("Name")));
        assert_eq!(cell(&h, "E5"), Some(Value::number(42.0)));

        // The secondary click opens the paste options menu; its items paste too.
        h.state_mut().run("selection.set", json!({"cell": "G1"})).unwrap();
        h.get_by_role_and_label(Role::Button, "Paste").click_secondary();
        h.run_steps(3);
        h.get_by_label("Paste Values").click();
        h.run_steps(3);
        assert_eq!(cell(&h, "G1"), Some(Value::from("Name")));
        assert_eq!(cell(&h, "H2"), Some(Value::number(42.0)));
        let _ = done.send(());
    });
    match finished.recv_timeout(std::time::Duration::from_secs(60)) {
        Ok(()) => assert!(worker.join().is_ok()),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            if let Err(panic) = worker.join() {
                std::panic::resume_unwind(panic);
            }
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("clicking Paste froze the UI thread"),
    }
}

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn value_at(h: &Harness, a1: &str) -> Option<Value> {
    let at = localsheets_engine::core::CellRef::parse(a1).unwrap();
    h.state().session.active().and_then(|d| d.wb.active().map(|s| s.value(at)))
}

/// A host clipboard holding `text`, and how many times the app read it.
fn system_clipboard(text: &str) -> (Rc<RefCell<(String, usize)>>, Services) {
    let clipboard = Rc::new(RefCell::new((text.to_string(), 0)));
    let read = clipboard.clone();
    let services = Services {
        paste_text: Some(Box::new(move || {
            let mut clipboard = read.borrow_mut();
            clipboard.1 += 1;
            Ok(Some(clipboard.0.clone()))
        })),
        ..Default::default()
    };
    (clipboard, services)
}

#[test]
fn ribbon_paste_pastes_the_system_clipboard_like_cmd_v() {
    // Text copied in another app: the Paste button pastes it, as Cmd/Ctrl+V does.
    let (clipboard, services) = system_clipboard("x\t1\r\ny\t2\r\n");
    let mut h = harness(services);
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    h.get_by_role_and_label(Role::Button, "Paste").click();
    h.run_steps(2);
    assert_eq!(clipboard.borrow().1, 1, "one clipboard read per click");
    assert_eq!(value_at(&h, "D4"), Some(Value::from("x")));
    assert_eq!(value_at(&h, "E4"), Some(Value::number(1.0)));
    assert_eq!(value_at(&h, "D5"), Some(Value::from("y")));
    assert_eq!(value_at(&h, "E5"), Some(Value::number(2.0)));
    assert!(h.state().message.is_none(), "{:?}", h.state().message);

    // The clipboard text is Local Sheets's own copy: the copy is pasted with its formulas.
    h.state_mut().run("cell.set", json!({"cell": "A3", "input": "=B2*2"})).unwrap();
    let copied = h.state_mut().run("edit.copy", json!({"range": "A3"})).unwrap();
    clipboard.borrow_mut().0 = copied["text"].as_str().unwrap().to_string();
    h.state_mut().run("selection.set", json!({"cell": "B9"})).unwrap();
    h.get_by_role_and_label(Role::Button, "Paste").click();
    h.run_steps(2);
    let sh = h.state().session.active().unwrap().wb.active().unwrap();
    assert_eq!(sh.cell(CellRef::parse("B9").unwrap()).unwrap().formula.as_ref().unwrap().text, "C8*2");

    // The text that was there at the copy is gone: the clipboard was emptied, or got something without text, after it.
    clipboard.borrow_mut().0.clear();
    h.state_mut().run("selection.set", json!({"cell": "B12"})).unwrap();
    h.get_by_role_and_label(Role::Button, "Paste").click();
    h.run_steps(2);
    assert_eq!(value_at(&h, "B12"), Some(Value::Empty), "the older copy is not pasted");
    assert_eq!(h.state().message.as_ref().map(|(_, text)| text.as_str()), Some("Nothing to paste."));
}

#[test]
fn paste_menu_items_paste_the_system_clipboard() {
    let (clipboard, services) = system_clipboard("from menu");
    let mut h = harness(services);
    let ribbon = h.get_by_role_and_label(Role::Button, "Paste").rect();
    let click_menu_paste = |h: &Harness| h.get_all_by_role_and_label(Role::Button, "Paste").find(|n| n.rect() != ribbon).unwrap().click();

    // Home › Paste options menu › Paste.
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    h.get_by_role_and_label(Role::Button, "Paste").click_secondary();
    h.run_steps(2);
    click_menu_paste(&h);
    h.run_steps(2);
    assert_eq!(value_at(&h, "D4"), Some(Value::from("from menu")));

    // The cell's context menu › Paste.
    clipboard.borrow_mut().0 = "from cell menu".into();
    h.state_mut().run("selection.set", json!({"cell": "F6"})).unwrap();
    let app = h.state();
    let sh = app.session.active().unwrap().wb.active().unwrap();
    let geo = grid::Geo::new(sh, app.grid.rect.unwrap(), app.view().scroll);
    let pos = geo.cell_rect(sh, CellRef::parse("F6").unwrap()).center();
    h.input_mut().events.push(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    assert!(h.state().grid.context_menu.is_some());
    click_menu_paste(&h);
    h.run_steps(2);
    assert_eq!(value_at(&h, "F6"), Some(Value::from("from cell menu")));
    assert_eq!(clipboard.borrow().1, 2);
}

fn press(h: &mut Harness, key: egui::Key) {
    for pressed in [true, false] {
        h.input_mut().events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        if pressed && key != egui::Key::F10 {
            h.input_mut().events.push(Event::Text(key.name().to_ascii_lowercase()));
        }
    }
    h.run_steps(2);
}

#[test]
fn keytip_copy_and_cut_reach_the_system_clipboard_and_ribbon_paste_pastes_them() {
    // Home › Copy / Cut by keytip (Alt or F10, H, C / X) is the ribbon button: the host clipboard
    // gets the copy, and Paste pastes it rather than older text from another app.
    for (letter, cut) in [(egui::Key::C, false), (egui::Key::X, true)] {
        let (clipboard, mut services) = system_clipboard("stale text from earlier");
        let host = clipboard.clone();
        services.copy_html = Some(Box::new(move |_, text| {
            host.borrow_mut().0 = text.to_string();
            Ok(())
        }));
        let mut h = harness(services);
        for key in [egui::Key::F10, egui::Key::H, letter] {
            press(&mut h, key);
        }
        assert_eq!(h.state().session.clipboard.as_ref().map(|c| c.cut), Some(cut), "{letter:?}");
        assert_eq!(clipboard.borrow().0, "Name\tScore\nAda\t42\n", "{letter:?} publishes to the system clipboard");

        h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
        h.get_by_role_and_label(Role::Button, "Paste").click();
        h.run_steps(2);
        assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")), "{letter:?}");
        assert_eq!(value_at(&h, "E5"), Some(Value::number(42.0)), "{letter:?}");
    }
}

#[test]
fn ribbon_paste_prefers_a_programmatic_copy_until_other_text_is_copied() {
    // A control-channel or MCP copy leaves the system clipboard alone. Its older text must not
    // win over the copy; text copied in another app afterwards must.
    let (clipboard, services) = system_clipboard("stale text from earlier");
    let mut h = harness(services);
    h.state_mut().run("edit.copy", json!({"range": "A1:B2"})).unwrap();
    assert_eq!(clipboard.borrow().0, "stale text from earlier", "the system clipboard is untouched");
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    h.get_by_role_and_label(Role::Button, "Paste").click();
    h.run_steps(2);
    assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")));
    assert_eq!(value_at(&h, "E5"), Some(Value::number(42.0)));

    clipboard.borrow_mut().0 = "copied elsewhere\t7".into();
    h.state_mut().run("selection.set", json!({"cell": "G1"})).unwrap();
    h.get_by_role_and_label(Role::Button, "Paste").click();
    h.run_steps(2);
    assert_eq!(value_at(&h, "G1"), Some(Value::from("copied elsewhere")));
    assert_eq!(value_at(&h, "H1"), Some(Value::number(7.0)));
}

fn has_formula(h: &Harness, a1: &str) -> bool {
    let at = CellRef::parse(a1).unwrap();
    h.state().session.active().and_then(|d| d.wb.active().and_then(|s| s.cell(at)).map(|c| c.formula.is_some())).unwrap_or(false)
}

/// Close the "Nothing to paste." alert so the ribbon takes clicks again.
fn dismiss(h: &mut Harness) {
    h.state_mut().message = None;
    h.state_mut().toast = None;
    h.run_steps(2);
}

fn click_paste(h: &mut Harness) {
    h.get_by_role_and_label(Role::Button, "Paste").click();
    h.run_steps(2);
}

#[test]
fn a_pasted_ribbon_cut_is_not_pasted_again_from_the_system_clipboard() {
    // Excel pastes a cut once. After the move, the cut's text is still on the system clipboard:
    // a second Paste must not write it over the moved block (formulas would become values).
    let (clipboard, mut services) = system_clipboard("stale text from earlier");
    let host = clipboard.clone();
    services.copy_html = Some(Box::new(move |_, text| {
        host.borrow_mut().0 = text.to_string();
        Ok(())
    }));
    let mut h = harness(services);
    h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
    h.state_mut().run("selection.set", json!({"range": "A1:B3"})).unwrap();
    h.run_steps(2);
    for key in [egui::Key::F10, egui::Key::H, egui::Key::X] {
        press(&mut h, key);
    }
    assert_eq!(clipboard.borrow().0, "Name\tScore\nAda\t42\n\t84\n", "the cut is published");
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    click_paste(&mut h);
    assert_eq!(value_at(&h, "E6"), Some(Value::number(84.0)));
    assert!(has_formula(&h, "E6"), "the cut moves the formula");

    click_paste(&mut h);
    assert!(has_formula(&h, "E6"), "a second Paste leaves the moved formula alone");
    assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")));
    assert!(h.state().toast.is_some() || h.state().message.is_some(), "Paste reports there is nothing to paste");

    // Text copied in another app afterwards still pastes.
    dismiss(&mut h);
    clipboard.borrow_mut().0 = "copied elsewhere\t7".into();
    h.state_mut().run("selection.set", json!({"cell": "H1"})).unwrap();
    click_paste(&mut h);
    assert_eq!(value_at(&h, "H1"), Some(Value::from("copied elsewhere")));
    assert_eq!(value_at(&h, "I1"), Some(Value::number(7.0)));
}

#[test]
fn a_pasted_programmatic_cut_does_not_paste_the_older_system_clipboard_text() {
    // A control-channel or MCP cut leaves the system clipboard alone; once the cut has been
    // pasted, the text that was there before it must not land on the moved data.
    let (clipboard, services) = system_clipboard("stale");
    let mut h = harness(services);
    h.state_mut().run("edit.cut", json!({"range": "A1:B2"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    click_paste(&mut h);
    assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")));

    click_paste(&mut h);
    assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")), "the moved data stays");
    assert_eq!(value_at(&h, "E5"), Some(Value::number(42.0)));

    dismiss(&mut h);
    clipboard.borrow_mut().0 = "copied elsewhere".into();
    click_paste(&mut h);
    assert_eq!(value_at(&h, "D4"), Some(Value::from("copied elsewhere")), "newer external text pastes");
}

#[test]
fn the_paste_keytip_pastes_the_system_clipboard_like_the_paste_button() {
    // Alt/F10, H, V, P is Home › Paste: it pastes text copied in another app.
    let (_clipboard, services) = system_clipboard("external\t7");
    let mut h = harness(services);
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    for key in [egui::Key::F10, egui::Key::H, egui::Key::V, egui::Key::P] {
        press(&mut h, key);
    }
    assert_eq!(value_at(&h, "D4"), Some(Value::from("external")));
    assert_eq!(value_at(&h, "E4"), Some(Value::number(7.0)));
    assert!(h.state().toast.is_none() && h.state().message.is_none());
}

#[test]
fn cmd_v_after_a_pasted_cut_does_not_paste_the_cut_text_again() {
    // Cmd/Ctrl+V hands the app the system clipboard's text, which still holds the cut after the
    // move. Excel pastes a cut once: the second Cmd/Ctrl+V must leave the moved formulas alone.
    let mut h = harness(Services::default());
    h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
    h.state_mut().run("selection.set", json!({"range": "A1:B3"})).unwrap();
    h.input_mut().events.push(Event::Cut);
    h.step();
    let text = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .expect("the cut is published");
    h.run_steps(2);
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    h.input_mut().events.push(Event::Paste(text.clone()));
    h.run_steps(2);
    assert!(has_formula(&h, "E6"), "the cut moves the formula");

    // The host may hand the text back with CRLF line endings.
    h.input_mut().events.push(Event::Paste(text.replace('\n', "\r\n")));
    h.run_steps(2);
    assert!(has_formula(&h, "E6"), "a second Cmd/Ctrl+V leaves the moved formula alone");
    assert_eq!(value_at(&h, "E6"), Some(Value::number(84.0)));
    assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")));
    assert!(h.state().toast.is_some() || h.state().message.is_some(), "Paste reports there is nothing to paste");
}

#[test]
fn the_cut_text_pastes_again_once_the_clipboard_has_held_other_text() {
    // Once other text has been pasted, the clipboard has moved on from the cut: the same text
    // copied again later (from another app, or a cell editor) is a new copy and pastes.
    let mut h = harness(Services::default());
    h.state_mut().run("selection.set", json!({"cell": "A1"})).unwrap();
    h.input_mut().events.push(Event::Cut);
    h.step();
    let text = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .expect("the cut is published");
    h.run_steps(2);
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    h.input_mut().events.push(Event::Paste(text.clone()));
    h.run_steps(2);
    assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")), "the cut moves A1");
    h.state_mut().run("selection.set", json!({"cell": "G1"})).unwrap();
    h.input_mut().events.push(Event::Paste("other".into()));
    h.run_steps(2);
    assert_eq!(value_at(&h, "G1"), Some(Value::from("other")));
    h.state_mut().run("selection.set", json!({"cell": "H1"})).unwrap();
    h.input_mut().events.push(Event::Paste(text.replace('\n', "\r\n")));
    h.run_steps(2);
    assert_eq!(value_at(&h, "H1"), Some(Value::from("Name")), "the same text copied afresh pastes");
}

/// The floating pictures on the active sheet: (anchor cell, width, height, mime).
fn pictures(h: &Harness) -> Vec<(String, f32, f32, String)> {
    let sh = h.state().session.active().unwrap().wb.active().unwrap();
    sh.images.iter().map(|i| (i.anchor.cell.a1(), i.anchor.width, i.anchor.height, i.mime.clone())).collect()
}

#[test]
fn cmd_v_with_a_picture_on_the_clipboard_inserts_it_at_the_active_cell() {
    // A screenshot or a browser image: the clipboard has pixels and no text (#699, #3018, #3182).
    let mut h = harness(Services::default());
    h.state_mut().run("selection.set", json!({"cell": "C5"})).unwrap();
    let image = egui::ColorImage::new([4, 3], vec![egui::Color32::from_rgb(200, 30, 30); 12]);
    h.input_mut().events.push(Event::PasteImage(std::sync::Arc::new(image)));
    h.run_steps(2);
    assert!(h.state().message.is_none(), "{:?}", h.state().message);
    assert_eq!(pictures(&h), vec![("C5".to_string(), 4.0, 3.0, "image/png".to_string())]);
    let sh = h.state().session.active().unwrap().wb.active().unwrap();
    let png = image::load_from_memory(&sh.images[0].data).unwrap().to_rgba8();
    assert_eq!(png.get_pixel(3, 2).0, [200, 30, 30, 255], "the pixels survive the PNG round trip");

    // One undo step removes it.
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert!(pictures(&h).is_empty());
}

#[test]
fn a_malformed_clipboard_picture_is_refused_without_inserting() {
    let mut h = harness(Services::default());
    let mut image = egui::ColorImage::new([4, 3], vec![egui::Color32::WHITE; 12]);
    image.pixels.truncate(5);
    h.input_mut().events.push(Event::PasteImage(std::sync::Arc::new(image)));
    h.run_steps(2);
    assert!(pictures(&h).is_empty());
    assert!(h.state().message.is_some(), "the user is told the paste failed");

    dismiss(&mut h);
    h.input_mut().events.push(Event::PasteImage(std::sync::Arc::new(egui::ColorImage::new([0, 0], Vec::new()))));
    h.run_steps(2);
    assert!(pictures(&h).is_empty());

    // Wider than the 16384-pixel limit: refused before its pixels are copied.
    dismiss(&mut h);
    let wide = egui::ColorImage::new([20_000, 1], vec![egui::Color32::WHITE; 20_000]);
    h.input_mut().events.push(Event::PasteImage(std::sync::Arc::new(wide)));
    h.run_steps(2);
    assert!(pictures(&h).is_empty());
    let message = format!("{:?}", h.state().message);
    assert!(message.contains("too large"), "{message}");
}

#[test]
fn ribbon_paste_pastes_a_clipboard_picture_when_there_is_no_text() {
    let reads = Rc::new(RefCell::new(0));
    let count = reads.clone();
    let (_, mut services) = system_clipboard("");
    services.paste_image = Some(Box::new(move || {
        *count.borrow_mut() += 1;
        Some(image::RgbaImage::from_pixel(5, 2, image::Rgba([0, 0, 255, 255])))
    }));
    let mut h = harness(services);
    h.state_mut().run("selection.set", json!({"cell": "B7"})).unwrap();
    click_paste(&mut h);
    assert_eq!(*reads.borrow(), 1);
    assert_eq!(pictures(&h), vec![("B7".to_string(), 5.0, 2.0, "image/png".to_string())]);
}

#[test]
fn ribbon_paste_prefers_clipboard_text_over_a_picture() {
    let (_, mut services) = system_clipboard("words");
    services.paste_image = Some(Box::new(|| Some(image::RgbaImage::new(1, 1))));
    let mut h = harness(services);
    h.state_mut().run("selection.set", json!({"cell": "D2"})).unwrap();
    click_paste(&mut h);
    assert_eq!(value_at(&h, "D2"), Some(Value::from("words")));
    assert!(pictures(&h).is_empty());
}

/// Ctrl on Windows and Linux sets both `ctrl` and `command`.
const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

/// A paste shortcut as `egui-winit` sends it when the clipboard has neither text nor a picture (S5 in
/// `libs/egui/PATCHES.md`): the key, pressed again `repeats` times while it is held, and its release.
fn paste_key(h: &mut Harness, key: egui::Key, modifiers: Modifiers, repeats: usize) {
    let event = |pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
    h.input_mut().events.push(Event::ModifiersChanged(modifiers));
    for _ in 0..=repeats {
        h.input_mut().events.push(event(true));
        h.run_steps(2);
    }
    h.input_mut().events.push(event(false));
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

fn undo_steps(h: &Harness) -> usize {
    h.state().session.active().unwrap().undo.len()
}

/// A folder of this call alone: the tests of one binary can run together in one process.
fn temp_folder() -> std::path::PathBuf {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("localsheets-copied-files-{}-{call}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A host clipboard with no text and no picture, only `files`, and how many times the app read them.
fn copied_files(files: Vec<std::path::PathBuf>) -> (Rc<RefCell<usize>>, Services) {
    let (_, mut services) = system_clipboard("");
    let reads = Rc::new(RefCell::new(0));
    let count = reads.clone();
    services.paste_files = Some(Box::new(move || {
        *count.borrow_mut() += 1;
        files.clone()
    }));
    (reads, services)
}

#[test]
fn ctrl_v_of_copied_picture_files_inserts_them_once() {
    let folder = temp_folder();
    let (first, notes, second) = (folder.join("first.png"), folder.join("notes.txt"), folder.join("second.PNG"));
    image::RgbaImage::new(4, 3).save(&first).unwrap();
    std::fs::write(&notes, "words").unwrap();
    image::RgbaImage::new(5, 2).save(&second).unwrap();
    for (key, modifiers) in [(egui::Key::V, CTRL), (egui::Key::Insert, Modifiers::SHIFT), (egui::Key::Paste, Modifiers::NONE)] {
        let (reads, services) = copied_files(vec![first.clone(), notes.clone(), second.clone()]);
        let mut h = harness(services);
        h.state_mut().run("selection.set", json!({"cell": "C5"})).unwrap();
        let undo = undo_steps(&h);
        paste_key(&mut h, key, modifiers, 3);
        assert_eq!(said(&h), Some("Files left out because they are not PNG or JPEG pictures: 1."), "{key:?}");
        let png = || "image/png".to_string();
        // The second one a cell away: it does not hide the first.
        assert_eq!(pictures(&h), vec![("C5".to_string(), 4.0, 3.0, png()), ("D6".to_string(), 5.0, 2.0, png())], "{key:?}");
        assert_eq!((*reads.borrow(), undo_steps(&h)), (1, undo + 2), "{key:?}: once, however long it is held");
        assert_eq!(h.state().session.active().unwrap().wb.active().unwrap().images[0].alt, "first.png");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn only_the_press_of_a_paste_shortcut_pastes_copied_files() {
    let folder = temp_folder();
    let picture = folder.join("picture.png");
    image::RgbaImage::new(4, 3).save(&picture).unwrap();
    let (reads, services) = copied_files(vec![picture]);
    let mut h = harness(services);
    for modifiers in [Modifiers::NONE, Modifiers { shift: true, ..CTRL }] {
        paste_key(&mut h, egui::Key::V, modifiers, 1);
    }
    h.input_mut().events.push(Event::Key { key: egui::Key::V, physical_key: Some(egui::Key::V), pressed: false, repeat: false, modifiers: CTRL });
    h.run_steps(2);
    // In a cell being typed the shortcut is the text field's, which has nothing to paste.
    h.key_press(egui::Key::F2);
    h.run_steps(3);
    assert!(h.state().editor.is_some());
    paste_key(&mut h, egui::Key::V, CTRL, 1);
    assert!(h.state().editor.is_some(), "still typing");
    assert_eq!((*reads.borrow(), pictures(&h).len()), (0, 0));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn an_old_copy_is_not_pasted_when_the_clipboard_no_longer_has_it() {
    // The cells were copied here, and then something else took their place on the clipboard, or emptied it.
    let folder = temp_folder();
    let (notes, fake) = (folder.join("notes.txt"), folder.join("fake.png"));
    std::fs::write(&notes, "words").unwrap();
    std::fs::write(&fake, "no picture").unwrap();
    for (files, said) in [
        (Vec::new(), "Nothing to paste."),
        (vec![notes.clone()], "Nothing to paste."),
        (vec![fake.clone()], "The picture fake.png can't be read. Nothing was pasted."),
    ] {
        for by_key in [true, false] {
            let (clipboard, mut services) = system_clipboard("");
            let host = clipboard.clone();
            services.copy_html = Some(Box::new(move |_, text| {
                host.borrow_mut().0 = text.to_string();
                Ok(())
            }));
            let there = files.clone();
            services.paste_files = Some(Box::new(move || there.clone()));
            let mut h = harness(services);
            h.input_mut().events.push(Event::Copy);
            h.run_steps(2);
            assert_eq!(clipboard.borrow().0, "Name\tScore\nAda\t42\n", "the copy is published");
            clipboard.borrow_mut().0.clear();
            h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
            let undo = undo_steps(&h);
            if by_key {
                paste_key(&mut h, egui::Key::V, CTRL, 3);
            } else {
                click_paste(&mut h);
            }
            let what = format!("{files:?}, by key: {by_key}");
            assert_eq!(h.state().message.as_ref().map(|(_, text)| text.as_str()), Some(said), "{what}");
            assert_eq!((value_at(&h, "D4"), undo_steps(&h)), (Some(Value::Empty), undo), "{what}");
            assert!(pictures(&h).is_empty(), "{what}");
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn ctrl_v_pastes_the_cells_copied_here_once() {
    let formula = |h: &Harness| {
        let sh = h.state().session.active().unwrap().wb.active().unwrap();
        sh.cell(CellRef::parse("D5").unwrap()).and_then(|c| c.formula.as_ref()).map(|f| f.text.clone())
    };
    // Copied with Ctrl+C: the clipboard has their text, which comes with Ctrl+V. It is this copy, so the formula goes in.
    let mut h = harness(Services::default());
    h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "B3"})).unwrap();
    h.input_mut().events.push(Event::Copy);
    h.step();
    let commands = h.output().platform_output.commands.clone();
    let text = commands.iter().find_map(|c| if let OutputCommand::CopyText(text) = c { Some(text.clone()) } else { None }).unwrap();
    h.run_steps(2);
    h.state_mut().run("selection.set", json!({"cell": "D5"})).unwrap();
    let undo = undo_steps(&h);
    h.input_mut().events.extend([Event::ModifiersChanged(CTRL), Event::Paste(text), Event::ModifiersChanged(Modifiers::NONE)]);
    h.run_steps(2);
    assert_eq!((formula(&h).as_deref(), undo_steps(&h)), (Some("D4*2"), undo + 1));

    // Copied by a script, which leaves the clipboard alone, with nothing there: Ctrl+V comes as the key.
    let (_, services) = copied_files(Vec::new());
    let mut h = harness(services);
    h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
    h.state_mut().run("edit.copy", json!({"range": "B3"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "D5"})).unwrap();
    let undo = undo_steps(&h);
    paste_key(&mut h, egui::Key::V, CTRL, 3);
    assert_eq!((formula(&h).as_deref(), undo_steps(&h)), (Some("D4*2"), undo + 1));
}

/// A host clipboard with text, which Local Sheets's copies go to, and `files` once it has no text.
fn shared_clipboard(text: &str, files: Vec<std::path::PathBuf>) -> (Rc<RefCell<(String, usize)>>, Services) {
    let (clipboard, mut services) = system_clipboard(text);
    let host = clipboard.clone();
    services.copy_html = Some(Box::new(move |_, text| {
        host.borrow_mut().0 = text.to_string();
        Ok(())
    }));
    services.paste_files = Some(Box::new(move || files.clone()));
    (clipboard, services)
}

fn active_cell(h: &Harness) -> String {
    h.state().session.active().unwrap().selection.active.a1()
}

/// What the message box says.
fn said(h: &Harness) -> Option<&str> {
    h.state().message.as_ref().map(|(_, text)| text.as_str())
}

#[test]
fn enter_does_not_paste_cells_that_something_copied_since_has_replaced() {
    let folder = temp_folder();
    let picture = folder.join("picture.png");
    image::RgbaImage::new(4, 3).save(&picture).unwrap();
    for event in [Event::Copy, Event::Cut] {
        for text in ["outside", ""] {
            let (clipboard, services) = shared_clipboard("", vec![picture.clone()]);
            let mut h = harness(services);
            h.input_mut().events.push(event.clone());
            h.run_steps(2);
            // Another program copies a text, or the file manager a picture file, and it is pasted here.
            clipboard.borrow_mut().0 = text.into();
            h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
            if text.is_empty() {
                paste_key(&mut h, egui::Key::V, CTRL, 0);
            } else {
                h.input_mut().events.push(Event::Paste(text.into()));
                h.run_steps(2);
            }
            let what = format!("{event:?}, then {text:?}");
            let pasted = if text.is_empty() { Value::Empty } else { Value::from(text) };
            assert_eq!((value_at(&h, "D4"), pictures(&h).len()), (Some(pasted.clone()), usize::from(text.is_empty())), "{what}");
            assert!(h.state().session.clipboard.is_some(), "{what}: the border still shows");
            let undo = undo_steps(&h);
            h.key_press(egui::Key::Enter);
            h.run_steps(2);
            assert_eq!(value_at(&h, "D4"), Some(pasted), "{what}: what was pasted stays");
            assert_eq!((value_at(&h, "E5"), undo_steps(&h)), (Some(Value::Empty), undo), "{what}");
            assert_eq!(value_at(&h, "A1"), Some(Value::from("Name")), "{what}: a cut does not move the cells");
            assert!(h.state().session.clipboard.is_none(), "{what}: the border is gone");
            assert_eq!(active_cell(&h), "D5", "{what}: Enter moves down");
            assert_eq!(said(&h), None, "{what}");
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn enter_pastes_the_copied_cells_while_they_are_the_last_copy() {
    for by_script in [false, true] {
        let (clipboard, services) = shared_clipboard("older text", Vec::new());
        let mut h = harness(services);
        if by_script {
            h.state_mut().run("edit.copy", json!({"range": "A1:B2"})).unwrap();
            assert_eq!(clipboard.borrow().0, "older text");
        } else {
            h.input_mut().events.push(Event::Copy);
            h.run_steps(2);
            // The system gives the text back with its own line breaks.
            let text = clipboard.borrow().0.replace('\n', "\r\n");
            clipboard.borrow_mut().0 = text;
        }
        h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")), "by a script: {by_script}");
        assert_eq!(value_at(&h, "E5"), Some(Value::number(42.0)), "by a script: {by_script}");
        assert!(h.state().session.clipboard.is_none(), "by a script: {by_script}");
    }
}

#[test]
fn a_copy_published_as_plain_text_is_pasted_only_while_it_is_there() {
    // The rich copy fails, and the text goes out through egui.
    let (clipboard, mut services) = system_clipboard("older text");
    services.copy_html = Some(Box::new(|_, _| Err(CopyError::Other("clipboard unavailable".into()))));
    let mut h = harness(services);
    h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "B3"})).unwrap();
    h.input_mut().events.push(Event::Copy);
    h.step();
    let commands = h.output().platform_output.commands.clone();
    let text = commands.iter().find_map(|c| if let OutputCommand::CopyText(text) = c { Some(text.clone()) } else { None }).unwrap();
    h.run_steps(2);
    clipboard.borrow_mut().0 = text;
    h.state_mut().run("selection.set", json!({"cell": "D5"})).unwrap();
    click_paste(&mut h);
    assert!(has_formula(&h, "D5"), "the clipboard has this copy");

    clipboard.borrow_mut().0.clear();
    h.state_mut().run("selection.set", json!({"cell": "F8"})).unwrap();
    paste_key(&mut h, egui::Key::V, CTRL, 0);
    assert_eq!((value_at(&h, "F8"), said(&h)), (Some(Value::Empty), Some("Nothing to paste.")));
}

#[test]
fn a_cut_that_is_no_longer_on_the_clipboard_moves_nothing() {
    let (clipboard, services) = shared_clipboard("", Vec::new());
    let mut h = harness(services);
    h.input_mut().events.push(Event::Cut);
    h.run_steps(2);
    clipboard.borrow_mut().0.clear();
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    let undo = undo_steps(&h);
    paste_key(&mut h, egui::Key::V, CTRL, 0);
    assert_eq!(said(&h), Some("Nothing to paste."));
    assert_eq!((value_at(&h, "A1"), value_at(&h, "D4"), undo_steps(&h)), (Some(Value::from("Name")), Some(Value::Empty), undo));
}

#[test]
fn ctrl_v_over_a_dialog_pastes_nothing_on_the_sheet() {
    let folder = temp_folder();
    let picture = folder.join("picture.png");
    image::RgbaImage::new(4, 3).save(&picture).unwrap();
    let (reads, services) = copied_files(vec![picture]);
    let mut h = harness(services);
    h.state_mut().open_dialog("formatCells", json!({"tab": "Font"}));
    h.run_steps(4);
    paste_key(&mut h, egui::Key::V, CTRL, 1);
    assert!(h.state().dialog.is_some());
    assert_eq!((*reads.borrow(), pictures(&h).len()), (0, 0));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn copied_picture_files_go_in_together_or_not_at_all() {
    let folder = temp_folder();
    let (good, other) = (folder.join("good.png"), folder.join("other.jpg"));
    image::RgbaImage::new(4, 3).save(&good).unwrap();
    image::RgbImage::new(5, 2).save(&other).unwrap();
    let (bad, large, gone, directory) = (folder.join("bad.png"), folder.join("large.png"), folder.join("gone.png"), folder.join("folder.png"));
    std::fs::write(&bad, "no picture").unwrap();
    // One byte over what the engine takes, and a real picture where it starts.
    std::fs::copy(&good, &large).unwrap();
    std::fs::OpenOptions::new().write(true).open(&large).unwrap().set_len(64 * 1024 * 1024 + 1).unwrap();
    std::fs::create_dir(&directory).unwrap();
    for (middle, message) in [
        (bad, "The picture bad.png can't be read. Nothing was pasted."),
        (large, "The picture large.png is larger than 64 MB. Nothing was pasted."),
        (gone, "The picture gone.png can't be read. Nothing was pasted."),
        (directory, "The picture folder.png can't be read. Nothing was pasted."),
    ] {
        let (_, services) = copied_files(vec![good.clone(), middle, other.clone()]);
        let mut h = harness(services);
        let undo = undo_steps(&h);
        paste_key(&mut h, egui::Key::V, CTRL, 0);
        assert_eq!(said(&h), Some(message));
        assert_eq!((pictures(&h).len(), undo_steps(&h)), (0, undo), "{message}");
    }
    // Without the bad one, both go in, once however long the key is held.
    let (_, services) = copied_files(vec![good, other]);
    let mut h = harness(services);
    paste_key(&mut h, egui::Key::V, CTRL, 3);
    assert_eq!(said(&h), None);
    let types: Vec<String> = pictures(&h).into_iter().map(|(_, _, _, mime)| mime).collect();
    assert_eq!(types, ["image/png", "image/jpeg"]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_paste_of_many_files_says_how_many_it_left_out() {
    let folder = temp_folder();
    let picture = folder.join("picture.png");
    image::RgbaImage::new(4, 3).save(&picture).unwrap();
    let mut files = vec![picture; 23];
    files.extend([folder.join("notes.txt"), folder.join("book.xlsx")]);
    let (_, services) = copied_files(files);
    let mut h = harness(services);
    paste_key(&mut h, egui::Key::V, CTRL, 0);
    assert_eq!(pictures(&h).len(), 20);
    let expected = "Files left out because they are not PNG or JPEG pictures: 2.\nPictures left out because one paste takes at most 20: 3.";
    assert_eq!(said(&h), Some(expected));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn copied_picture_files_are_refused_on_a_protected_sheet() {
    let folder = temp_folder();
    let picture = folder.join("picture.png");
    image::RgbaImage::new(4, 3).save(&picture).unwrap();
    let (_, services) = copied_files(vec![picture.clone(), picture]);
    let mut h = harness(services);
    h.state_mut().run("review.protectSheet", json!({})).unwrap();
    h.run_steps(2);
    let undo = undo_steps(&h);
    paste_key(&mut h, egui::Key::V, CTRL, 0);
    assert_eq!(said(&h), Some("The cell or chart you're trying to change is on a protected sheet."));
    assert_eq!((pictures(&h).len(), undo_steps(&h)), (0, undo));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn cells_copied_by_a_macro_are_the_last_copy() {
    for copied_before in [false, true] {
        for by_enter in [true, false] {
            let (clipboard, services) = shared_clipboard("older text", Vec::new());
            let mut h = harness(services);
            let steps = json!([{"command": "edit.copy", "params": {"range": "B1:B2"}}]);
            h.state_mut().run("macro.save", json!({"macro": {"name": "Copy", "steps": steps}})).unwrap();
            if copied_before {
                h.input_mut().events.push(Event::Copy);
                h.run_steps(2);
            }
            let there = clipboard.borrow().0.clone();
            h.state_mut().run("macro.run", json!({"name": "Copy"})).unwrap();
            assert_eq!(clipboard.borrow().0, there, "a macro leaves the system clipboard alone");
            h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
            if by_enter {
                h.key_press(egui::Key::Enter);
                h.run_steps(2);
            } else {
                click_paste(&mut h);
            }
            let what = format!("copied before: {copied_before}, by Enter: {by_enter}");
            assert_eq!((value_at(&h, "D4"), value_at(&h, "D5")), (Some(Value::from("Score")), Some(Value::number(42.0))), "{what}");
        }
    }
}

#[test]
fn a_cut_waits_for_a_busy_clipboard() {
    // Another program has the clipboard open when Enter or Paste asks what is there.
    for by_enter in [true, false] {
        let busy = Rc::new(RefCell::new(false));
        let now = busy.clone();
        let (_, mut services) = shared_clipboard("", Vec::new());
        let mut read = services.paste_text.take().unwrap();
        services.paste_text = Some(Box::new(move || if *now.borrow() { Err(ClipboardBusy) } else { read() }));
        let mut h = harness(services);
        h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
        h.state_mut().run("selection.set", json!({"range": "A1:B3"})).unwrap();
        h.input_mut().events.push(Event::Cut);
        h.run_steps(2);
        h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
        let paste = |h: &mut Harness| {
            if by_enter {
                h.key_press(egui::Key::Enter);
                h.run_steps(2);
            } else {
                click_paste(h);
            }
        };
        *busy.borrow_mut() = true;
        paste(&mut h);
        assert_eq!(said(&h), Some("Another program is using the clipboard. Try again."), "by Enter: {by_enter}");
        assert_eq!((value_at(&h, "D4"), active_cell(&h)), (Some(Value::Empty), "D4".to_string()), "by Enter: {by_enter}");
        assert!(h.state().session.clipboard.is_some(), "by Enter: {by_enter}: the border stays");

        *busy.borrow_mut() = false;
        dismiss(&mut h);
        paste(&mut h);
        assert!(has_formula(&h, "E6"), "by Enter: {by_enter}: the cells move, formulas and all");
        assert_eq!(value_at(&h, "A1"), Some(Value::Empty), "by Enter: {by_enter}");
    }
}

/// A host clipboard that counts its changes, as Windows does.
#[derive(Default)]
struct Counted {
    text: String,
    html: Option<String>,
    changes: u32,
    /// Another program has it open when its HTML is read.
    html_busy: bool,
    /// Another program has it open all the time.
    held: bool,
}

impl Counted {
    /// Another program copies `text`.
    fn copy_elsewhere(&mut self, text: &str) {
        self.changes += 1;
        self.text = text.to_string();
        self.html = Some(format!("<table><tr><td>{text}</td></tr></table>"));
    }

    /// A clipboard manager or a remote desktop writes what is there again.
    fn write_again(&mut self) {
        self.changes += 1;
    }
}

fn counted_clipboard(text: &str) -> (Rc<RefCell<Counted>>, Services) {
    let clipboard = Rc::new(RefCell::new(Counted { text: text.to_string(), changes: 7, ..Default::default() }));
    let [published, plain, rich, count] = [(); 4].map(|()| clipboard.clone());
    let services = Services {
        copy_html: Some(Box::new(move |html, text| {
            let mut clipboard = published.borrow_mut();
            if clipboard.held {
                return Err(CopyError::Busy);
            }
            clipboard.copy_elsewhere(text);
            clipboard.html = Some(html.to_string());
            Ok(())
        })),
        paste_text: Some(Box::new(move || if plain.borrow().held { Err(ClipboardBusy) } else { Ok(Some(plain.borrow().text.clone())) })),
        paste_html: Some(Box::new(
            move || if rich.borrow().html_busy || rich.borrow().held { Err(ClipboardBusy) } else { Ok(rich.borrow().html.clone()) },
        )),
        clipboard_count: Some(Box::new(move || Some(count.borrow().changes))),
        ..Default::default()
    };
    (clipboard, services)
}

/// The ways to paste over the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Key,
    Button,
    Enter,
}

const WAYS: [Way; 3] = [Way::Key, Way::Button, Way::Enter];

fn paste_by(h: &mut Harness, way: Way, clipboard: &Rc<RefCell<Counted>>) {
    match way {
        // What can't be read comes as the key alone.
        Way::Key if clipboard.borrow().held => paste_key(h, egui::Key::V, CTRL, 0),
        Way::Key => {
            let text = clipboard.borrow().text.clone();
            h.input_mut().events.push(Event::Paste(text));
            h.run_steps(2);
        }
        Way::Button => click_paste(h),
        Way::Enter => {
            h.key_press(egui::Key::Enter);
            h.run_steps(2);
        }
    }
}

/// B3 shows 84, from a formula, and is copied or cut. Then D4 is the active cell.
fn copy_the_formula(h: &mut Harness, event: Event) {
    h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "B3"})).unwrap();
    h.input_mut().events.push(event);
    h.run_steps(2);
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
}

#[test]
fn the_same_text_copied_elsewhere_is_not_the_cells_copied_here() {
    for event in [Event::Copy, Event::Cut] {
        for by_key in [true, false] {
            let (clipboard, services) = counted_clipboard("");
            let mut h = harness(services);
            copy_the_formula(&mut h, event.clone());
            clipboard.borrow_mut().copy_elsewhere("84");
            if by_key {
                h.input_mut().events.push(Event::Paste("84".into()));
                h.run_steps(2);
            } else {
                click_paste(&mut h);
            }
            let what = format!("{event:?}, by key: {by_key}");
            assert_eq!((value_at(&h, "D4"), has_formula(&h, "D4")), (Some(Value::number(84.0)), false), "{what}: the text");
            assert!(has_formula(&h, "B3"), "{what}: the cell stays where it was");
            assert_eq!(said(&h), None, "{what}");

            // And once more: it is no cut, which pastes once.
            h.state_mut().run("selection.set", json!({"cell": "F6"})).unwrap();
            click_paste(&mut h);
            assert_eq!(value_at(&h, "F6"), Some(Value::number(84.0)), "{what}");
        }
    }
}

#[test]
fn enter_does_not_move_a_cut_cell_after_the_same_text_was_copied_elsewhere() {
    let (clipboard, services) = counted_clipboard("");
    let mut h = harness(services);
    copy_the_formula(&mut h, Event::Cut);
    clipboard.borrow_mut().copy_elsewhere("84");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert!(has_formula(&h, "B3"));
    assert_eq!((value_at(&h, "D4"), active_cell(&h)), (Some(Value::Empty), "D5".to_string()), "a plain Enter");
    assert!(h.state().session.clipboard.is_none());
}

#[test]
fn a_pasted_cut_is_not_the_same_text_copied_elsewhere_later() {
    let (clipboard, services) = counted_clipboard("");
    let mut h = harness(services);
    copy_the_formula(&mut h, Event::Cut);
    click_paste(&mut h);
    assert!(has_formula(&h, "D4") && !has_formula(&h, "B3"), "the cell moved");
    h.state_mut().run("selection.set", json!({"cell": "F6"})).unwrap();
    click_paste(&mut h);
    assert_eq!((value_at(&h, "F6"), said(&h)), (Some(Value::Empty), Some("Nothing to paste.")));
    dismiss(&mut h);
    clipboard.borrow_mut().copy_elsewhere("84");
    click_paste(&mut h);
    assert_eq!((value_at(&h, "F6"), said(&h)), (Some(Value::number(84.0)), None));
}

#[test]
fn the_cells_copied_here_are_pasted_while_the_clipboard_has_not_changed() {
    for by_script in [true, false] {
        let (_, services) = counted_clipboard("older text");
        let mut h = harness(services);
        if by_script {
            h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
            h.state_mut().run("edit.copy", json!({"range": "B3"})).unwrap();
            h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
        } else {
            copy_the_formula(&mut h, Event::Copy);
        }
        click_paste(&mut h);
        assert!(has_formula(&h, "D4"), "by a script: {by_script}");
        h.state_mut().run("selection.set", json!({"cell": "D5"})).unwrap();
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert!(has_formula(&h, "D5"), "by a script: {by_script}");
    }
}

#[test]
fn a_script_s_copy_gives_way_to_the_same_text_copied_again_elsewhere() {
    let (clipboard, services) = counted_clipboard("older text");
    let mut h = harness(services);
    h.state_mut().run("edit.copy", json!({"range": "B2"})).unwrap();
    clipboard.borrow_mut().copy_elsewhere("older text");
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    click_paste(&mut h);
    assert_eq!(value_at(&h, "D4"), Some(Value::from("older text")));
}

/// Runs the command `id` from the search.
fn run_from_the_search(h: &mut Harness, id: &str) {
    h.state_mut().open_dialog("commandSearch", json!({}));
    h.run_steps(4);
    h.input_mut().events.push(Event::Text(id.into()));
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
}

#[test]
fn copy_cut_and_paste_from_the_search_use_the_system_clipboard() {
    for (id, cut) in [("edit.copy", false), ("edit.cut", true)] {
        let (clipboard, services) = shared_clipboard("older text", Vec::new());
        let mut h = harness(services);
        run_from_the_search(&mut h, id);
        assert!(h.state().dialog.is_none(), "{id}");
        assert_eq!(h.state().session.clipboard.as_ref().map(|copy| copy.cut), Some(cut), "{id}");
        assert_eq!(clipboard.borrow().0, "Name\tScore\nAda\t42\n", "{id}");

        clipboard.borrow_mut().0 = "copied elsewhere".into();
        h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
        run_from_the_search(&mut h, "edit.paste");
        assert_eq!(value_at(&h, "D4"), Some(Value::from("copied elsewhere")), "{id}");
        assert_eq!((value_at(&h, "A1"), said(&h)), (Some(Value::from("Name")), None), "{id}");
    }
}

#[test]
fn paste_special_from_the_search_asks_what_to_paste() {
    let (_, services) = shared_clipboard("", Vec::new());
    let mut h = harness(services);
    h.input_mut().events.push(Event::Copy);
    h.run_steps(2);
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    run_from_the_search(&mut h, "edit.pasteSpecial");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("pasteSpecial"));
    assert_eq!(value_at(&h, "D4"), Some(Value::Empty), "nothing before the answer");
}

#[test]
fn a_macro_that_copies_the_same_cells_again_makes_a_new_copy() {
    let (clipboard, services) = shared_clipboard("", Vec::new());
    let mut h = harness(services);
    let steps = json!([{"command": "edit.copy", "params": {"range": "A1:B2"}}]);
    h.state_mut().run("macro.save", json!({"macro": {"name": "Copy", "steps": steps}})).unwrap();
    h.input_mut().events.push(Event::Copy);
    h.run_steps(2);
    clipboard.borrow_mut().0 = "copied elsewhere".into();
    h.state_mut().run("macro.run", json!({"name": "Copy"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    click_paste(&mut h);
    assert_eq!((value_at(&h, "D4"), value_at(&h, "E5")), (Some(Value::from("Name")), Some(Value::number(42.0))));
}

#[test]
fn a_copy_that_another_program_writes_again_is_still_the_cells_copied_here() {
    for event in [Event::Copy, Event::Cut] {
        for way in WAYS {
            let (clipboard, services) = counted_clipboard("");
            let mut h = harness(services);
            copy_the_formula(&mut h, event.clone());
            clipboard.borrow_mut().write_again();
            paste_by(&mut h, way, &clipboard);
            let (what, cut) = (format!("{event:?}, by {way:?}"), event == Event::Cut);
            assert!(has_formula(&h, "D4"), "{what}: the cell, not its text");
            assert_eq!(has_formula(&h, "B3"), !cut, "{what}: a cut moves");
            assert_eq!(said(&h), None, "{what}");
            if !cut || way == Way::Enter {
                continue;
            }

            // Written again after the cut was pasted, it is still that cut, which pastes once.
            clipboard.borrow_mut().write_again();
            h.state_mut().run("selection.set", json!({"cell": "F6"})).unwrap();
            paste_by(&mut h, way, &clipboard);
            assert_eq!((value_at(&h, "F6"), said(&h)), (Some(Value::Empty), Some("Nothing to paste.")), "{what}");
        }
    }
}

#[test]
fn a_copy_written_again_waits_for_a_busy_clipboard() {
    for event in [Event::Copy, Event::Cut] {
        for way in WAYS {
            let (clipboard, services) = counted_clipboard("");
            let mut h = harness(services);
            copy_the_formula(&mut h, event.clone());
            clipboard.borrow_mut().write_again();
            clipboard.borrow_mut().html_busy = true;
            paste_by(&mut h, way, &clipboard);
            let what = format!("{event:?}, by {way:?}");
            assert_eq!(said(&h), Some("Another program is using the clipboard. Try again."), "{what}");
            assert_eq!((value_at(&h, "D4"), active_cell(&h)), (Some(Value::Empty), "D4".to_string()), "{what}");
            assert!(h.state().session.clipboard.is_some(), "{what}: the border stays");

            clipboard.borrow_mut().html_busy = false;
            dismiss(&mut h);
            paste_by(&mut h, way, &clipboard);
            assert!(has_formula(&h, "D4"), "{what}");
        }
    }
}

#[test]
fn each_copy_has_a_mark_of_its_own_that_no_paste_shows() {
    let (clipboard, services) = counted_clipboard("");
    let mut h = harness(services);
    let mut marks = Vec::new();
    for event in [Event::Copy, Event::Copy, Event::Cut] {
        h.input_mut().events.push(event);
        h.run_steps(2);
        let clipboard = clipboard.borrow();
        assert_eq!(clipboard.text, "Name\tScore\nAda\t42\n");
        let html = clipboard.html.as_deref().unwrap();
        let (mark, table) = html.split_once("-->").unwrap();
        let id = mark.strip_prefix("<!--localsheets-copy:").unwrap();
        assert!(id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()), "{id}");
        assert!(table.starts_with("<table") && !table.contains("localsheets"));
        marks.push(id.to_string());
    }
    marks.sort();
    marks.dedup();
    assert_eq!(marks.len(), 3);

    // Pasted in another window of the app, which reads the HTML too.
    let (text, html) = (clipboard.borrow().text.clone(), clipboard.borrow().html.clone());
    let mut other = harness(Services { paste_html: Some(Box::new(move || Ok(html.clone()))), ..Default::default() });
    other.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    other.input_mut().events.push(Event::Paste(text));
    other.run_steps(2);
    let pasted = ["D4", "E4", "D5", "E5"].map(|cell| value_at(&other, cell).unwrap());
    assert_eq!(pasted, [Value::from("Name"), Value::from("Score"), Value::from("Ada"), Value::number(42.0)]);
}

#[test]
fn a_script_s_copy_does_not_go_by_the_mark_of_the_copy_before() {
    let (clipboard, services) = counted_clipboard("");
    let mut h = harness(services);
    h.input_mut().events.push(Event::Copy);
    h.run_steps(2);
    h.state_mut().run("edit.copy", json!({"range": "B2"})).unwrap();
    clipboard.borrow_mut().write_again();
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    click_paste(&mut h);
    assert_eq!(value_at(&h, "D4"), Some(Value::from("Name")), "what the clipboard has");
}

const COPIED_SINCE: &str = "Something else was copied after the cells. Copy the cells again to paste them this way.";

/// Picks `label` in the menu of the ribbon's Paste.
fn paste_menu(h: &mut Harness, label: &str) {
    h.get_by_role_and_label(Role::Button, "Paste").click_secondary();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn the_paste_menu_pastes_the_cells_only_while_they_are_the_last_copy() {
    const LABELS: [&str; 5] = ["Paste Values", "Paste Formulas", "Paste Formatting", "Transpose", "Paste Link"];
    for label in LABELS {
        for counted in [true, false] {
            let what = format!("{label}, with a count: {counted}");
            let (clipboard, mut services) = counted_clipboard("");
            if !counted {
                services.clipboard_count = None;
            }
            let mut h = harness(services);
            copy_the_formula(&mut h, Event::Copy);
            clipboard.borrow_mut().write_again();
            paste_menu(&mut h, label);
            assert_eq!(said(&h), None, "{what}");
            assert_eq!(value_at(&h, "D4") == Some(Value::Empty), label == "Paste Formatting", "{what}: the cells");
            let undo = undo_steps(&h);

            clipboard.borrow_mut().copy_elsewhere("x");
            h.state_mut().run("selection.set", json!({"cell": "F6"})).unwrap();
            paste_menu(&mut h, label);
            if label == "Paste Values" {
                assert_eq!((value_at(&h, "F6"), said(&h)), (Some(Value::from("x")), None), "{what}");
            } else {
                assert_eq!((value_at(&h, "F6"), said(&h)), (Some(Value::Empty), Some(COPIED_SINCE)), "{what}");
                assert_eq!(undo_steps(&h), undo, "{what}");
            }
        }
    }
}

#[test]
fn the_dialogs_that_paste_cells_do_it_only_while_they_are_the_last_copy() {
    for (dialog, option, pasted) in
        [("pasteSpecial", "Formulas (F)", None), ("pasteSpecial", "Values (V)", Some("x")), ("insertPaste", "Shift cells down", None)]
    {
        let (clipboard, services) = counted_clipboard("");
        let mut h = harness(services);
        copy_the_formula(&mut h, Event::Copy);
        h.state_mut().open_dialog(dialog, json!({}));
        h.run_steps(4);
        // Copied with the dialog open already.
        clipboard.borrow_mut().copy_elsewhere("x");
        h.get_by_label(option).click();
        h.run_steps(3);
        h.get_by_label_contains("OK").click();
        h.run_steps(3);
        let expected = pasted.map_or(Value::Empty, Value::from);
        assert_eq!(value_at(&h, "D4"), Some(expected), "{dialog}, {option}");
        assert_eq!(said(&h), pasted.is_none().then_some(COPIED_SINCE), "{dialog}, {option}");
    }
}

#[test]
fn a_refused_paste_link_does_not_make_the_next_ok_a_link() {
    let (clipboard, services) = counted_clipboard("");
    let mut h = harness(services);
    copy_the_formula(&mut h, Event::Copy);
    h.state_mut().open_dialog("pasteSpecial", json!({}));
    h.run_steps(4);
    clipboard.borrow_mut().copy_elsewhere("x");
    h.get_by_label("Paste Link").click();
    h.run_steps(3);
    assert_eq!((value_at(&h, "D4"), said(&h)), (Some(Value::Empty), Some(COPIED_SINCE)));
    dismiss(&mut h);
    h.get_by_label("Values (V)").click();
    h.run_steps(3);
    h.get_by_label_contains("OK").click();
    h.run_steps(3);
    assert_eq!((value_at(&h, "D4"), said(&h)), (Some(Value::from("x")), None));
}

#[test]
fn insert_copied_cells_is_refused_after_another_copy_but_not_to_a_script() {
    let (clipboard, services) = counted_clipboard("");
    let mut h = harness(services);
    h.state_mut().run("selection.set", json!({"range": "1:1"})).unwrap();
    h.input_mut().events.push(Event::Copy);
    h.run_steps(2);
    h.state_mut().run("selection.set", json!({"cell": "A2"})).unwrap();
    clipboard.borrow_mut().copy_elsewhere("x");
    // As the menus of the grid and of its headers run it, and the search.
    h.state_mut().run_or_alert("home.insertCopiedCells", json!({}));
    assert_eq!((value_at(&h, "A2"), said(&h)), (Some(Value::from("Ada")), Some(COPIED_SINCE)));
    dismiss(&mut h);
    h.state_mut().run("home.insertCopiedCells", json!({})).unwrap();
    assert_eq!((value_at(&h, "A2"), value_at(&h, "A3")), (Some(Value::from("Name")), Some(Value::from("Ada"))));
}

#[test]
fn a_paste_of_cells_from_the_menu_waits_for_a_busy_clipboard() {
    let (clipboard, services) = counted_clipboard("");
    let mut h = harness(services);
    copy_the_formula(&mut h, Event::Copy);
    clipboard.borrow_mut().write_again();
    clipboard.borrow_mut().html_busy = true;
    paste_menu(&mut h, "Paste Formulas");
    assert_eq!((value_at(&h, "D4"), said(&h)), (Some(Value::Empty), Some("Another program is using the clipboard. Try again.")));
    clipboard.borrow_mut().html_busy = false;
    dismiss(&mut h);
    paste_menu(&mut h, "Paste Formulas");
    assert!(has_formula(&h, "D4"));
}

const BUSY: &str = "Another program is using the clipboard. Try again.";

/// B3 is copied or cut while another program has the clipboard open, which has an older text. The message is closed.
fn copy_the_formula_while_held(event: Event, counted: bool) -> (Rc<RefCell<Counted>>, Harness) {
    let (clipboard, mut services) = counted_clipboard("older text");
    if !counted {
        services.clipboard_count = None;
    }
    let mut h = harness(services);
    clipboard.borrow_mut().held = true;
    copy_the_formula(&mut h, event);
    assert_eq!(said(&h), Some(BUSY), "told at once");
    dismiss(&mut h);
    (clipboard, h)
}

#[test]
fn a_copy_that_finds_the_clipboard_busy_says_so_and_pastes_its_cells_here() {
    for event in [Event::Copy, Event::Cut] {
        for way in WAYS {
            for (counted, still_held) in [(true, true), (true, false), (false, false)] {
                let what = format!("{event:?}, by {way:?}, counted: {counted}, still held: {still_held}");
                let (clipboard, mut h) = copy_the_formula_while_held(event.clone(), counted);
                clipboard.borrow_mut().held = still_held;
                paste_by(&mut h, way, &clipboard);
                assert_eq!((has_formula(&h, "D4"), said(&h)), (true, None), "{what}: the cell, not the older text");
                assert_eq!(has_formula(&h, "B3"), event == Event::Copy, "{what}: a cut moves");

                // A cut pastes once, and Enter ends a copy: what is there is still the older text.
                clipboard.borrow_mut().held = false;
                h.state_mut().run("selection.set", json!({"cell": "F6"})).unwrap();
                paste_by(&mut h, if way == Way::Enter { Way::Key } else { way }, &clipboard);
                if event == Event::Copy && way != Way::Enter {
                    assert_eq!((has_formula(&h, "F6"), said(&h)), (true, None), "{what}");
                } else {
                    assert_eq!((value_at(&h, "F6"), said(&h)), (Some(Value::Empty), Some("Nothing to paste.")), "{what}");
                }

                // What is copied later in another program wins.
                dismiss(&mut h);
                clipboard.borrow_mut().copy_elsewhere("outside");
                h.state_mut().run("selection.set", json!({"cell": "H8"})).unwrap();
                paste_by(&mut h, Way::Key, &clipboard);
                assert_eq!((value_at(&h, "H8"), said(&h)), (Some(Value::from("outside")), None), "{what}");
            }
        }
    }
}

#[test]
fn what_is_copied_elsewhere_after_a_refused_copy_wins() {
    // The older text copied again is a new copy too.
    for text in ["outside", "older text"] {
        for event in [Event::Copy, Event::Cut] {
            for way in WAYS {
                let what = format!("{event:?}, by {way:?}, {text}");
                let (clipboard, mut h) = copy_the_formula_while_held(event.clone(), true);
                clipboard.borrow_mut().held = false;
                clipboard.borrow_mut().copy_elsewhere(text);
                paste_by(&mut h, way, &clipboard);
                let pasted = if way == Way::Enter { Value::Empty } else { Value::from(text) };
                assert_eq!((value_at(&h, "D4"), said(&h)), (Some(pasted), None), "{what}");
                assert!(has_formula(&h, "B3"), "{what}: the cell stays where it was");
            }
        }
    }
}

#[test]
fn a_refused_copy_that_has_ended_does_not_bring_the_older_text_back() {
    let insert_row: fn(&mut Harness) = |h| {
        h.state_mut().run("home.insertRows", json!({"rows": "2"})).unwrap();
    };
    let escape: fn(&mut Harness) = |h| press(h, egui::Key::Escape);
    let by_key: fn(&mut Harness, &Rc<RefCell<Counted>>) = |h, clipboard| paste_by(h, Way::Key, clipboard);
    let by_button: fn(&mut Harness, &Rc<RefCell<Counted>>) = |h, clipboard| paste_by(h, Way::Button, clipboard);
    let values: fn(&mut Harness, &Rc<RefCell<Counted>>) = |h, _| paste_menu(h, "Paste Values");
    for (end, ended_by) in [(insert_row, "a row inserted"), (escape, "Esc")] {
        for (paste, way) in [(by_key, "key"), (by_button, "button"), (values, "Paste Values")] {
            let what = format!("{ended_by}, {way}");
            let (clipboard, mut h) = copy_the_formula_while_held(Event::Copy, true);
            clipboard.borrow_mut().held = false;
            end(&mut h);
            h.run_steps(2);
            assert!(h.state().session.clipboard.is_none(), "{what}: the copy has ended");
            paste(&mut h, &clipboard);
            assert_eq!((value_at(&h, "D4"), said(&h)), (Some(Value::Empty), Some("Nothing to paste.")), "{what}");
            dismiss(&mut h);
            clipboard.borrow_mut().copy_elsewhere("outside");
            paste(&mut h, &clipboard);
            assert_eq!((value_at(&h, "D4"), said(&h)), (Some(Value::from("outside")), None), "{what}");
        }
    }
}

#[test]
fn a_refused_cut_waits_when_nothing_tells_what_was_there() {
    // Without a count, and held still: neither pasted nor lost.
    for way in WAYS {
        let (clipboard, mut h) = copy_the_formula_while_held(Event::Cut, false);
        paste_by(&mut h, way, &clipboard);
        assert_eq!((value_at(&h, "D4"), said(&h)), (Some(Value::Empty), Some(BUSY)), "{way:?}");
        assert!(has_formula(&h, "B3") && h.state().session.clipboard.is_some(), "{way:?}");
    }
}

#[test]
fn a_refused_copy_is_pasted_in_place_of_an_older_picture() {
    for by_key in [true, false] {
        let (clipboard, mut services) = counted_clipboard("");
        services.paste_image = Some(Box::new(|| Some(image::RgbaImage::new(5, 2))));
        let mut h = harness(services);
        clipboard.borrow_mut().held = true;
        copy_the_formula(&mut h, Event::Copy);
        dismiss(&mut h);
        clipboard.borrow_mut().held = false;
        let paste = |h: &mut Harness| {
            if by_key {
                let image = egui::ColorImage::new([5, 2], vec![egui::Color32::WHITE; 10]);
                h.input_mut().events.push(Event::PasteImage(std::sync::Arc::new(image)));
                h.run_steps(2);
            } else {
                click_paste(h);
            }
        };
        paste(&mut h);
        assert_eq!((has_formula(&h, "D4"), pictures(&h).len()), (true, 0), "by key: {by_key}");
        // A picture copied after the cells.
        clipboard.borrow_mut().write_again();
        paste(&mut h);
        assert_eq!(pictures(&h).len(), 1, "by key: {by_key}");
    }
}

#[test]
fn a_refused_copy_is_pasted_by_the_commands_that_take_cells() {
    for still_held in [true, false] {
        let (clipboard, mut h) = copy_the_formula_while_held(Event::Copy, true);
        clipboard.borrow_mut().held = still_held;
        paste_menu(&mut h, "Paste Values");
        assert_eq!((value_at(&h, "D4"), has_formula(&h, "D4"), said(&h)), (Some(Value::number(84.0)), false, None), "still held: {still_held}");
        h.state_mut().run("selection.set", json!({"cell": "F6"})).unwrap();
        h.state_mut().open_dialog("pasteSpecial", json!({}));
        h.run_steps(4);
        h.get_by_label("Formulas (F)").click();
        h.run_steps(3);
        h.get_by_label_contains("OK").click();
        h.run_steps(3);
        assert_eq!((has_formula(&h, "F6"), said(&h)), (true, None), "still held: {still_held}");
        h.state_mut().run("selection.set", json!({"cell": "B1"})).unwrap();
        h.state_mut().run_or_alert("home.insertCopiedCells", json!({"shift": "down"}));
        assert_eq!((has_formula(&h, "B1"), value_at(&h, "B2"), said(&h)), (true, Some(Value::from("Score")), None), "still held: {still_held}");
    }
}

#[test]
fn every_way_to_copy_says_that_the_clipboard_is_busy() {
    let keytip: fn(&mut Harness) = |h| [egui::Key::F10, egui::Key::H, egui::Key::X].into_iter().for_each(|key| press(h, key));
    let ribbon: fn(&mut Harness) = |h| {
        // The small icon beside Paste, which has no name to find it by.
        let pos = h.get_by_role_and_label(Role::Button, "Paste").rect().right_top() + egui::vec2(20.0, 11.0);
        h.input_mut().events.push(Event::PointerMoved(pos));
        for pressed in [true, false] {
            h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(2);
        }
    };
    let search: fn(&mut Harness) = |h| run_from_the_search(h, "edit.cut");
    let cell_menu: fn(&mut Harness) = |h| {
        let app = h.state();
        let sh = app.session.active().unwrap().wb.active().unwrap();
        let geo = grid::Geo::new(sh, app.grid.rect.unwrap(), app.view().scroll);
        let pos = geo.cell_rect(sh, CellRef::parse("A1").unwrap()).center();
        h.input_mut().events.push(Event::PointerMoved(pos));
        for pressed in [true, false] {
            h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(2);
        }
        h.get_by_role_and_label(Role::Button, "Cut").click();
    };
    for (way, cut) in [("keytip", keytip), ("ribbon", ribbon), ("search", search), ("cell menu", cell_menu)] {
        let (clipboard, services) = counted_clipboard("older text");
        let mut h = harness(services);
        clipboard.borrow_mut().held = true;
        cut(&mut h);
        h.run_steps(3);
        assert_eq!(said(&h), Some(BUSY), "{way}");
        dismiss(&mut h);
        clipboard.borrow_mut().held = false;
        h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
        paste_by(&mut h, Way::Key, &clipboard);
        assert_eq!((value_at(&h, "D4"), value_at(&h, "A1")), (Some(Value::from("Name")), Some(Value::Empty)), "{way}");
    }
}

/// Whether the last frame gave egui a text to copy.
fn copied_by_egui(h: &Harness) -> bool {
    h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(_)))
}

#[test]
fn a_copy_as_plain_text_counts_only_when_it_went_out() {
    for rich in [true, false] {
        for (held, went) in [(true, false), (false, false), (false, true)] {
            let what = format!("rich: {rich}, held: {held}, went: {went}");
            let (clipboard, mut services) = counted_clipboard("older text");
            // The host can't publish HTML, or the cells are too many for it.
            services.copy_html = None;
            if rich {
                services.copy_html = Some(Box::new(|_, _| Err(CopyError::Other("no HTML".into()))));
            }
            let mut h = harness(services);
            h.state_mut().run("cell.set", json!({"cell": "B3", "input": "=B2*2"})).unwrap();
            h.state_mut().run("selection.set", json!({"cell": "B3"})).unwrap();
            clipboard.borrow_mut().held = held;
            h.input_mut().events.push(Event::Copy);
            h.step();
            assert_eq!((copied_by_egui(&h), said(&h)), (!held, held.then_some(BUSY)), "{what}");
            h.run_steps(2);
            dismiss(&mut h);
            clipboard.borrow_mut().held = false;
            if went {
                clipboard.borrow_mut().copy_elsewhere("84");
            }
            h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
            paste_by(&mut h, Way::Key, &clipboard);
            assert!(has_formula(&h, "D4"), "{what}: the cell");
            clipboard.borrow_mut().copy_elsewhere("outside");
            h.state_mut().run("selection.set", json!({"cell": "F6"})).unwrap();
            paste_by(&mut h, Way::Key, &clipboard);
            assert_eq!(value_at(&h, "F6"), Some(Value::from("outside")), "{what}");
        }
    }
}

#[test]
fn ctrl_v_after_a_script_s_copy_does_not_paste_the_older_text() {
    for counted in [true, false] {
        let (clipboard, mut services) = counted_clipboard("older text");
        if !counted {
            services.clipboard_count = None;
        }
        let mut h = harness(services);
        h.state_mut().run("edit.copy", json!({"range": "B2"})).unwrap();
        h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
        paste_by(&mut h, Way::Key, &clipboard);
        assert_eq!(value_at(&h, "D4"), Some(Value::number(42.0)), "counted: {counted}");
        clipboard.borrow_mut().copy_elsewhere("outside");
        paste_by(&mut h, Way::Key, &clipboard);
        assert_eq!(value_at(&h, "D4"), Some(Value::from("outside")), "counted: {counted}");
    }
}
