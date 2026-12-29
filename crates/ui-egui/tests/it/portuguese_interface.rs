//! Text that was drawn as written in the source, past the catalog, is in the interface language:
//! the question before closing a workbook and the Conditional Formatting menu (a user found them
//! in English in the Brazilian Portuguese interface). `cargo xtask i18n-report` looks for others.

use egui_kittest::kittest::Queryable as _;
use serde_json::json;

use crate::common::{Harness, app, builder, harness_with};

/// A blank workbook in Portuguese, wide enough for the whole Home tab.
fn portuguese() -> Harness {
    let mut h = harness_with(builder().with_size(egui::vec2(2600.0, 800.0)), app(crate::support::blank_session()), 4);
    h.state_mut().run("app.language.set", json!({"language": "pt"})).unwrap();
    h.run_steps(3);
    h
}

#[test]
fn the_question_before_closing_a_workbook_is_in_portuguese() {
    let mut h = portuguese();
    h.state_mut().open_dialog("saveChanges", json!({"title": "Contas.xlsx"}));
    h.run_steps(3);
    for text in ["Deseja salvar as alterações feitas em Contas.xlsx?", "Não Salvar", "Cancelar", "Salvar"] {
        assert!(h.query_all_by_label(text).next().is_some(), "no {text:?}");
    }
    for text in ["Do you want to save", "Don't Save", "Cancel"] {
        assert!(h.query_all_by_label(text).next().is_none(), "{text:?} is still in English");
    }
    h.get_by_label("Cancelar").click();
    h.run_steps(3);
    assert!(h.state().dialog.is_none(), "the translated button still answers");
}

#[test]
fn the_conditional_formatting_menu_is_in_portuguese() {
    let mut h = portuguese();
    h.get_by_label("Formatação Condicional").click();
    h.run_steps(3);
    for (english, portuguese) in [
        ("Highlight Cells Rules", "Regras de Realce das Células"),
        ("Top/Bottom Rules", "Regras de Primeiros/Últimos"),
        ("Color Scales", "Escalas de Cores"),
        ("New Rule…", "Nova Regra…"),
        ("Manage Rules…", "Gerenciar Regras…"),
    ] {
        assert!(h.query_all_by_label_contains(portuguese).next().is_some(), "no {portuguese:?}");
        assert!(h.query_all_by_label_contains(english).next().is_none(), "{english:?} is still in English");
    }
}
