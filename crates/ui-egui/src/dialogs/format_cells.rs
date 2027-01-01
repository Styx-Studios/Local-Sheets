use std::collections::BTreeSet;

use localsheets_engine::cmd::format::is_variant;
use localsheets_engine::model::Style;
use serde_json::Value as Json;

use super::show::{DIALOG_OUTSIDE, DIALOG_TABS, ok_cancel, scrolling_body};
use super::{Dialog, SheetApp, json, theme};

/// What OK stores. The dialog shows the active cell, and the others selected can have other formats: only what the
/// person chose goes to them, also when it is what the active cell has already.
#[derive(Clone, Debug, Default)]
pub(super) struct Chosen {
    /// The active cell's style when the dialog opened.
    opened: Style,
    /// The fields chosen since, as JSON pointers into the style: `/font/size`, or `/fill` for all of it.
    fields: BTreeSet<String>,
}

impl From<&Json> for Chosen {
    fn from(style: &Json) -> Self {
        Self { opened: serde_json::from_value(style.clone()).unwrap_or_default(), fields: BTreeSet::new() }
    }
}

impl Chosen {
    /// Whether the person chose something: a click on the value shown is a choice that changes no value of the dialog.
    pub(super) fn any(&self) -> bool {
        !self.fields.is_empty()
    }

    /// A click on the value of `field`, which may have been the one shown.
    fn clicked(&mut self, response: &egui::Response, field: &str) {
        if response.clicked() {
            self.fields.insert(field.to_string());
        }
    }

    /// Adds the fields that `after` has otherwise than `before`.
    fn changed(&mut self, before: &Style, after: &Style) {
        if before != after
            && let (Ok(before), Ok(after)) = (serde_json::to_value(before), serde_json::to_value(after))
        {
            self.changed_under("", &before, &after);
        }
    }

    fn changed_under(&mut self, at: &str, before: &Json, after: &Json) {
        match (before, after) {
            (Json::Object(before), Json::Object(after)) if !is_variant(before) && !is_variant(after) => {
                for (field, after) in after {
                    self.changed_under(&format!("{at}/{field}"), before.get(field).unwrap_or(&Json::Null), after);
                }
            }
            _ if before == after => {}
            _ => {
                self.fields.insert(at.to_string());
            }
        }
    }

    /// The fields chosen, with what `style` has in them: `None` when there are none.
    fn patch(mut self, style: &Style) -> Option<Json> {
        // A script can have set the style without a click.
        let opened = self.opened.clone();
        self.changed(&opened, style);
        let style = serde_json::to_value(style).ok()?;
        let mut patch = json!({});
        for field in &self.fields {
            let mut place = &mut patch;
            for name in field.split('/').skip(1) {
                place = &mut place[name];
            }
            *place = style.pointer(field)?.clone();
        }
        (!self.fields.is_empty()).then_some(patch)
    }
}

/// A slider over the usual values. One that a file has outside of them (an indent up to 250, a font of 96 points) stays
/// as it is until the person changes it: with egui's default it would be clamped by being drawn, and OK would store that.
fn slider<'a>(value: &'a mut f32, range: std::ops::RangeInclusive<f32>, label: &'a str) -> egui::Slider<'a> {
    egui::Slider::new(value, range).clamping(egui::SliderClamping::Edits).text(label)
}

