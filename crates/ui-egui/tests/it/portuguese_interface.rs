//! Text that was drawn as written in the source, past the catalog, is in the interface language:
//! the question before closing a workbook, the Conditional Formatting menu and the command search
//! (a user found them in English in the Brazilian Portuguese interface), then what a macro or a
//! refused command asks and says. `cargo xtask i18n-report` looks for others.

use egui_kittest::kittest::{NodeT as _, Queryable as _};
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
    // The formula bar has a Cancelar of its own, drawn before.
    h.query_all_by_label("Cancelar").last().unwrap().click();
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

/// Types `text` in the open command search.
fn search(h: &mut Harness, text: &str) {
    if let Some(dialog) = h.state_mut().dialog.as_mut() {
        dialog.search = text.into();
    }
    h.run_steps(3);
}

#[test]
fn the_command_search_names_and_finds_commands_in_portuguese() {
    let mut h = portuguese();
    h.state_mut().open_dialog("commandSearch", json!({}));
    h.run_steps(6);
    for (typed, name) in [
        ("mesclar", "Mesclar e Centralizar    Página Inicial › Alinhamento"),
        ("merge", "Mesclar e Centralizar    Página Inicial › Alinhamento"),
        ("congelar paineis", "Congelar Painéis    Exibir › Janela"),
        ("Congelar Painéis", "Congelar Painéis    Exibir › Janela"),
    ] {
        search(&mut h, typed);
        assert!(h.query_all_by_label_contains(name).next().is_some(), "{typed:?} doesn't find {name:?}");
        assert!(h.query_all_by_label_contains("Merge & Center").next().is_none(), "{typed:?}: the name is still in English");
    }
}

/// The Portuguese name is only what is shown: Enter runs the command it stands for.
#[test]
fn a_command_found_by_its_portuguese_name_runs() {
    let mut h = portuguese();
    h.state_mut().open_dialog("commandSearch", json!({}));
    h.run_steps(6);
    search(&mut h, "congelar linha superior");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().dialog.is_none(), "Enter answers the search");
    assert!(h.state().message.is_none(), "{:?}", h.state().message);
    let sheet = h.state().session.active().and_then(|doc| doc.wb.active()).expect("a sheet");
    assert_eq!(sheet.freeze, Some((1, 0)), "Freeze Top Row ran");
}

#[test]
fn the_ready_made_workbooks_are_listed_in_portuguese() {
    let mut h = portuguese();
    h.state_mut().open_backstage(localsheets_ui_egui::backstage::Page::New);
    h.run_steps(3);
    for (_, english) in localsheets_engine::sample::SAMPLES {
        let name = h.state().ui.language.tr(english).to_owned();
        assert_ne!(name, *english);
        assert!(h.query_all_by_label(&name).next().is_some(), "no {name:?}");
        assert!(h.query_all_by_label(english).next().is_none(), "{english:?} is still in English");
    }
}

/// The list of ready-made headers, and the text that the one chosen leaves on the sheet.
#[test]
fn a_ready_made_header_is_in_portuguese_on_the_list_and_on_the_sheet() {
    let mut h = portuguese();
    h.state_mut().run("view.pageLayout", json!({})).unwrap();
    h.run_steps(3);
    localsheets_ui_egui::paper_view::start_editing(h.state_mut());
    h.run_steps(3);
    h.get_by_label("Cabeçalho").click();
    h.run_steps(3);
    assert!(h.query_all_by_label("Page 1 of ?").next().is_none(), "still in English");
    h.get_by_label("Página 1 de ?").click();
    h.run_steps(3);
    let header = h.state().session.active().and_then(|doc| doc.wb.active()).map(|sheet| sheet.print.header.clone());
    assert_eq!(header.as_deref(), Some("&CPágina &P de &N"));
}

/// A macro is asked about before it reads or writes a file: what it does is said in Portuguese.
#[test]
fn the_question_before_a_macro_runs_is_in_portuguese() {
    let mut h = portuguese();
    let step = json!({"command": "file.exportCsv", "params": {"path": "never-written.csv"}});
    h.state_mut().run("macro.save", json!({"macro": {"name": "Export", "permissions": ["file.exportCsv"], "steps": [step]}})).unwrap();
    localsheets_ui_egui::macro_ui::run_macro(h.state_mut(), "Export");
    h.run_steps(3);
    let text = "Executar a macro 'Export'? Ela executa file.exportCsv, que grava um arquivo.";
    assert!(h.query_all_by_label(text).next().is_some(), "{:?}", h.state().macros.question);
}

/// Cells dropped on data: the engine's question, which the window shows as the engine wrote it.
#[test]
fn the_question_before_replacing_data_is_in_portuguese() {
    let mut h = portuguese();
    for cell in ["A1", "A2"] {
        h.state_mut().run("cell.set", json!({"cell": cell, "input": "7"})).unwrap();
    }
    localsheets_ui_egui::macro_ui::call(h.state_mut(), "Move", "range.move", json!({"range": "A2", "to": "A1"}));
    h.run_steps(3);
    assert!(h.query_all_by_label("Já existem dados aqui. Deseja substituí-los?").next().is_some(), "{:?}", h.state().macros.question);
}

