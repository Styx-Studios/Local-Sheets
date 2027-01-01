use super::editor::list_key;
use super::geo::Geo;
use super::menus::is_checkbox;
use super::{CellRef, Drag, Sheet, SheetApp, json};

/// Under a modal of the shared libraries (the offer of an update) no key is the grid's: Tab walks the
/// card, and typing must not change a cell nobody sees.
fn under_a_modal(ctx: &egui::Context, resp: &egui::Response) -> bool {
    let modal = crate::widgets::modal_open(ctx);
    if modal {
        resp.surrender_focus();
    }
    modal
}

/// Something else on the screen owns the keyboard. An open filter menu does even when a click inside it left
/// focus on nothing (#1516). So do the fill menu (its Esc closes it, not the copy) and the right-drag that opens
/// it (an arrow key would move the selection the menu fills from), and a question.
fn taken(app: &SheetApp) -> bool {
    app.asks() || app.grid.filter_menu.is_some() || app.grid.fill_menu.is_some() || matches!(app.grid.drag, Drag::Fill { menu: true, .. })
}

/// A key without Ctrl or Cmd, or the text it types.
fn plain(event: &egui::Event) -> bool {
    match event {
        egui::Event::Key { key, modifiers: m, .. } => !(m.ctrl || m.command || is_paste_key(*key, *m)),
        egui::Event::Text(_) => true,
        _ => false,
    }
}

/// Whether `key` with `m` is the plain Paste shortcut: Cmd/Ctrl+V, Shift+Insert or the Paste key. Not
/// Ctrl+Alt+V, which is Paste Special.
fn is_paste_key(key: egui::Key, m: egui::Modifiers) -> bool {
    match key {
        egui::Key::V => m.command_only(),
        egui::Key::Insert => m.shift_only(),
        egui::Key::Paste => true,
        _ => false,
    }
}

/// Copy, Cut and Paste. Whether `event` was one of them.
fn clipboard_event(app: &mut SheetApp, ctx: &egui::Context, event: &egui::Event) -> bool {
    match event {
        egui::Event::Copy => app.copy_to_clipboard(ctx, "edit.copy"),
        egui::Event::Cut => app.copy_to_clipboard(ctx, "edit.cut"),
        egui::Event::Paste(text) => app.paste_external(text.clone()),
        // A picture with no text on the clipboard (a screenshot, a browser image) is pasted as
        // a floating picture at the active cell, as Excel does.
        egui::Event::PasteImage(image) => app.paste_color_image(image),
        // With neither there, the shortcut comes as its key: copied files, or nothing. Once, however
        // long it is held.
        egui::Event::Key { key, pressed: true, repeat, modifiers, .. } if is_paste_key(*key, *modifiers) => {
            if !repeat {
                app.paste_from_clipboard();
            }
        }
        _ => return false,
    }
    true
}

/// Whether another widget has the keyboard. Focus left on an editor that no longer exists goes back to the grid.
fn other_focus(ctx: &egui::Context, resp: &egui::Response, editing: bool) -> bool {
    let stale = [egui::Id::unique("localsheets.cell_editor"), egui::Id::unique("localsheets.formula_bar"), crate::text_box::editor_id()];
    let left_behind = |id: &egui::Id| !editing && stale.contains(id);
    if ctx.memory(|m| m.focused()).as_ref().is_some_and(left_behind) {
        resp.request_focus();
    }
    ctx.memory(|m| m.focused()).is_some_and(|id| id != resp.id && !left_behind(&id))
}

