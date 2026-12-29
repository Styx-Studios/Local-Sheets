//! Where a save or an export that the person asked for is written.
//!
//! The system's save dialog asks before it lets go of a name that a file has. The name it answers with is not
//! always the one that is written: one without a type gets it, and an export has only one. So one function
//! says the final name ([`saved_path`]), and when that isn't the name the dialog asked about and a file has
//! it, the app asks by itself ([`replace_box`]). Everything that opens the save dialog goes through
//! [`SheetApp::save_where`], or through [`SheetApp::save_at`] with a path that no dialog has seen.

use std::path::Path;

use egui::vec2;

use super::{Json, SheetApp, json};
use crate::answer_keys;

/// The type of the file a command writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Type {
    /// The one typed, and this for a name with none.
    Or(&'static str),
    /// This alone: the type of another format in the name typed gives way to it.
    Only(&'static str),
}

impl Type {
    /// What an export or a copy as `format` writes.
    pub(crate) fn only(format: &str) -> Option<Type> {
        ["pdf", "csv", "html", "xlsx"].into_iter().find(|known| *known == format).map(Type::Only)
    }
}

/// A command that writes a file, with everything it needs but the path.
#[derive(Clone, Debug)]
pub(crate) struct Save {
    pub command: &'static str,
    pub params: Json,
}

/// The question whether to write over a file that the save dialog didn't ask about.
#[derive(Clone, Debug)]
pub(crate) struct Replace {
    /// The workbook (`DocState::uid`) that is being saved.
    doc: u64,
    path: String,
    save: Save,
}

/// Whether the app writes or reads files that end in `ext`.
fn is_a_type(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("pdf") || localsheets_engine::io::FileKind::from_path(&format!("x.{ext}")).is_some()
}

fn exists(path: &str) -> bool {
    // A link that leads nowhere is replaced as well.
    std::fs::symlink_metadata(path).is_ok()
}

/// The path that is written for the one `answered` by the save dialog.
///
/// A name that ends in a dot has no type, also where the system put the type after that dot (`book.` comes
/// back as `book..xlsx`), unless a file has that very name: the dialog asked about that one.
fn saved_path(answered: &str, kind: Type) -> String {
    let Some(name) = Path::new(answered).file_name().and_then(std::ffi::OsStr::to_str) else { return answered.to_owned() };
    let Some(folder) = answered.strip_suffix(name) else { return answered.to_owned() };
    let typed = name.rsplit_once('.').filter(|(stem, ext)| !stem.is_empty() && !ext.is_empty());
    let (stem, ext) = match (kind, typed) {
        // One that isn't known is refused by the command, with the reason: it may be a slip (`.cvs`).
        (Type::Or(_), Some((stem, ext))) => (stem, ext),
        // In an export it is a part of the name (`Q1 v1.2`).
        (Type::Only(only), Some((stem, ext))) if is_a_type(ext) => (stem, only),
        (Type::Or(ext) | Type::Only(ext), _) => (name, ext),
    };
    let stem = if typed.is_some() && exists(answered) { stem } else { stem.trim_end_matches('.') };
    if stem.is_empty() { answered.to_owned() } else { format!("{folder}{stem}.{ext}") }
}

/// Whether the two paths differ only in letter case and lead to one file, as on Windows and macOS.
fn same_file(a: &str, b: &str) -> bool {
    let real = |path: &str| std::fs::canonicalize(path).ok();
    a.to_lowercase() == b.to_lowercase() && real(a).is_some_and(|a| real(b) == Some(a))
}

impl SheetApp {
    /// Shows the save dialog, offering `suggested`, and writes where it says. Whether the file is written: not
    /// when the dialog was called off, the command failed (its message is up) or the app has to ask first.
    pub(crate) fn save_where(&mut self, suggested: &str, kind: Type, save: Save) -> bool {
        let answered = self.services.pick_save.as_ref().and_then(|pick| pick(suggested));
        answered.is_some_and(|answered| self.save_at(&answered, true, kind, save))
    }

    /// Writes to `path`, after asking when a file has the final name and the dialog didn't ask about it
    /// (`asked`: the path is the dialog's answer).
    pub(crate) fn save_at(&mut self, path: &str, asked: bool, kind: Type, save: Save) -> bool {
        let to = saved_path(path, kind);
        // Before asking about replacing it, which nothing could be answered to.
        if let Err(e) = self.session.refuse_open_file(&to, matches!(save.command, "file.save" | "file.saveAs")) {
            return self.told(Err(e.to_string()));
        }
        if exists(&to) && !(asked && (to == path || same_file(path, &to))) {
            self.replace = self.session.active().map(|d| Replace { doc: d.uid, path: to, save });
            return false;
        }
        self.write_to(to, save)
    }

    fn write_to(&mut self, path: String, save: Save) -> bool {
        let Save { command, mut params } = save;
        match &mut params {
            Json::Object(map) => {
                map.insert("path".into(), json!(path));
            }
            other => *other = json!({"path": path}),
        }
        let result = self.run(command, params);
        if !self.told(result) {
            return false;
        }
        if self.session.active().is_some_and(|d| d.path.as_deref() == Some(path.as_str())) {
            self.remember_recent(&path);
        } else if command == "file.save" {
            self.copy_written = Some(path);
        }
        true
    }

    /// The answer to the question about the file in the way. Written, a close that was waiting for the save
    /// goes on.
    pub(crate) fn answer_replace(&mut self, replace: bool, ctx: &egui::Context) {
        let Some(Replace { path, save, .. }) = self.replace.take().filter(|_| replace) else { return };
        self.copy_written = None;
        if self.write_to(path, save) {
            self.backstage = None;
            self.saved_before_closing(ctx);
        }
    }
}

/// Draws the question about the file in the way. No answer is the default one: Enter on it would be the choice
/// between losing that file and not saving.
pub(crate) fn replace_box(app: &mut SheetApp, ctx: &egui::Context) {
    if app.message.is_some() {
        return;
    }
    // A script made another workbook the active one: the answer would write that one.
    if app.replace.as_ref().is_some_and(|r| app.session.active().is_none_or(|d| d.uid != r.doc)) {
        app.replace = None;
    }
    let Some(path) = app.replace.as_ref().map(|r| r.path.clone()) else { return };
    let language = app.ui.language;
    let modal = egui::Id::unique("localsheets.replace_question");
    let turn = answer_keys::asking_modal(ctx, modal, egui::Id::unique(&path));
    if turn == answer_keys::Turn::New {
        crate::app_menus::close_all(app, ctx);
    }
    let name = Path::new(&path).file_name().map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
    let mut answer = answer_keys::escape(ctx, turn).then_some(false);
    egui::Modal::new(modal).show(ctx, |ui| {
        ui.set_width(400.0);
        let text = language.tr("{name} already exists. Do you want to replace it?").replace("{name}", &name);
        ui.add(egui::Label::new(egui::RichText::new(text).strong()).wrap()).on_hover_text(&path);
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (label, replace) in [("Cancel", false), ("Replace", true)] {
                if ui.add(egui::Button::new(language.tr(label)).min_size(vec2(72.0, 0.0))).clicked() {
                    answer = Some(replace);
                }
            }
        });
    });
    if let Some(replace) = answer {
        app.answer_replace(replace, ctx);
    }
}

#[cfg(test)]
#[path = "save_to_tests.rs"]
mod tests;
