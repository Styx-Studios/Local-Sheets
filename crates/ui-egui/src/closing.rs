//! What a close would lose. An update closes the app through the normal path, whose question covers
//! the workbooks alone, so it waits while anything else would go too
//! ([`SheetApp::open_work`]).

use std::time::Duration;

use craft_update::updater::{Action, Updater};

use crate::dialogs::Dialog;
use crate::{SheetApp, editor, grid, text_box};

/// How long background work that reports nothing new still holds an update. It should end by itself; a
/// server that never answers must not hold every update from then on.
const STUCK: Duration = Duration::from_secs(10 * 60);

/// The background work as it was last seen, and since when (`monotonic_ms`) it has said the same.
#[derive(Default)]
pub(crate) struct Progress(Option<(String, f64)>);

impl Progress {
    /// Takes what the work says at `now`; whether it is still worth waiting for.
    fn moving(&mut self, says: String, now: f64) -> bool {
        if says.is_empty() {
            self.0 = None;
            return false;
        }
        match &self.0 {
            Some((last, since)) if *last == says => now - since < STUCK.as_secs_f64() * 1000.0,
            _ => {
                self.0 = Some((says, now));
                true
            }
        }
    }
}

/// The dialogs that only show something, look for it or run a command: closing the app loses nothing
/// that was typed or chosen in them. Every other one holds an update, one not known yet included.
const ONLY_SHOW: [&str; 11] =
    ["about", "accessibility", "agents", "commandSearch", "errorChecking", "evaluateFormula", "journal", "macros", "start", "statistics", "zoom"];

/// Whether `dialog`, or one it covers, holds what the person typed or chose, or a question that waits
/// for them. The macro step editor answers for itself (`SheetApp::macro_at_risk`).
fn holds(dialog: &Dialog) -> bool {
    let this = dialog.name != "macroEditor" && !ONLY_SHOW.contains(&dialog.name.as_str());
    this || dialog.opened_from().is_some_and(holds)
}

/// Dialogs that only look for something in the sheet, which stays in use under them: closing asks nothing.
const ONLY_LOOK: [&str; 2] = ["find", "goTo"];

/// Whether a close takes `dialog` with it. The question about saving is asked again by the close itself.
fn goes(dialog: &Dialog) -> bool {
    dialog.name != "saveChanges" && !ONLY_LOOK.contains(&dialog.name.as_str()) && holds(dialog)
}

/// What one window has open over its sheet, whichever window is drawn.
pub(crate) struct Open<'a> {
    pub dialog: Option<&'a Dialog>,
    pub editor: Option<&'a editor::EditState>,
    pub text_box: Option<&'a text_box::EditState>,
    pub grid: &'a grid::GridState,
    /// The question about a file in the way of a save.
    pub replacing: bool,
}

impl Open<'_> {
    fn asks(&self) -> bool {
        self.dialog.is_some_and(holds) || self.replacing
    }

    /// A dialog that would go with its window, and what was typed or chosen in it since it opened.
    fn keeps_open(&self) -> bool {
        self.dialog.is_some_and(|dialog| goes(dialog) && dialog.changed())
    }

    /// A text that is being typed and is in no workbook yet.
    pub(crate) fn typing(&self) -> bool {
        // In the cell or in the formula bar.
        self.editor.is_some()
            || self.text_box.is_some()
            // The name of a sheet, and a header or footer in the page.
            || self.grid.renaming_tab.is_some()
            || self.grid.hf_edit.is_some()
    }
}

impl SheetApp {
    /// The update card for this frame (`show` is [`Updater::show_unless`]).
    pub(crate) fn update_step(&mut self, ctx: &egui::Context, show: impl FnOnce(&mut Updater, &egui::Context, Option<&str>) -> Action) {
        // The restart helper is scheduled before the app closes, so no update starts over open work.
        let held_by = self.open_work(ctx, crate::monotonic_ms()).map(|says| self.ui.language.tr(says));
        match show(&mut self.updates_rt.updater, ctx, held_by) {
            Action::OpenUrl(url) => {
                if let Some(open) = &self.services.open_url {
                    open(&url);
                }
            }
            // The whole app, not the window the card is in: the close of one of several windows closes
            // only that one, and the update would wait for the others. The guarded path asks about
            // unsaved work as for any other quit.
            Action::Close => {
                self.request_quit(ctx);
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            }
            Action::None => {}
        }
    }

