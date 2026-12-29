//! `Ctrl+Z` in a text field whose text the app writes too (a cell clicked while a formula waits for a
//! reference, a function taken from the list, a field put in a header).
//!
//! egui takes a text that changed while its field had no focus for another item's, and drops the history. The
//! field's owner keeps a [`Shown`] beside the text and calls [`Shown::before`] and [`Shown::after`] around the
//! drawing: whatever the app did in between is one step, with no call where each edit is made, and a field that
//! goes from one text to another (the next cell) starts anew.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Context, Id};

/// The field that last showed a text, and what it showed. The default: none did yet.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shown(Option<(Id, String)>);

impl Shown {
    /// To be called right before the field `id` is drawn with `text`. Not from inside `ui.input_mut` or
    /// `ctx.data_mut`: it locks the context.
    ///
    /// `caret` is where the app leaves the cursor in a text it wrote. It is part of what undo compares: put there
    /// only after the drawing, the first `Ctrl+Z` would do nothing but move it back.
    pub(crate) fn before(&self, ctx: &Context, id: Id, text: &str, caret: usize) {
        match &self.0 {
            Some((field, shown)) if *field == id => {
                TextEditState::record_edit(ctx, id, shown, text);
                if shown != text
                    && let Some(mut state) = TextEditState::load(ctx, id)
                {
                    state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(caret))));
                    state.store(ctx, id);
                }
            }
            _ => {
                if let Some(mut state) = TextEditState::load(ctx, id) {
                    state.clear_undoer();
                    state.store(ctx, id);
                }
            }
        }
    }

    /// To be called right after, with what the person's keys left in the field.
    pub(crate) fn after(&mut self, id: Id, text: &str) {
        if !self.0.as_ref().is_some_and(|(field, shown)| *field == id && shown == text) {
            self.0 = Some((id, text.to_owned()));
        }
    }
}
