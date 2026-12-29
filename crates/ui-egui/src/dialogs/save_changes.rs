//! The question before a workbook with unsaved changes closes.
//!
//! It is a modal: Tab goes round its three buttons and reaches nothing behind it. Enter with the focus on none
//! of them saves, as in Excel, and Escape cancels, by the rules of [`answer_keys`].

use super::{Dialog, SheetApp, vec2};
use crate::SaveAnswer;
use crate::answer_keys::{self, Turn};

pub(super) const NAME: &str = "saveChanges";

/// Draws the question with the id `modal`. Returns whether it is settled.
pub(super) fn save_changes(app: &mut SheetApp, ctx: &egui::Context, d: &Dialog, modal: egui::Id, turn: Turn) -> bool {
    let language = app.ui.language;
    let text = match d.values.get("title").and_then(serde_json::Value::as_str) {
        Some(title) => language.tr("Do you want to save the changes you made to {title}?").replace("{title}", title),
        None => language.tr("Do you want to save the changes you made to this workbook?").to_owned(),
    };
    let quitting = d.values.get("quit").and_then(serde_json::Value::as_bool) == Some(true);
    let mut answer = answer_keys::escape(ctx, turn).then_some(SaveAnswer::Cancel);
    egui::Modal::new(modal).show(ctx, |ui| {
        ui.set_width((ctx.content_rect().width() - 48.0).clamp(200.0, 400.0));
        ui.label(egui::RichText::new(language.tr(&d.title)).strong());
        ui.add_space(4.0);
        ui.add(egui::Label::new(text).wrap());
        ui.add_space(8.0);
        let accent = crate::theme::Tokens::get(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            for (label, says) in [("Don't Save", SaveAnswer::DontSave), ("Cancel", SaveAnswer::Cancel), ("Save", SaveAnswer::Save)] {
                let text = egui::RichText::new(language.tr(label));
                // The one Enter presses.
                let button =
                    if label == "Save" { egui::Button::new(text.color(accent.on_accent)).fill(accent.accent) } else { egui::Button::new(text) };
                if ui.add(button.min_size(vec2(72.0, 0.0))).clicked() {
                    answer = Some(says);
                }
            }
        });
    });
    if answer.is_none() && answer_keys::enter(ctx, turn) {
        answer = Some(SaveAnswer::Save);
    }
    answer.is_some_and(|answer| app.answer_save_changes(answer, quitting, ctx))
}
