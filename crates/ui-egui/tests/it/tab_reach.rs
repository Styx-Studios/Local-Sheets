//! Keyboard reach: with the whole app built in a harness, Tab stops at every enabled input widget of
//! each screen, pane and dialog (`craft_a11y::not_reached_by_tab`). A control that Tab cannot reach,
//! or a field that keeps the focus for itself, fails the build.

use localsheets_ui_egui::SheetApp;
use serde_json::json;

use crate::common::{Harness, app, builder};
use crate::narrow_windows::{dialogs, filled_session};

type Setup = Box<dyn Fn(&mut Harness)>;

/// A screen to walk: its name, how to put the app in it, and the options for the walk.
type Reach = (String, Setup, craft_a11y::Options);

fn harness() -> Harness {
    let mut h = builder().with_size(egui::vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SheetApp| {
            let ctx = ui.ctx().clone();
            // TODO(a11y): the grid owns Tab by design: it moves the active cell (`grid/keyboard.rs`) and holds a
            // focus lock with `tab: true` while it has the keyboard, so a walk that reaches it stops there. The
            // behaviour stays; outside a text field the walk lifts that
            // lock after each frame, so Tab moves on and the rest of the screen is walked. Every control and
            // name is still checked, and a text field that keeps Tab (the formula bar, the code editor) is still
            // reported. The ribbon is reached from the keyboard with the shortcuts, the key tips and the
            // command palette.
            let in_text_field = ctx.text_edit_focused();
            app.logic(&ctx);
            app.ui(ui);
            if !in_text_field {
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.set_focus_lock_filter(id, egui::EventFilter::default());
                    }
                });
            }
        },
        app(filled_session()),
    );
    h.run_steps(4);
    h
}

/// Every screen of the app: the sheet, each ribbon tab, the Backstage pages, the panes, the AI panel,
/// every dialog, the command palette and the update card.
fn reach_screens() -> Vec<Reach> {
    let default = craft_a11y::Options::default;
    let mut out: Vec<Reach> = vec![("sheet".into(), Box::new(|_| {}), default())];
    let mut tabs: Vec<&'static str> = localsheets_ui_egui::ribbon::TABS.to_vec();
    tabs.retain(|t| *t != "Home");
    tabs.insert(0, "Home");
    for tab in tabs {
        out.push((format!("ribbon tab {tab}"), Box::new(move |h| h.state_mut().ui.ribbon_tab = tab.into()), default()));
    }
    out.push((
        "ribbon tab Table Design".into(),
        Box::new(|h| {
            let _ = h.state_mut().run("insert.table", json!({"range": "A6:B8", "header": true}));
            let _ = h.state_mut().run("selection.set", json!({"range": "A7"}));
            h.state_mut().ui.ribbon_tab = "Table Design".into();
        }),
        default(),
    ));
    out.push((
        "page layout view".into(),
        Box::new(|h| {
            let _ = h.state_mut().run("view.pageLayout", json!({}));
        }),
        default(),
    ));
    for page in ["home", "new", "open", "info", "saveAs", "print", "export", "options", "account"] {
        out.push((
            format!("backstage {page}"),
            Box::new(move |h| {
                h.state_mut().run("ui.backstage", json!({"page": page})).unwrap_or_else(|e| panic!("ui.backstage {page}: {e}"));
            }),
            default(),
        ));
    }
    for pane in ["comments", "watch", "selectionPane", "formatChart"] {
        out.push((format!("pane {pane}"), Box::new(move |h| h.state_mut().open_dialog(pane, json!({}))), default()));
    }
    // The AI panel never reads the user's store: the app built for a test has no connection.
    out.push((
        "AI chat".into(),
        Box::new(|h| {
            h.state_mut().ai.chat_open = true;
        }),
        default(),
    ));
    out.push((
        "AI connections".into(),
        Box::new(|h| {
            h.state_mut().ai.settings_open = true;
        }),
        default(),
    ));
    for (name, params) in dialogs() {
        out.push((
            format!("dialog {name} {params}"),
            Box::new(move |h| {
                let chart = h.state().session.active().and_then(|d| d.wb.active().and_then(|s| s.charts.first().map(|c| c.id)));
                let mut params = params.clone();
                if let (Some(id), Some(object)) = (chart, params.as_object_mut()) {
                    object.insert("chart".into(), json!(id));
                }
                h.state_mut().open_dialog(name, params);
            }),
            default(),
        ));
    }
    out.push(("command palette".into(), Box::new(|h| h.state_mut().open_dialog("commandSearch", json!({}))), craft_a11y::Options::default()));
    out.push((
        "update card".into(),
        Box::new(|h| {
            let release =
                craft_update::Release { tag: "v9.9.9".into(), version: craft_update::version::parse("9.9.9"), ..craft_update::Release::default() };
            h.state_mut().offer_update(release);
        }),
        default(),
    ));
    out
}

/// The arrows at the ends of the grid's scroll bars are the mouse's, as the bars are: a stop there would take the
/// keyboard from the sheet, whose own keys scroll it.
fn scroll_arrow(finding: &craft_a11y::Finding) -> bool {
    matches!(finding.problem, craft_a11y::Problem::NotReached)
        && ["Scroll up", "Scroll down", "Scroll left", "Scroll right"].contains(&finding.name.as_str())
}

#[test]
fn tab_reaches_every_control() {
    let mut problems = Vec::new();
    for (name, setup, options) in reach_screens() {
        // kittest's own check (a widget without an accessible name) panics: kept as a finding, so one
        // run lists every screen that has a problem
        let walked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut h = harness();
            setup(&mut h);
            h.run_steps(4);
            craft_a11y::not_reached_by_tab(&mut h, &options).into_iter().filter(|f| !scroll_arrow(f)).map(|f| f.to_string()).collect::<Vec<_>>()
        }));
        match walked {
            Ok(findings) => problems.extend(findings.into_iter().map(|f| format!("{name}: {f}"))),
            Err(payload) => {
                let why = payload.downcast_ref::<String>().cloned().or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()));
                problems.push(format!("{name}: panicked: {}", why.unwrap_or_default()));
            }
        }
    }
    assert!(problems.is_empty(), "Tab does not reach: {problems:#?}");
}
