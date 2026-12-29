use super::{SaveAnswer, SheetApp, json};

impl SheetApp {
    /// Holds back a window close (the close button, Alt+F4, the OS quitting the app) while a
    /// workbook has unsaved changes, and asks about them first.
    pub(super) fn guard_window_close(&mut self, ctx: &egui::Context) {
        if self.native_windows || self.allow_close || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        // What is being typed over the sheet is part of the workbook, as for File › Close.
        if !self.settled() || self.close_has_to_wait(true) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return;
        }
        // The macro step editor asks about its own unsaved steps and debug run first; once it has
        // closed, the window close goes on.
        if self.dialog.as_ref().is_some_and(|d| d.name == "macroEditor") {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            crate::macro_editor::request_close(self, true);
            return;
        }
        if !self.session.documents().iter().any(|d| d.is_dirty()) {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        match self.dialog.as_mut() {
            // Already asking about a workbook (File › Close): answering it now goes on to quit.
            Some(d) if d.name() == "saveChanges" => {
                d.values.insert("quit".into(), json!(true));
            }
            _ => self.continue_quit(ctx),
        }
    }

    /// Asks about the next unsaved workbook before quitting, in its window, or closes the app
    /// once none is left.
    pub(crate) fn continue_quit(&mut self, ctx: &egui::Context) {
        let dirty = self.session.documents().iter().find(|d| d.is_dirty()).map(|d| d.uid);
        match dirty.and_then(|uid| self.session.doc_window(uid)) {
            Some(window) => {
                // Its window comes forward (the native window too: see `doc_windows`).
                self.enter_window(window);
                let title = self.session.active().map(|d| d.display_title()).unwrap_or_default();
                self.open_dialog("saveChanges", json!({"title": title, "quit": true}));
                self.bring_forward = true;
            }
            None => {
                self.allow_close = true;
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
            }
        }
    }

    /// Answers the Save Changes question about the active workbook (its buttons). While quitting,
    /// the next unsaved workbook is asked about once this one is answered; Cancel stops the quit.
    /// Returns whether the question is settled: a Save that left the workbook unsaved (what is being
    /// typed can't be entered, the file can't be written, Save As was called off or made a copy in a
    /// format that doesn't hold a workbook) keeps it open, under the message that says why.
    pub fn answer_save_changes(&mut self, answer: SaveAnswer, quitting: bool, ctx: &egui::Context) -> bool {
        match answer {
            SaveAnswer::Cancel => {}
            SaveAnswer::DontSave => {
                self.run_or_alert("file.close", json!({"force": true, "document": true}));
                if quitting {
                    self.continue_quit(ctx);
                }
            }
            SaveAnswer::Save => {
                // File operations include what is still being typed, as File › Save does.
                if !self.settled() {
                    return false;
                }
                // A CSV file of its own is written with no dialog, and doesn't hold the workbook either.
                self.copy_written = self.session.active().and_then(|x| x.path.clone());
                self.run_or_alert("file.save", json!({}));
                if self.session.active().is_some_and(|x| x.is_dirty()) {
                    self.tell_copy_written();
                    return false;
                }
                self.close_saved(quitting, ctx);
            }
        }
        true
    }

    /// The workbook is saved: the close that asked about it goes on.
    fn close_saved(&mut self, quitting: bool, ctx: &egui::Context) {
        self.run_or_alert("file.close", json!({"force": true, "document": true}));
        if quitting {
            self.continue_quit(ctx);
        }
    }

    /// Why a Save that wrote a file asks again: one in a format that doesn't hold a workbook leaves the changes
    /// unsaved.
    fn tell_copy_written(&mut self) {
        let Some(path) = self.copy_written.take().filter(|_| self.message.is_none()) else { return };
        let name = std::path::Path::new(&path).file_name().map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
        let says = "{name} was saved, but its format does not hold the whole workbook. To keep everything, save the workbook as .xlsx.";
        self.message = Some(("Local Sheets".into(), self.ui.language.tr(says).replace("{name}", &name)));
    }

    /// A save that had to ask about a file in its way has written it: the question about saving that waited behind
    /// is answered by it, or told why it is not.
    pub(super) fn saved_before_closing(&mut self, ctx: &egui::Context) {
        let Some(question) = self.dialog.as_ref().filter(|d| d.name() == "saveChanges") else { return };
        let quitting = question.values.get("quit").and_then(serde_json::Value::as_bool) == Some(true);
        if self.session.active().is_some_and(|d| d.is_dirty()) {
            self.tell_copy_written();
            return;
        }
        self.dialog = None;
        self.close_saved(quitting, ctx);
    }

    /// [`Self::settle_drafts`] before a close, the File view or another window: whether nothing typed is left, the reason shown when something is.
    pub(crate) fn settled(&mut self) -> bool {
        let Err(e) = self.settle_drafts() else { return true };
        // A refused cell already shows its own message.
        if self.message.is_none() {
            self.alert(e);
        }
        false
    }

    /// Quit (the macOS app menu, ⌘Q): commits every window's drafts as Enter would, lets the
    /// macro step editor ask about its unsaved steps, then asks about each unsaved workbook in its
    /// window; Cancel on any of them stops the quit. A draft its
    /// workbook refuses stops the quit too, with its window in front and the reason shown.
    pub fn request_quit(&mut self, ctx: &egui::Context) {
        while let Some(window) = self.parked_window_with_draft() {
            self.enter_window(window);
            if !self.settled() {
                return;
            }
        }
        if !self.settled() || self.close_has_to_wait(true) {
            return;
        }
        // The macro step editor asks about its own unsaved steps and debug run first, as for the
        // window's close button, in the window it is shown in; once it has closed, the quit goes
        // on, and Cancel stops it.
        if let Some(window) = self.window_with_dialog("macroEditor") {
            if self.ui_window() != Some(window) {
                self.enter_window(window);
            }
            crate::macro_editor::request_close(self, true);
            return;
        }
        if let Some(d) = self.dialog.as_mut().filter(|d| d.name() == "saveChanges") {
            // Already asking about a workbook (File › Close): answering it goes on to quit.
            d.values.insert("quit".into(), json!(true));
            return;
        }
        self.continue_quit(ctx);
    }
}
