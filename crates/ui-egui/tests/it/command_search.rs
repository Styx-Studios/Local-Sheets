//! Every command the search offers can be run from there, where nobody gives it parameters.

use localsheets_engine::EngineError;
use localsheets_ui_egui::Services;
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

/// What a tester typed: the box where the equation is written, not an error about its source.
#[test]
fn a_command_found_in_the_search_asks_for_what_it_needs() {
    use egui_kittest::kittest::Queryable as _;
    for (language, typed, dialog) in
        [("pt", "equacao", "equation"), ("en", "equation", "equation"), ("en", "home.rowHeight", "rowHeight"), ("en", "Replace", "find")]
    {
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