/// An error of the engine, in the window's message: a fixed one and one with a name in it.
#[test]
fn an_error_of_the_engine_is_shown_in_portuguese() {
    for (id, params, text) in [
        ("home.deleteSheet", json!({}), "Uma pasta de trabalho deve conter ao menos uma planilha visível."),
        ("macro.run", json!({"name": "Tidy"}), "Não há macro chamada 'Tidy'."),
    ] {
        let mut h = portuguese();
        h.state_mut().run_or_alert(id, params);
        h.run_steps(3);
        assert!(h.query_all_by_label(text).next().is_some(), "{id}: {:?}", h.state().message);
    }
}

/// The keys are the ones of the keyboard in front of the person, in every language.
#[test]
fn no_language_shows_the_keys_of_a_mac_elsewhere() {
    use egui::os::OperatingSystem;
    for language in localsheets_ui_egui::i18n::Language::ALL {
        let mut h = crate::common::os_harness(crate::support::blank_session(), OperatingSystem::Windows);
        h.state_mut().ui.language = language;
        h.state_mut().open_dialog("equation", json!({}));
        h.run_steps(4);
        let texts: Vec<String> = h.root().children_recursive().filter_map(|n| n.accesskit_node().label().or(n.accesskit_node().value())).collect();
        assert!(texts.iter().any(|t| t.contains("Ctrl+Enter")), "{language:?}: the keys of the equation are gone");
        assert!(texts.iter().any(|t| t.contains("Shift+F11")), "{language:?}: the keys of a new sheet are gone");
        let mac: Vec<_> = texts.iter().filter(|t| t.contains(['⌘', '⇧', '⌥'])).collect();
        assert!(mac.is_empty(), "{language:?}: {mac:?}");
    }
}

/// Messages a tester saw in English, or asked about.
#[test]
fn the_messages_of_names_and_tables_are_in_portuguese() {
    let mut h = portuguese();
    for name in ["Put", "Set"] {
        let steps = json!([{"command": "cell.set", "params": {"cell": "B1", "input": "new"}}]);
        h.state_mut().run("macro.save", json!({"macro": {"name": name, "steps": steps}})).unwrap();
    }
    for (command, params, says) in [
        ("macro.rename", json!({"name": "Put", "to": "Set"}), "Já existe uma macro chamada 'Set'."),
        ("sheet.rename", json!({"sheet": 0, "name": "a/b"}), "O nome da planilha não pode conter"),
        ("formulas.defineName", json!({"name": "9Z", "refersTo": "=Sheet1!$A$1"}), "O nome digitado não é válido."),
        ("insert.slicer", json!({"column": "Total"}), "Selecione primeiro uma célula dentro de uma tabela."),
    ] {
        h.state_mut().run_or_alert(command, params);
        h.run_steps(3);
        let (_, english) = h.state().message.clone().unwrap_or_else(|| panic!("{command} is not refused"));
        let shown = h.root().children_recursive().filter_map(|n| n.accesskit_node().value().or(n.accesskit_node().label())).collect::<Vec<_>>();
        assert!(!shown.contains(&english), "{command}: {english:?} is in English");
        assert!(shown.iter().any(|t| t.contains(says)), "{command}: {shown:?}");
        h.state_mut().message = None;
        h.run_steps(2);
    }
}

/// What the author of the sheet wrote for a wrong entry is shown as written, title and text, though both are texts
/// the app would translate. What the author left empty is the app's own, in Portuguese.
#[test]
fn the_alert_of_a_validation_is_shown_as_its_author_wrote_it() {
    let shown = |h: &Harness| {
        let nodes = h.root().children_recursive();
        nodes.filter_map(|n| n.accesskit_node().value().or(n.accesskit_node().label())).collect::<Vec<_>>()
    };
    let own = localsheets_ui_egui::i18n::Language::PtBr.tr("This value doesn't match the data validation restrictions defined for this cell.");
    for style in ["stop", "warning"] {
        for (title, text, says) in
            [("Undo", "Step 2: pick a date", "Step 2: pick a date"), ("", "Nothing was changed.", "Nothing was changed."), ("", "", own)]
        {
            let mut h = portuguese();
            let rule = json!({"range": "H20", "type": "whole", "operator": "greaterThan", "formula1": "5",
                "errorStyle": style, "errorTitle": title, "errorMessage": text});
            h.state_mut().run("data.validation", rule).unwrap();
            h.state_mut().run("selection.set", json!({"cell": "H20"})).unwrap();
            h.state_mut().begin_edit(Some("2".into()), false);
            h.run_steps(3);
            h.state_mut().commit_edit(1, 0, false, false);
            h.run_steps(3);
            let texts = shown(&h);
            assert!(texts.iter().any(|t| t == says), "{style}, {title:?}, {text:?}: {:?} {:?}", h.state().message, h.state().toast);
            if style == "stop" {
                let heading = if title.is_empty() { "Local Sheets" } else { title };
                assert!(texts.iter().any(|t| t == heading), "the title {heading:?}");
            }
            // A message of the app after it is still translated.
            h.state_mut().message = Some(("Local Sheets".into(), "The name that you entered is not valid.".into()));
            h.run_steps(3);
            assert!(shown(&h).iter().any(|t| t == "O nome digitado não é válido."), "{style}, {text:?}");
        }
    }
}