/// Draws the six-tab Format Cells editor (number, alignment, font, border, fill, protection); the Number tab shows a sample preview, and the style draft updates.
pub(super) fn format_cells(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool) {
    // `d.tab` stays the English name (it is what `open_dialog` and tests pass); only the drawn
    // labels are translated. The Fill tab is keyed by context: the Alignment tab's "Fill" is a
    // different word in some languages.
    let lang = app.ui.language;
    ui.horizontal(|ui| {
        for (tab, key) in [
            ("Number", "Number"),
            ("Alignment", "Alignment"),
            ("Font", "Font"),
            ("Border", "Border"),
            ("Fill", "Format Cells|Fill"),
            ("Protection", "Protection"),
        ] {
            if ui.selectable_label(d.tab == tab, lang.tr(key)).clicked() {
                d.tab = tab.to_string();
            }
        }
    });
    ui.separator();
    let mut st: Style = d.values.get("style").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let sample = app.session.active().and_then(|doc| doc.wb.active().map(|s| s.value(doc.selection.active))).unwrap_or_default();
    let shown = st.clone();
    let chosen = &mut d.format;
    // The tab's controls can outgrow a short window: they scroll, and the tab row above and the
    // buttons below stay in view (`padrao-craft.md`, "Guardas").
    scrolling_body(ui, "format-cells", DIALOG_OUTSIDE + DIALOG_TABS, |ui| {
        match d.tab.as_str() {
            "Number" => {
                let mut code = st.num_fmt.as_str().to_string();
                ui.columns(2, |cols| {
                    cols[0].label(egui::RichText::new(lang.tr("Category:")).strong());
                    for name in [
                        "General",
                        "Number",
                        "Currency",
                        "Accounting",
                        "Short Date",
                        "Long Date",
                        "Time",
                        "Percentage",
                        "Fraction",
                        "Scientific",
                        "Text",
                    ] {
                        let c = localsheets_engine::cmd::format::format_code_for(name).to_string();
                        let response = cols[0].selectable_label(code == c, lang.tr(name));
                        chosen.clicked(&response, "/num_fmt");
                        if response.clicked() {
                            code = c;
                        }
                    }
                    cols[1].label(egui::RichText::new(lang.tr("Sample")).strong());
                    let preview =
                        app.session.active().map(|doc| localsheets_engine::display::format(&sample, &code, &doc.wb).text).unwrap_or_default();
                    cols[1].label(egui::RichText::new(preview).font(theme::ui_font(15.0)));
                    cols[1].add_space(8.0);
                    let label = cols[1].label(lang.tr("Type (custom format code):"));
                    cols[1].text_edit_singleline(&mut code).labelled_by(label.id);
                    for c in [
                        "0",
                        "0.00",
                        "#,##0",
                        "#,##0.00",
                        "#,##0;[Red]-#,##0",
                        "0%",
                        "0.00%",
                        "0.00E+00",
                        "# ?/?",
                        "m/d/yyyy",
                        "d-mmm-yy",
                        "mmmm d, yyyy",
                        "h:mm AM/PM",
                        "h:mm:ss",
                        "[h]:mm:ss",
                        "@",
                    ] {
                        let response = cols[1].small_button(c);
                        chosen.clicked(&response, "/num_fmt");
                        if response.clicked() {
                            code = c.to_string();
                        }
                    }
                });
                st.num_fmt = localsheets_engine::model::NumFmt::new(&code);
            }
            "Alignment" => {
                use localsheets_engine::model::{HAlign, VAlign};
                ui.label(egui::RichText::new(lang.tr("Horizontal")).strong());
                ui.horizontal_wrapped(|ui| {
                    for (h, n) in [
                        (HAlign::General, "General"),
                        (HAlign::Left, "Left"),
                        (HAlign::Center, "Center"),
                        (HAlign::Right, "Right"),
                        (HAlign::Fill, "Fill"),
                        (HAlign::Justify, "Justify"),
                        (HAlign::CenterAcross, "Center Across Selection"),
                        (HAlign::Distributed, "Distributed"),
                    ] {
                        chosen.clicked(&ui.radio_value(&mut st.align.h, h, lang.tr(n)), "/align/h");
                    }
                });
                ui.label(egui::RichText::new(lang.tr("Vertical")).strong());
                ui.horizontal_wrapped(|ui| {
                    for (v, n) in [
                        (VAlign::Top, "Top"),
                        (VAlign::Center, "Center"),
                        (VAlign::Bottom, "Bottom"),
                        (VAlign::Justify, "Justify"),
                        (VAlign::Distributed, "Distributed"),
                    ] {
                        chosen.clicked(&ui.radio_value(&mut st.align.v, v, lang.tr(n)), "/align/v");
                    }
                });
                let mut indent = st.align.indent as f32;
                // All there can be when the cell has more than usual: an arrow would bring it down to 15.
                let most = if chosen.opened.align.indent > 15 { 250.0 } else { 15.0 };
                // The step is the handle's and the arrows'; a screen reader moves the number by the speed.
                if ui.add(slider(&mut indent, 0.0..=most, lang.tr("Indent")).step_by(1.0).drag_value_speed(1.0)).changed() {
                    st.align.indent = indent as u8;
                }
                // 255 is text stacked from top to bottom, which has no angle: it stays until one is chosen, or the box
                // below is cleared.
                let mut rot = if st.align.rotation == 255 { 0.0 } else { st.align.rotation as f32 };
                if ui.add(slider(&mut rot, -90.0..=90.0, lang.tr("Orientation (degrees)"))).changed() {
                    st.align.rotation = rot as i16;
                }
                let mut stacked = st.align.rotation == 255;
                if ui.checkbox(&mut stacked, lang.tr("Vertical Text")).changed() {
                    st.align.rotation = if stacked { 255 } else { 0 };
                }
                ui.checkbox(&mut st.align.wrap, lang.tr("Wrap text"));
                ui.checkbox(&mut st.align.shrink, lang.tr("Shrink to fit"));
            }
            "Font" => {
                craft_ui::ComboBox::from_label(lang.tr("Font")).selected_text(st.font.name.clone()).show_ui(ui, |ui| {
                    for f in crate::fonts::families() {
                        let response = ui.selectable_value(&mut st.font.name, f.clone(), f.clone());
                        if response.clicked() {
                            // These were of the font before, as in Home › Font.
                            (st.font.charset, st.font.family) = (None, None);
                            for field in ["/font/name", "/font/charset", "/font/family"] {
                                chosen.clicked(&response, field);
                            }
                        }
                    }
                });
                // All the sizes there are, or an arrow would bring a larger one down to the end of the rail. Logarithmic,
                // for the usual ones to have most of it.
                ui.add(slider(&mut st.font.size, 1.0..=409.0, lang.tr("Size")).logarithmic(true).drag_value_speed(1.0));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut st.font.bold, lang.tr("Bold"));
                    ui.checkbox(&mut st.font.italic, lang.tr("Italic"));
                    ui.checkbox(&mut st.font.strike, lang.tr("Strikethrough"));
                });
                use localsheets_engine::model::{Underline, VertAlign};
                ui.horizontal(|ui| {
                    for (u, n) in [
                        (Underline::None, "None"),
                        (Underline::Single, "Single"),
                        (Underline::Double, "Double"),
                        (Underline::SingleAccounting, "Single Accounting"),
                        (Underline::DoubleAccounting, "Double Accounting"),
                    ] {
                        chosen.clicked(&ui.radio_value(&mut st.font.underline, u, lang.tr(n)), "/font/underline");
                    }
                });
                ui.horizontal(|ui| {
                    for (v, n) in [(VertAlign::Baseline, "Normal"), (VertAlign::Superscript, "Superscript"), (VertAlign::Subscript, "Subscript")] {
                        chosen.clicked(&ui.radio_value(&mut st.font.vert, v, lang.tr(n)), "/font/vert");
                    }
                });
                ui.label(lang.tr("Color:"));
                let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
                if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("Automatic")) {
                    chosen.fields.insert("/font/color".into());
                    st.font.color = if c == "none" {
                        localsheets_engine::model::Color::Auto
                    } else {
                        localsheets_engine::model::Color::from_hex(&c).unwrap_or_default()
                    };
                }
            }
            "Border" => {
                use localsheets_engine::model::{BorderLine, BorderStyle};
                let line = BorderLine { style: BorderStyle::Thin, color: localsheets_engine::model::Color::Auto };
                ui.horizontal(|ui| {
                    let none = ui.button(lang.tr("None"));
                    chosen.clicked(&none, "/borders");
                    if none.clicked() {
                        st.borders = Default::default();
                    }
                    let outline = ui.button(lang.tr("Outline"));
                    for side in ["/borders/top", "/borders/bottom", "/borders/left", "/borders/right"] {
                        chosen.clicked(&outline, side);
                    }
                    if outline.clicked() {
                        st.borders.top = line;
                        st.borders.bottom = line;
                        st.borders.left = line;
                        st.borders.right = line;
                    }
                });
                for (n, field, slot) in [
                    ("Top", "/borders/top/style", &mut st.borders.top),
                    ("Bottom", "/borders/bottom/style", &mut st.borders.bottom),
                    ("Left", "/borders/left/style", &mut st.borders.left),
                    ("Right", "/borders/right/style", &mut st.borders.right),
                    ("Diagonal ↘", "/borders/diag_down/style", &mut st.borders.diag_down),
                    ("Diagonal ↗", "/borders/diag_up/style", &mut st.borders.diag_up),
                ] {
                    let n = lang.tr(n);
                    ui.horizontal(|ui| {
                        ui.label(format!("{n}:"));
                        for (s, label) in [
                            (BorderStyle::None, "none"),
                            (BorderStyle::Thin, "thin"),
                            (BorderStyle::Medium, "medium"),
                            (BorderStyle::Thick, "thick"),
                            (BorderStyle::Dashed, "dashed"),
                            (BorderStyle::Dotted, "dotted"),
                            (BorderStyle::Double, "double"),
                        ] {
                            let label = lang.tr(label);
                            let response = ui.selectable_label(slot.style == s, label);
                            let selected = slot.style == s;
                            response
                                .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, format!("{n} {label}")));
                            chosen.clicked(&response, field);
                            if response.clicked() {
                                slot.style = s;
                            }
                        }
                    });
                }
                let theme = app.session.active().map(|doc| &doc.wb.theme).cloned().unwrap_or_default();
                crate::border_preview::sample(ui, &st.borders, &theme);
            }
            "Fill" => {
                let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
                ui.label(lang.tr("Background Color:"));
                if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("No Color")) {
                    chosen.fields.insert("/fill".into());
                    st.fill = if c == "none" {
                        Default::default()
                    } else {
                        localsheets_engine::model::Fill::solid(localsheets_engine::model::Color::from_hex(&c).unwrap_or_default())
                    };
                }
            }
            "Protection" => {
                ui.checkbox(&mut st.protection.locked, lang.tr("Locked"));
                ui.checkbox(&mut st.protection.hidden, lang.tr("Hidden"));
                ui.label(
                    egui::RichText::new(
                        lang.tr("Locking cells or hiding formulas has no effect until you protect the worksheet (Review › Protect Sheet)."),
                    )
                    .small(),
                );
            }
            _ => {}
        }
        // What moved and came back was chosen too: it makes the selected cells alike.
        chosen.changed(&shown, &st);
        if let Ok(v) = serde_json::to_value(&st) {
            d.values.insert("style".into(), v);
        }
    });
    let mut open = true;
    ok_cancel(ui, confirm, &mut open);
    if *confirm && let Some(style) = std::mem::take(&mut d.format).patch(&st) {
        app.run_or_alert("home.formatCells", json!({"style": style}));
    }
    if !open {
        app.dialog = None;
        *confirm = true; // closes
    }
}
