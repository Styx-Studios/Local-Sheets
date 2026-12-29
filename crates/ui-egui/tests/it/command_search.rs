//! Every command the search offers can be run from there, where nobody gives it parameters.

use localsheets_engine::{EngineError, Session};
use localsheets_ui_egui::{Services, SheetApp};
use serde_json::json;

use crate::common::app;
use crate::narrow_windows::filled_session;

/// The commands that end in an error about a parameter the search has no way to ask for.
#[test]
fn no_command_of_the_search_ends_in_a_missing_parameter() {
    let offered: Vec<&'static str> = localsheets_ui_egui::dialogs::searchable(&filled_session()).into_iter().map(|c| c.id).collect();
    assert!(offered.len() > 200, "{}", offered.len());
    let mut lacking = Vec::new();
    for id in offered {
        // Without a system behind it: no file is written, nothing is printed and no address is opened.
        let mut app = app(filled_session());
        app.services = Services::default();
        app.run_or_alert(id, json!({}));
        let Some((_, said)) = app.message.take() else { continue };
        // These say what the sheet lacks, not what the command does.
        if ["No precedent cells.", "No dependent cells.", "no ink stroke to convert", "no slicer on this sheet"].contains(&said.as_str()) {
            continue;
        }
        if let Err(EngineError::BadParams { msg, .. }) = filled_session().execute(id, json!({}))
            && said == msg
        {
            lacking.push(format!("{id}: {msg}"));
        }
    }
    assert!(lacking.is_empty(), "{} commands:\n{}", lacking.len(), lacking.join("\n"));
}

/// A cell with an error that comes from the one it refers to, and that another refers to.
fn session_on_an_error() -> Session {
    let mut s = filled_session();
    for (cell, input) in [("G1", "=1/0"), ("G2", "=G1+1"), ("G3", "=G2+1")] {
        s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
    }
    s.execute("selection.set", json!({"range": "G2"})).unwrap();
    s
}

fn session_in_a_pivot() -> Session {
    let mut s = filled_session();
    s.execute("insert.pivotTable", json!({"source": "Sheet1!A1:C4", "destination": "Sheet1!A12", "rows": ["Quarter"], "values": ["North"]})).unwrap();
    s.execute("selection.set", json!({"range": "A13"})).unwrap();
    s
}

/// What a command can open, say or switch without changing the workbook.
fn shown(app: &SheetApp) -> serde_json::Value {
    json!({
        "dialog": app.dialog.as_ref().map(|d| d.name()),
        "message": app.message,
        "toast": app.toast,
        "notice": app.notice.as_ref().map(|n| n.text.clone()),
        "backstage": app.backstage.as_ref().map(|b| b.page.id()),
        "pane": app.grid.pane,
        "comments": app.session.comments_pane,
        "notes": app.session.show_all_notes,
        "formula bar": app.session.prefs.formula_bar,
        "arrows": app.grid.trace.as_ref().map(|t| t.arrows.len()),
        "editing": app.editor.is_some(),
    })
}

/// A command that only answers (it is not journaled, for it changes nothing) gives its answer to agents and
/// macros. Found in the search, it has to open or say something, or the search closes and nothing happens.
#[test]
fn no_command_of_the_search_answers_where_nobody_sees() {
    let mut silent = std::collections::BTreeSet::new();
    let mut run = 0;
    for session in [filled_session, session_on_an_error, session_in_a_pivot] {
        for command in localsheets_ui_egui::dialogs::searchable(&session()) {
            let spec = localsheets_engine::cmd::find_command(command.id).unwrap();
            if spec.journal {
                continue;
            }
            run += 1;
            let mut app = app(session());
            app.services = Services::default();
            let before = shown(&app);
            app.run_or_alert(command.id, json!({}));
            if shown(&app) == before {
                silent.insert(format!("{} ({})", command.id, command.label));
            }
        }
    }
    assert!(run > 40, "{run}");
    assert!(silent.is_empty(), "{} commands:\n{}", silent.len(), silent.into_iter().collect::<Vec<_>>().join("\n"));
}

/// The arrows of the ribbon's buttons, which only the app can draw.
#[test]
fn a_trace_found_in_the_search_draws_its_arrows() {
    for (id, arrows, nothing) in [
        ("formulas.tracePrecedents", 1, "No precedent cells."),
        ("formulas.traceDependents", 1, "No dependent cells."),
        ("formulas.traceError", 1, "This cell has no error that comes from another cell."),
    ] {
        let mut app = app(session_on_an_error());
        app.run_or_alert(id, json!({}));
        assert!(app.message.is_none(), "{id}: {:?}", app.message);
        assert_eq!(app.grid.trace.as_ref().map(|t| t.arrows.len()), Some(arrows), "{id}");
        app.run_or_alert("formulas.removeArrows", json!({}));
        assert!(app.grid.trace.is_none(), "{id}");

        // A cell with nothing to trace says so.
        app.run("selection.set", json!({"range": "J20"})).unwrap();
        app.run_or_alert(id, json!({}));
        assert!(app.grid.trace.is_none(), "{id}");
        assert_eq!(app.message.as_ref().map(|(_, said)| said.as_str()), Some(nothing), "{id}");
    }
}

/// What a tester typed: the box where the equation is written, not an error about its source.
#[test]
fn a_command_found_in_the_search_asks_for_what_it_needs() {
    use egui_kittest::kittest::Queryable as _;
    for (language, typed, dialog) in [
        ("pt", "equacao", "equation"),
        ("en", "equation", "equation"),
        ("en", "home.rowHeight", "rowHeight"),
        ("en", "Replace", "find"),
        ("pt", "macro", "macros"),
        ("en", "macro", "macros"),
        ("en", "formulas.pasteName", "pasteName"),
    ] {
        let mut h = crate::common::harness_with(crate::common::builder(), app(filled_session()), 4);
        h.state_mut().run("app.language.set", json!({"language": language})).unwrap();
        h.state_mut().open_dialog("commandSearch", json!({}));
        h.run_steps(4);
        h.event(egui::Event::Text(typed.into()));
        h.run_steps(3);
        assert!(h.query_all_by_label_contains("cell.set").next().is_none());
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        let app = h.state();
        assert!(app.message.is_none(), "{typed}: {:?}", app.message);
        assert_eq!(app.dialog.as_ref().map(|d| d.name.as_str()), Some(dialog), "{typed}");
    }
}

#[test]
fn select_data_found_in_the_search_is_about_the_chart_that_is_selected() {
    use localsheets_engine::model::{ObjKind, ObjRef};
    let mut app = app(filled_session());
    assert!(localsheets_ui_egui::dialogs::searchable(&app.session).iter().any(|c| c.id == "chart.selectData"));
    let chart = app.session.active().unwrap().wb.active().unwrap().charts[0].id;
    app.selected_object = Some(ObjRef::new(ObjKind::Chart, chart));
    app.run_or_alert("chart.selectData", json!({}));
    assert!(app.message.is_none(), "{:?}", app.message);
    let dialog = app.dialog.as_ref().unwrap();
    assert_eq!((dialog.name(), &dialog.values["chart"]), ("selectData", &json!(chart)));
}
