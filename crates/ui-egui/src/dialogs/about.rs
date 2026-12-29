use super::Dialog;
use crate::widgets::tr;

/// Help ▸ About Local Sheets: the app, its contributors and the AI models that helped. The credits
/// are compiled in (`crate::credits`, docs/contributors.md).
pub(super) fn about(ui: &mut egui::Ui, d: &mut Dialog) {
    ui.horizontal(|ui| {
        for tab in ["About", "Contributors", "Models"] {
            if ui.selectable_label(d.tab == tab, tr(ui, tab)).clicked() {
                d.tab = tab.to_string();
            }
        }
    });
    ui.separator();
    match d.tab.as_str() {
        "Contributors" => crate::credits::contributors_ui(ui),
        "Models" => crate::credits::models_ui(ui),
        _ => {
            ui.heading("Local Sheets");
            ui.label(tr(ui, "Version {version}").replace("{version}", env!("CARGO_PKG_VERSION")));
            ui.add_space(4.0);
            ui.label(tr(ui, "A clean-room, open-source, Rust-native spreadsheet. Not affiliated with Microsoft."));
            ui.hyperlink_to("github.com/Styx-Studios/Local-Sheets", "https://github.com/Styx-Studios/Local-Sheets");
            ui.hyperlink_to(tr(ui, "Report an issue"), "https://github.com/Styx-Studios/Local-Sheets/issues");
        }
    }
}
