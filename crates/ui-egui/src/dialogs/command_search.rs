use super::{Dialog, Key, SheetApp, json, vec2};
use crate::command_names::{self, Query};

/// The commands the search offers.
pub fn searchable(session: &localsheets_engine::Session) -> Vec<localsheets_engine::CommandInfo> {
    session.commands().into_iter().filter(offered).collect()
}

/// Commands for macros, scripts and agents: they act on what their parameters say, and no dialog asks a person
/// for that, or they only answer, and nothing shows a person the answer. In the search they could only end in
/// an error, or close it with nothing to see.
const TOLD_WHAT: &[&str] = &[
    "app.commands",
    "arrange.bringForward",
    "arrange.rotate",
    "arrange.sendBackward",
    "cell.get",
    "cell.set",
    "chart.shapeOutline",
    "data.consolidate",
    "data.dataTable",
    "data.filterBy",
    "data.queriesConnections",
    "data.scenarioAdd",
    "data.scenarioDelete",
    "data.scenarioManager",
    "data.scenarioShow",
    "data.showLevels",
    "data.solverLoadModel",
    "data.solverReport",
    "data.validate",
    "document.inspect",
    "draw.stroke",
    "edit.autoFill",
    "equation.edit",
    "file.saveBytes",
    "formulas.evaluate",
    "formulas.functions",
    "history.list",
    "home.addIns",
    "home.newCellStyle",
    "insert.chartRecommendations",
    "macro.check",
    "macro.debug",
    "macro.get",
    "macro.list",
    "macro.save",
    "object.delete",
    "object.move",
    "object.setAnchorMode",
    "pivot.addField",
    "pivot.changeSource",
    "pivot.collapse",
    "pivot.fieldList",
    "pivot.fields",
    "pivot.filter",
    "pivot.group",
    "pivot.list",
    "pivot.moveField",
    "pivot.removeField",
    "pivot.sort",
    "python.set",
    "range.move",
    "range.setValues",
    "review.addToDictionary",
    "review.changeSpelling",
    "review.thesaurus",
    "selection.stats",
    "shape.setText",
    "sheet.moveColumns",
    "sheet.read",
    "view.statusBar",
    "window.activate",
    "window.list",
];

fn offered(command: &localsheets_engine::CommandInfo) -> bool {
    command.enabled && !TOLD_WHAT.contains(&command.id)
}

/// What opens for a command run without parameters that has nothing to show by itself: the dialog that asks the
/// person what it needs, or the dialog or pane that shows its answer.
pub(crate) fn asks(id: &str) -> Option<(&'static str, serde_json::Value)> {
    Some(match id {
        "file.exportCsv" => ("saveCopy", json!({"format": "csv"})),
        "file.exportHtml" => ("saveCopy", json!({"format": "html"})),
        "edit.pasteSpecial" => ("pasteSpecial", json!({})),
        "edit.goTo" => ("goTo", json!({})),
        "edit.find" => ("find", json!({})),
        "edit.replace" => ("find", json!({"replace": true})),
        "home.fontName" | "home.fontSize" | "home.fontColor" => ("formatCells", json!({"tab": "Font"})),
        "home.fillColor" => ("formatCells", json!({"tab": "Fill"})),
        "home.numberFormat" => ("formatCells", json!({"tab": "Number"})),
        "home.rowHeight" => ("rowHeight", json!({})),
        "home.columnWidth" => ("columnWidth", json!({})),
        "home.defaultWidth" => ("defaultWidth", json!({})),
        "sheet.rename" => ("renameSheet", json!({})),
        "sheet.move" => ("moveSheet", json!({})),
        "insert.equation" => ("equation", json!({})),
        "insert.sparkline" => ("sparkline", json!({})),
        "chart.selectData" => ("selectData", json!({})),
        "table.resize" => ("tableResize", json!({})),
        "formulas.deleteName" => ("nameManager", json!({})),
        "formulas.useInFormula" | "formulas.pasteName" => ("pasteName", json!({})),
        "formulas.nameManager" => ("nameManager", json!({})),
        "formulas.errorChecking" => ("errorChecking", json!({})),
        "formulas.evaluateFormula" => ("evaluateFormula", json!({})),
        "formulas.watchWindow" => ("watch", json!({})),
        "formulas.recentlyUsed" | "formulas.moreFunctions" => ("insertFunction", json!({})),
        "formulas.financial" => ("insertFunction", json!({"category": "Financial"})),
        "formulas.logical" => ("insertFunction", json!({"category": "Logical"})),
        "formulas.text" => ("insertFunction", json!({"category": "Text"})),
        "formulas.dateTime" => ("insertFunction", json!({"category": "DateTime"})),
        "formulas.lookupReference" => ("insertFunction", json!({"category": "Lookup"})),
        "formulas.mathTrig" => ("insertFunction", json!({"category": "MathTrig"})),
        "arrange.selectionPane" => ("selectionPane", json!({})),
        "file.printPreview" => ("backstage", json!({"page": "print"})),
        "review.workbookStatistics" => ("statistics", json!({})),
        "review.checkAccessibility" => ("accessibility", json!({})),
        "review.spelling" => ("spelling", json!({})),
        "review.allowEditRanges" => ("allowEditRanges", json!({})),
        "data.goalSeek" => ("goalSeek", json!({})),
        "view.zoom" => ("zoom", json!({})),
        "view.macros"
        | "automate.allScripts"
        | "automate.newScript"
        | "automate.runScript"
        | "automate.deleteScript"
        | "macro.run"
        | "macro.delete"
        | "macro.rename" => ("macros", json!({})),
        _ => return None,
    })
}