    /// What the person started that closing the app now would lose, in the words the update's card refuses
    /// with: what to do about it, the nearest to them first. `None`: nothing. Each line ends by itself in
    /// a bounded time or is on the screen for the person to end: what can stay for good out of sight is
    /// not here, or an update would never install and nobody would know why. What a close loses all the
    /// same is in `AGENTS.md`.
    pub(crate) fn open_work(&mut self, ctx: &egui::Context, now: f64) -> Option<&'static str> {
        let says = self.ai.progress();
        let working = self.closing_progress.moving(says, now);
        // A stroke of ink, a drag; text being typed in a box or a pane, which the click on the card ends.
        let hands = ctx.input(|i| i.pointer.any_down()) || ctx.text_edit_focused();
        // The app does not close while it prints either.
        let printing = self.printing.busy();
        let unsaved = self.session.documents().iter().any(localsheets_engine::DocState::is_dirty);
        if self.asking() {
            Some("Answer or close the open dialog first; the update restarts the app.")
        } else if self.macro_at_risk() {
            Some("Save or cancel the macro you are recording or editing first; the update restarts the app.")
        } else if hands || self.typing() || self.reply_at_risk() {
            Some("Finish or cancel what you are drawing or typing first; the update restarts the app.")
        } else if unsaved {
            Some("Save or close your workbooks first; the update restarts the app.")
        } else if printing || working {
            Some("Wait for the work in progress to finish first; the update restarts the app.")
        } else {
            None
        }
    }

    /// Whether a close the person asked for (of the active window, or of the app when `quitting`) has to wait
    /// for something that neither goes into the workbook by itself nor has a question of its own: it is said,
    /// with its window in front, and nothing closes. What is typed over a sheet is settled before. When nothing
    /// has to be waited for, the dialogs left as they opened are cancelled.
    pub(crate) fn close_has_to_wait(&mut self, quitting: bool) -> bool {
        let last_window = self.session.windows().len() == 1;
        let quitting = quitting || last_window;
        let mut dialog = self.drawn().keeps_open();
        if quitting && !dialog {
            dialog = self.ai.typed_in_a_dialog();
            if !dialog && let Some(window) = self.parked_window(|open| open.keeps_open()) {
                self.enter_window(window);
                dialog = true;
            }
        }
        let recorded = quitting && crate::macro_ui::recorded_steps(self).is_some_and(|steps| steps > 0);
        let says = if dialog {
            "Answer or close the open dialog before closing."
        } else if recorded {
            "Stop recording the macro before closing: its steps are not saved yet."
        } else if (quitting || self.on_its_last_window()) && self.reply_at_risk() {
            "Send or clear the reply typed in the Comments pane before closing."
        } else {
            return !self.cancel_untouched(quitting);
        };
        self.message = Some(("Local Sheets".into(), self.ui.language.tr(says).to_string()));
        self.bring_forward = true;
        true
    }

    /// A close is Cancel for what is open and holds nothing the person gave: a dialog left as it opened, a
    /// question with no answer. Whether it all closed; the reason is shown when it didn't.
    fn cancel_untouched(&mut self, quitting: bool) -> bool {
        self.replace = None;
        if quitting {
            self.macros.question = None;
            self.ai.cancel_dialogs();
        }
        let Some(mut dialog) = self.dialog.take_if(|dialog| goes(dialog)) else { return true };
        let Err(why) = dialog.end_pick(self) else { return true };
        self.message = Some((dialog.title.clone(), crate::clean_error(&why)));
        self.dialog = Some(dialog);
        false
    }

    /// The active workbook closes with the active window.
    fn on_its_last_window(&self) -> bool {
        let Some(uid) = self.session.active().map(|doc| doc.uid) else { return false };
        self.session.windows().iter().filter(|window| window.doc_uid == uid).count() == 1
    }

    /// What the window drawn has open over its sheet.
    fn drawn(&self) -> Open<'_> {
        Open {
            dialog: self.dialog.as_ref(),
            editor: self.editor.as_ref(),
            text_box: self.text_box_editor.as_ref(),
            grid: &self.grid,
            replacing: self.replace.is_some(),
        }
    }

    /// Something chosen or asked waits for the person, in any window.
    fn asking(&self) -> bool {
        self.drawn().asks()
            || self.parked_windows().any(|window| window.asks())
            || self.ai.dialog.is_some()
            || self.ai.settings_open
            || self.macros.question.is_some()
    }

    /// A text typed over a sheet and in no workbook yet, in any window.
    fn typing(&self) -> bool {
        self.drawn().typing() || self.parked_windows().any(|window| window.typing())
    }

    /// The macro step editor has steps not saved, a debug run is open (both in its window), or steps were
    /// recorded that are in no macro yet: the status bar shows the recording, and stops it.
    fn macro_at_risk(&self) -> bool {
        let recorded = crate::macro_ui::recorded_steps(self).is_some_and(|steps| steps > 0);
        recorded || self.session.macro_debug.is_some() || self.macros.editor.as_ref().is_some_and(crate::macro_editor::Editor::has_unsaved_changes)
    }

    /// A reply typed and not sent is in the Comments pane, for a comment of the sheet it shows.
    fn reply_at_risk(&self) -> bool {
        let shown = self.grid.pane.as_deref().or_else(|| self.session.comments_pane.then_some("comments")) == Some("comments");
        let Some(doc) = self.session.active().filter(|_| shown) else { return false };
        let Some(sheet) = doc.wb.active() else { return false };
        sheet.comments.keys().any(|cell| self.replies.contains_key(&(doc.uid, sheet.uid.get(), cell.a1())))
    }
}

#[cfg(test)]
#[path = "closing_tests.rs"]
mod tests;
