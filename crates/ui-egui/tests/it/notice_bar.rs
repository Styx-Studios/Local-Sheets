//! The bar under the ribbon with something to tell.

use egui_kittest::kittest::{NodeT as _, Queryable as _};
use localsheets_ui_egui::{Notice, NoticeKind};

use crate::common::{app, builder, harness_with};
use crate::support::blank_session;

/// A long text in a narrow window ends before the buttons, and is whole for a screen reader.
#[test]
fn a_long_notice_does_not_go_under_its_buttons() {
    let text = "The workbook was opened with a password, and has no recovery copy. ".repeat(4);
    for (width, action) in [(640.0, None), (640.0, Some(("Zoom".to_owned(), "zoom".to_owned()))), (1200.0, None)] {
        let mut h = harness_with(builder().with_size(egui::vec2(width, 480.0)), app(blank_session()), 4);
        h.state_mut().notice = Some(Notice { text: text.clone(), kind: NoticeKind::Info, action: action.clone() });
        h.run_steps(4);
        let said = h.get_by_label_contains("has no recovery copy");
        assert_eq!(said.accesskit_node().value().or(said.accesskit_node().label()).as_deref(), Some(text.as_str()));
        // The status bar has a Zoom of another kind.
        let first = match action {
            Some(_) => h.get_by_role_and_label(egui::accesskit::Role::Button, "Zoom").rect(),
            None => h.get_by_label("Dismiss").rect(),
        };
        assert!(said.rect().width() > 200.0 && said.rect().right() <= first.left(), "{width}: {:?} and {first:?}", said.rect());
        assert!(h.get_by_label("Dismiss").rect().right() <= width, "{width}");
        h.get_by_label("Dismiss").click();
        h.run_steps(3);
        assert!(h.state().notice.is_none());
    }
}
