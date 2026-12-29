//! File › Settings › Save: the copies of unsaved workbooks, on by default and five minutes apart.

use std::time::Duration;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use localsheets_ui_egui::{Services, UiState};
use serde_json::json;

const LABEL: &str = "Keep copies of unsaved workbooks, to recover them if the app closes unexpectedly";
const MINUTES: &str = "Minutes between copies:";

#[test]
fn the_copies_are_on_and_a_strange_saved_value_does_not_turn_them_off() {
    let minutes = |n: u64| Some(Duration::from_secs(n * 60));
    assert_eq!(UiState::default().recovery_interval(), minutes(5));
    for (saved, interval) in [
        (r#"{"dark": true}"#, minutes(5)),
        (r#"{"recoveryMinutes": 12}"#, minutes(12)),
        (r#"{"recoveryMinutes": 0}"#, minutes(5)),
        (r#"{"recoveryMinutes": 100000}"#, minutes(5)),
        (r#"{"recoveryMinutes": "often"}"#, minutes(5)),
        (r#"{"recoveryCopies": false, "recoveryMinutes": 12}"#, None),
    ] {
        assert_eq!(serde_json::from_str::<UiState>(saved).unwrap().recovery_interval(), interval, "{saved}");
    }
}

#[test]
fn the_options_page_sets_the_minutes_and_turns_the_copies_off() {
    let mut h = crate::support::services_harness(Services::default(), 4);
    h.state_mut().run("file.options", json!({})).unwrap();
    h.run_steps(3);
    h.check_accessibility();
    let write = |h: &mut crate::common::Harness, text: &str| {
        h.get_by_role_and_label(Role::TextInput, MINUTES).click();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        h.event(egui::Event::Text(text.into()));
        h.key_press(Key::Enter);
        h.run_steps(3);
    };
    write(&mut h, "10");
    assert_eq!(h.state().ui.recovery_minutes, 10);
    for wrong in ["0", "121", "2.5", "soon"] {
        write(&mut h, wrong);
        assert_eq!(h.state().ui.recovery_minutes, 10, "{wrong}");
        assert!(h.state_mut().message.take().is_some_and(|(_, text)| text.contains("from 1 to 120")), "{wrong}: refused aloud");
        h.run_steps(2);
    }
    h.get_by_role_and_label(Role::CheckBox, LABEL).click();
    h.run_steps(3);
    assert!(!h.state().ui.recovery_copies && h.state().ui.recovery_interval().is_none());
    h.check_accessibility();
    assert!(h.state_mut().run("options.recoveryMinutes", json!({"minutes": 0})).is_err());
}