/// Grid keyboard handling when no text field has focus.
pub(super) fn keyboard(app: &mut SheetApp, ctx: &egui::Context, resp: &egui::Response, geo: &Geo, sh: &Sheet) {
    let editing = app.editor.is_some() || app.text_box_editor.is_some();
    let other_focus = other_focus(ctx, resp, editing);
    if under_a_modal(ctx, resp) || editing || other_focus || taken(app) {
        return;
    }
    if ctx.memory(|m| m.focused()).is_none() {
        resp.request_focus();
    }
    // The grid owns arrows, Tab and Escape (egui would otherwise move focus between widgets).
    ctx.memory_mut(|m| {
        m.set_focus_lock_filter(resp.id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })
    });
    let events = ctx.input(|i| i.events.clone());
    // A shortcut key that also types a character (Shift+Space sends Text(" ")) must not start an edit.
    let shortcut_pressed = events.iter().any(|e| {
        matches!(e, egui::Event::Key { pressed: true, modifiers: m, key, .. }
            if !m.alt && (m.ctrl || m.command || (m.shift && *key == egui::Key::Space)))
    });
    let page = ((geo.cells.height() / geo.z) / sh.default_row_height).floor().max(1.0) as i64;
    // Alt shortcuts type their character too on Windows and Linux (Alt+= sends Text("=")): once
    // a shortcut ran, that text must not start an edit over what it just did.
    let mut shortcut_ran = false;
    for ev in events {
        // A key of this pass put up a question: the ones after it are not the grid's any more.
        if app.asks() {
            return;
        }
        // Under a menu a plain key is nobody's: it neither types over the cell nor deletes it. A character is
        // the cell's again when it closes the list of a validation.
        let under_a_menu = plain(&ev) && crate::app_menus::any_open(app, ctx) && !list_key(app, ctx, &ev, shortcut_pressed || shortcut_ran);
        if under_a_menu || clipboard_event(app, ctx, &ev) {
            continue;
        }
        match ev {
            // PRIMARY middle-click paste belongs to egui's TextEdit; the grid has no caret to
            // insert text at, so a middle click on a cell is deliberately not a paste.
            egui::Event::MiddleClickPaste { .. } => {}
            egui::Event::Text(_) if shortcut_pressed || shortcut_ran => {}
            egui::Event::Text(text) if text.chars().all(|c| !c.is_control()) && !text.is_empty() => {
                app.begin_edit(Some(text), false);
                if let Some(ed) = app.editor.as_mut() {
                    ed.caret = ed.text.chars().count();
                }
                return;
            }
            egui::Event::Key { key, physical_key, pressed: true, modifiers: m, .. } => {
                use egui::Key;
                if crate::keymap::dispatch(app, ctx, key, physical_key, m, geo, sh) {
                    shortcut_ran = true;
                    continue;
                }
                let cmd = m.command;
                let shift = m.shift;
                let mv = |app: &mut SheetApp, dr: i64, dc: i64| {
                    let from = app.session.active().map(|d| if shift { d.selection.moving_end() } else { d.selection.active });
                    let _ = app.session.run("selection.move", json!({"dr": dr, "dc": dc, "extend": shift, "jump": cmd}));
                    app.grid.ensure_visible = true;
                    app.grid.reveal_moving_end = shift;
                    app.grid.reveal_from = from;
                };
                match key {
                    Key::ArrowUp => mv(app, -1, 0),
                    Key::ArrowDown => mv(app, 1, 0),
                    // Arrows follow the screen: on a right-to-left sheet Left goes to the next column.
                    Key::ArrowLeft => mv(app, 0, if sh.right_to_left { 1 } else { -1 }),
                    Key::ArrowRight => mv(app, 0, if sh.right_to_left { -1 } else { 1 }),
                    Key::PageDown if !cmd => mv(app, page, 0),
                    Key::PageUp if !cmd => mv(app, -page, 0),
                    Key::PageDown => app.run_or_alert("sheet.next", json!({})),
                    Key::PageUp => app.run_or_alert("sheet.previous", json!({})),
                    Key::Home if cmd => {
                        let r = sh.freeze.map(|f| f.0).unwrap_or(0);
                        let c = sh.freeze.map(|f| f.1).unwrap_or(0);
                        let _ = app.session.run("selection.set", json!({"cell": CellRef::new(r, c).a1()}));
                        app.grid.ensure_visible = true;
                    }
                    Key::End if cmd => {
                        let end = sh.used_range().map(|u| u.end).unwrap_or_default();
                        let _ = app.session.run("selection.set", json!({"cell": end.a1()}));
                        app.grid.ensure_visible = true;
                    }
                    Key::Home => {
                        let a = app.session.active().map(|d| d.selection.active).unwrap_or_default();
                        let _ = app.session.run("selection.set", json!({"cell": CellRef::new(a.row, 0).a1()}));
                        app.grid.ensure_visible = true;
                    }
                    // Excel: Enter while a copied range is marked pastes it and ends copy mode.
                    Key::Enter if !m.alt && !m.ctrl && !shift && !cmd && app.session.clipboard.is_some() => {
                        app.run_or_alert("edit.paste", json!({}));
                        app.session.clipboard = None;
                        app.grid.ensure_visible = true;
                    }
                    Key::Enter => {
                        if m.alt || m.ctrl {
                            app.begin_edit(None, false);
                        } else {
                            app.move_after_enter(if shift { -1 } else { 1 }, 0);
                        }
                    }
                    Key::Tab => app.move_after_enter(0, if shift { -1 } else { 1 }),
                    Key::F2 => app.begin_edit(None, false),
                    // With an object selected, Delete and Backspace delete it, not the cells.
                    Key::Delete if app.delete_selected_object() => {}
                    Key::Delete => app.run_or_alert("edit.clearContents", json!({})),
                    Key::Backspace if app.delete_selected_object() => {}
                    Key::Backspace => {
                        // Excel for Mac: Delete clears the cell and starts editing it.
                        app.run_or_alert("edit.clearContents", json!({}));
                        if app.session.active().is_some_and(|d| d.selection.is_single_cell()) {
                            app.begin_edit(Some(String::new()), false);
                        }
                    }
                    Key::Escape if app.selected_object.is_some() => app.selected_object = None,
                    Key::Escape => {
                        app.session.clipboard = None;
                        app.session.format_painter = None;
                    }
                    Key::Space if !cmd && !shift && is_checkbox(sh, app) => app.run_or_alert("cell.toggleCheckbox", json!({})),
                    Key::F8 if m.alt => {
                        app.open_dialog("macros", json!({}));
                    }
                    Key::F9 => app.run_or_alert("formulas.calculateNow", json!({})),
                    Key::F4 if !cmd => {}
                    // Ctrl+Shift+letter (⌘⇧letter) runs the macro with that shortcut, unless Local Sheets uses it.
                    _ if cmd && shift && !m.alt && crate::macro_ui::run_shortcut(app, key) => {}
                    _ if cmd && !crate::keymap::altgr_text(ctx, m, ctx.os() == egui::os::OperatingSystem::Mac) => {
                        crate::ribbon::shortcut(app, key, m)
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