/// Shows enabled commands and their shortcuts from engine metadata, named in the interface language.
pub(super) fn command_search(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool) {
    let (down, up, home, end, pgup, pgdn) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
            i.consume_key(egui::Modifiers::CTRL, Key::Home),
            i.consume_key(egui::Modifiers::CTRL, Key::End),
            i.consume_key(egui::Modifiers::NONE, Key::PageUp),
            i.consume_key(egui::Modifiers::NONE, Key::PageDown),
        )
    });
    let width = ui.available_width();
    let r = ui.add(
        egui::TextEdit::singleline(&mut d.search).desired_width(width).hint_text(app.ui.language.tr("Type a command, e.g. freeze, chart, bold…")),
    );

    if !d.focus_initialized {
        r.request_focus();
        d.focus_initialized = true;
    }

    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    let language = app.ui.language;
    let query = Query::new(&d.search, language);
    let cmds: Vec<(String, String, String, Option<String>)> = app
        .session
        .commands()
        .into_iter()
        .filter(|c| offered(c) && query.finds(c.id, c.label))
        .map(|c| (c.id.to_string(), language.tr(c.label).to_string(), command_names::menu_path(language, &c.menu), c.shortcut_for_platform(mac)))
        .take(40)
        .collect();

    let last = cmds.len().saturating_sub(1);

    let row_h = ui.spacing().interact_size.y.max(20.0);
    let row_step = row_h + ui.spacing().item_spacing.y;

    const LIST_HEIGHT: f32 = 320.0;

    let page_size = ((LIST_HEIGHT / row_step).floor() as usize).saturating_sub(1).max(1);

    if down {
        d.list_index = (d.list_index + 1).min(last);
    }
    if up {
        d.list_index = d.list_index.saturating_sub(1);
    }
    if pgdn {
        d.list_index = (d.list_index + page_size).min(last);
    }
    if pgup {
        d.list_index = d.list_index.saturating_sub(page_size);
    }
    if home {
        d.list_index = 0;
    }
    if end {
        d.list_index = last;
    }

    d.list_index = d.list_index.min(last);

    egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([true, false]).show(ui, |ui| {
        let scroll_area_width = ui.available_width();
        for (i, (id, label, menu, shortcut)) in cmds.iter().enumerate() {
            let text = match shortcut {
                Some(keys) => format!("{label}  ({keys})    {menu}"),
                None => format!("{label}    {menu}"),
            };
            let r = ui.add(egui::Button::selectable(i == d.list_index, text.clone()).truncate().min_size(vec2(scroll_area_width, 20.0)));

            if (down || up || home || end || pgup || pgdn) && i == d.list_index && !ui.clip_rect().contains_rect(r.rect) {
                r.scroll_to_me(Some(if down || end || pgdn { egui::Align::Max } else { egui::Align::Min }));
            }

            if r.clicked() {
                d.list_index = i;
                *confirm = true;
            }

            r.on_hover_text(format!("{text}\n{id}"));
        }
    });
    if crate::widgets::enter_pressed(ui) {
        *confirm = true;
    }
    if *confirm && let Some((id, ..)) = cmds.get(d.list_index) {
        let id = id.clone();
        app.dialog = None;
        // These are the ribbon's, with the system clipboard; the engine's own leave it alone.
        match id.as_str() {
            "edit.copy" | "edit.cut" => app.copy_to_clipboard(ui.ctx(), &id),
            "edit.paste" => app.paste_from_clipboard(),
            _ => app.run_or_alert(&id, json!({})),
        }
    }
}
