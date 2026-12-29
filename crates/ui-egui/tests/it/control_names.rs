//! What a screen reader says of the controls the app draws by itself, in the interface language.

use egui::accesskit::{Action, Role};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use localsheets_ui_egui::ribbon::TABS;
use serde_json::json;

use crate::common::{Harness, app, builder, harness_with};
use crate::narrow_windows::filled_session;

fn portuguese() -> Harness {
    let mut h = harness_with(builder().with_size(egui::vec2(1600.0, 900.0)), app(filled_session()), 4);
    h.state_mut().run("app.language.set", json!({"language": "pt"})).unwrap();
    h.run_steps(3);
    h
}

#[test]
fn the_tabs_the_formula_bar_and_the_scroll_bars_have_names() {
    let mut h = portuguese();
    let tabs: Vec<_> = h.query_all_by_role(Role::Tab).map(|n| n.accesskit_node().label().unwrap_or_default()).collect();
    for tab in TABS {
        let name = localsheets_ui_egui::i18n::Language::PtBr.tr(tab);
        assert!(tabs.iter().any(|t| t == name), "no {name:?} in {tabs:?}");
    }
    let sheet = h.state().session.active().unwrap().wb.sheets[0].name.clone();
    assert!(tabs.contains(&sheet), "no {sheet:?} in {tabs:?}");
    let chosen = |h: &Harness, name: &str| h.get_by_role_and_label(Role::Tab, name).accesskit_node().is_selected();
    assert_eq!((chosen(&h, "Página Inicial"), chosen(&h, "IA")), (Some(true), Some(false)));
    h.get_by_role_and_label(Role::Tab, "IA").click();
    h.run_steps(3);
    assert_eq!((chosen(&h, "Página Inicial"), chosen(&h, "IA")), (Some(false), Some(true)));

    h.state_mut().run("cell.set", json!({"cell": "A1", "input": "in the bar"})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "A1"})).unwrap();
    h.run_steps(3);
    let bar = h.get_by_role_and_label(Role::Button, "Barra de Fórmulas");
    assert_eq!(bar.accesskit_node().value().as_deref(), Some("in the bar"));
    for name in ["Barra de rolagem vertical", "Barra de rolagem horizontal"] {
        assert_eq!(h.get_by_role_and_label(Role::ScrollBar, name).accesskit_node().numeric_value(), Some(0.0), "{name}");
    }
}

/// Of every tab of the ribbon: what takes a click says what it is. The cells of the grid don't have names yet.
#[test]
fn what_takes_a_click_has_a_name() {
    let mut nameless = std::collections::BTreeSet::new();
    let mut h = portuguese();
    for tab in TABS {
        h.state_mut().ui.ribbon_tab = (*tab).into();
        h.run_steps(3);
        let grid = h.state().grid.rect.unwrap();
        for node in h.root().children_recursive() {
            let node = node.accesskit_node();
            let Some(at) = node.bounding_box() else { continue };
            let at = egui::Rect::from_min_max(egui::pos2(at.x0 as f32, at.y0 as f32), egui::pos2(at.x1 as f32, at.y1 as f32));
            // The empty part of a bar, which only takes a double click or a menu, spans the window.
            if !node.data().supports_action(Action::Click) || grid.contains(at.center()) || at.width() > 1500.0 {
                continue;
            }
            let named = [node.label(), node.value()].into_iter().flatten().any(|text| !text.trim().is_empty());
            if !named {
                nameless.insert(format!("{tab}: {:?} at {at:?}", node.role()));
            }
        }
    }
    assert!(nameless.is_empty(), "{} without a name:\n{}", nameless.len(), nameless.into_iter().collect::<Vec<_>>().join("\n"));
}
