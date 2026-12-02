//! File › Settings › General: "Check for updates at startup" — on by default, and off keeps the
//! background check from running while Help ▸ Check for Updates… still works.

use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use localsheets_ui_egui::Services;
use localsheets_ui_egui::UiState;
use serde_json::json;

const LABEL: &str = "Check for updates at startup";

fn checked(h: &egui_kittest::Harness<'static, localsheets_ui_egui::SheetApp>) -> Option<Toggled> {
    h.get_by_role_and_label(Role::CheckBox, LABEL).accesskit_node().toggled()
}

#[test]
fn the_option_is_on_by_default_and_an_old_ui_json_keeps_it_on() {
    assert!(UiState::default().check_updates_at_startup);
    let restored: UiState = serde_json::from_str(r#"{"dark": true}"#).unwrap();
    assert!(restored.check_updates_at_startup, "a ui.json written before the option existed keeps it on");
    assert!(restored.dark, "the rest of the old file still applies");
}

#[test]
fn turning_the_option_off_survives_a_restart() {
    let state = UiState { check_updates_at_startup: false, ..UiState::default() };
    let saved = serde_json::to_string(&state).unwrap();
    assert!(!serde_json::from_str::<UiState>(&saved).unwrap().check_updates_at_startup, "off is what ui.json keeps");
}

#[test]
fn the_options_page_shows_the_check_box_and_unchecking_it_stores_off() {
    let mut h = crate::support::services_harness(Services::default(), 4);
    h.state_mut().run("file.options", json!({})).unwrap();
    h.run_steps(3);
    h.check_accessibility();
    assert_eq!(checked(&h), Some(Toggled::True), "the box shows the preference, on by default");
    h.get_by_role_and_label(Role::CheckBox, LABEL).click();
    h.run_steps(3);
    assert!(!h.state().ui.check_updates_at_startup, "the box writes the preference");
    assert_eq!(checked(&h), Some(Toggled::False));
    h.check_accessibility();
    // What the desktop app writes to ui.json, and reads back on the next launch.
    let saved = serde_json::to_string(&h.state().ui).unwrap();
    assert!(!serde_json::from_str::<UiState>(&saved).unwrap().check_updates_at_startup);
}
