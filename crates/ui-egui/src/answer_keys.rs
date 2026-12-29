//! Which presses of a key answer a question: a message, the question of a macro, "Save changes?", the
//! OK of a dialog.
//!
//! Three things make a key answer what nobody has read yet:
//! - egui clicks the focused widget on Enter and Space and leaves the key in the input, so the Enter on
//!   Run in the list of macros also reached the approval that click puts up, drawn later in the same pass.
//! - A key held down repeats, and `key_pressed`, `consume_key` and that click all take a repeat for a press.
//! - A system file dialog that Enter closes gives the window back with the key still down. egui forgets the
//!   keys that are down when the window loses the focus, so their next repeat arrives as a new press.
//!   The same goes for a key held while the next question opens in another window of the app: egui
//!   counts the repeats window by window.
//!
//! So a question takes a key only from the pass after the one that first showed it ([`asking`]), only when
//! it goes down ([`enter`], [`escape`]), and never the one a file dialog left behind ([`begin_pass`]). A key
//! that a question heard is spent until it goes up: what comes back when the question closes, a cell being
//! typed or the grid, doesn't get its repeats.
//!
//! Enter is also the default answer, the button nobody has to reach. With the focus on some other button it
//! is that button's click, and in a field of several lines it is a new line ([`lines`]).

use std::collections::HashMap;

use egui::{Context, Event, Id, Key, LayerId, ViewportId};

/// How long after a system dialog, or after an answer given in another window, a press can still be the key that
/// did that, when nothing said the key went up. The system waits up to a second before the first repeat of a key.
///
/// A key that is really pressed in that time is lost, and has to be pressed again: nothing tells it from
/// the repeat. That costs a second press; taking the repeat for one would answer, unread, whatever is on the
/// screen now. (A key that goes up in a window where it did not go down is not reported at all.)
const LEFT_DOWN: f64 = 1.2;

/// The keys that answer: the one a question heard means nothing else until it goes up.
const KEYS: [Key; 3] = [Key::Enter, Key::Space, Key::Escape];

/// An Enter that may still be down from a system dialog.
#[derive(Clone, Copy)]
struct FromDialog {
    /// The last sign that it is down: the dialog's end, the window having the keyboard back, then each press.
    down_at: f64,
    /// The keyboard has not come back from the dialog yet. Coming back from anywhere else says nothing of
    /// the key.
    returning: bool,
    /// The pass before this one is the one that was told. The dialog holds that pass, whose clock can be the
    /// one from before it opened.
    just_told: bool,
}

/// A key that a question heard and that has not gone up.
#[derive(Clone, Copy)]
struct Spent {
    /// The window that heard it, or the one that had its last repeat.
    window: ViewportId,
    /// The last sign that it is down: the pass after the answer, then each repeat.
    down_at: f64,
    /// It was heard in the pass before this one, whose clock is from before what the answer did.
    just_heard: bool,
}

#[derive(Clone, Copy, Default)]
struct Held {
    from_dialog: Option<FromDialog>,
    /// By place in [`KEYS`].
    spent: [Option<Spent>; KEYS.len()],
}

impl Held {
    /// A pass starts at `now`: a dialog closed since the last one, or the one before may be long gone.
    fn starts(&mut self, closed: bool, now: f64) {
        for spent in self.spent.iter_mut().flatten() {
            if std::mem::take(&mut spent.just_heard) {
                spent.down_at = now;
            }
        }
        if closed {
            self.from_dialog = Some(FromDialog { down_at: now, returning: true, just_told: true });
        } else if let Some(from) = &mut self.from_dialog
            && !std::mem::take(&mut from.just_told)
            && now - from.down_at >= LEFT_DOWN
        {
            self.from_dialog = None;
        }
    }

    /// The window lost the keyboard. The dialog itself took it, if it is not back from there yet. A key a
    /// question heard here is new when it comes back (egui forgets what is down), and may go on in another window.
    fn away(&mut self) {
        self.from_dialog = self.from_dialog.filter(|from| from.returning);
    }

    /// The window has the keyboard back. `true`: from a system dialog.
    fn back(&mut self, now: f64) -> bool {
        let Some(from) = self.from_dialog.as_mut().filter(|from| from.returning) else { return false };
        from.down_at = now;
        true
    }

    /// Enter went down or up. `true`: it is the one that closed a system dialog.
    fn enter(&mut self, pressed: bool, now: f64) -> bool {
        match &mut self.from_dialog {
            Some(from) if pressed && now - from.down_at < LEFT_DOWN => {
                from.down_at = now;
                true
            }
            _ => {
                self.from_dialog = None;
                false
            }
        }
    }

    /// The key at `place` went down in `window`, a `repeat` as far as that window knows. `true`: it is still the
    /// press that a question heard.
    fn again(&mut self, place: usize, window: ViewportId, repeat: bool, now: f64) -> bool {
        let Some(spent) = &mut self.spent[place] else { return false };
        if !repeat && (spent.window == window || now - spent.down_at >= LEFT_DOWN) {
            return false;
        }
        *spent = Spent { window, down_at: now, just_heard: false };
        true
    }
}

/// Whether the window loses the keyboard right after a release, `events` being what follows it. The system
/// reports then that every key went up, the ones still down too.
fn loses_the_keyboard(events: &[Event]) -> bool {
    let until = events.iter().take_while(|e| !matches!(e, Event::Key { pressed: true, .. } | Event::WindowFocused(true)));
    until.into_iter().any(|e| matches!(e, Event::WindowFocused(false)))
}

fn held_id() -> Id {
    Id::unique("localsheets.answer_keys.held")
}

fn place_of(key: Key) -> Option<usize> {
    KEYS.iter().position(|k| *k == key)
}

fn held(ctx: &Context, change: impl FnOnce(&mut Held)) {
    ctx.data_mut(|d| change(d.get_temp_mut_or_default::<Held>(held_id())));
}

/// Takes out the presses `gone` says, and the space a press of Space also types.
fn take_out(events: &mut Vec<Event>, mut gone: impl FnMut(usize, bool) -> bool) {
    let mut space = false;
    events.retain(|e| {
        let Event::Key { key, pressed: true, repeat, .. } = e else { return true };
        let Some(place) = place_of(*key) else { return true };
        let gone = gone(place, *repeat);
        space |= gone && *key == Key::Space;
        !gone
    });
    if space {
        events.retain(|e| !matches!(e, Event::Text(text) if text == " "));
    }
}

/// Start of a pass, before anything reads the keyboard: takes out the Enter a system dialog left down
/// (`after_dialog`: one closed since the last pass) and the repeats of a key that answered something.
pub(crate) fn begin_pass(ctx: &Context, after_dialog: bool) {
    let mut held = ctx.data(|d| d.get_temp::<Held>(held_id())).unwrap_or_default();
    let window = ctx.viewport_id();
    ctx.input_mut(|i| {
        let now = i.time;
        held.starts(after_dialog, now);
        // Two dialogs in a row give the keyboard back twice in one pass, so it is over only at the end.
        let mut back = false;
        // A press and a release can share a pass, so they are read in order.
        let mut gone = Vec::new();
        for (at, event) in i.events.iter().enumerate() {
            match event {
                Event::WindowFocused(true) => back |= held.back(now),
                Event::WindowFocused(false) => held.away(),
                Event::Key { key, pressed, repeat, .. } => {
                    let Some(place) = place_of(*key) else { continue };
                    if !*pressed && i.events.get(at + 1..).is_some_and(loses_the_keyboard) {
                        continue;
                    }
                    if *key == Key::Enter && held.enter(*pressed, now) {
                        gone.push(at);
                        continue;
                    }
                    if *pressed && held.again(place, window, *repeat, now) {
                        gone.push(at);
                    } else {
                        held.spent[place] = None;
                    }
                }
                _ => {}
            }
        }
        if back && let Some(from) = &mut held.from_dialog {
            from.returning = false;
        }
        let space = gone.iter().any(|at| matches!(i.events.get(*at), Some(Event::Key { key: Key::Space, .. })));
        let mut at = 0;
        i.events.retain(|e| {
            let stays = !gone.contains(&at) && !(space && matches!(e, Event::Text(text) if text == " "));
            at += 1;
            stays
        });
    });
    ctx.data_mut(|d| d.insert_temp(held_id(), held));
}

/// Whether a question hears the keyboard in this pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Turn {
    /// Nobody has seen it yet.
    New,
    /// A modal is over it: every key is that one's.
    Covered,
    /// It is on the screen with nothing over it.
    Ours,
}

#[derive(Clone, Copy)]
struct Asked {
    pass: u64,
    question: Id,
    turn: Turn,
}

/// What was asked last at each place of each window.
type Shown = HashMap<(ViewportId, Id), Asked>;

fn shown_id() -> Id {
    Id::unique("localsheets.answer_keys.shown")
}

/// The widget with the focus, when it is one that Enter and Space click: a button, a check box, a link, a
/// row. A text field, a number field and the grid also take drags.
fn focused_button(ctx: &Context) -> Option<(Id, LayerId)> {
    let id = ctx.memory(|m| m.focused())?;
    let response = ctx.read_response(id)?;
    (response.sense.senses_click() && !response.sense.senses_drag()).then_some((id, response.layer_id))
}

/// Called right before a question is drawn, in every pass that draws it: `layer` is where, `place` tells
/// the questions drawn by different code apart, and a new `question` at the same place is a new one.
///
/// In its first pass Enter, Space and Escape belong to whatever put it up, and nothing drawn from here on
/// gets them; nor does the button that had the focus keep it, for the next press is the question's. After
/// that the repeats of a held key click none of its buttons.
pub(crate) fn asking(ctx: &Context, layer: LayerId, place: Id, question: Id) -> Turn {
    let pass = ctx.cumulative_pass_nr();
    let window = ctx.viewport_id();
    let before = ctx.data(|d| d.get_temp::<Shown>(shown_id())).unwrap_or_default().get(&(window, place)).copied();
    let seen = before.is_some_and(|b| b.question == question && b.pass < pass && b.pass + 1 >= pass);
    let turn = if !seen {
        Turn::New
    } else if ctx.memory(|m| m.is_above_modal_layer(layer)) {
        Turn::Ours
    } else {
        Turn::Covered
    };
    ctx.data_mut(|d| {
        let shown = d.get_temp_mut_or_default::<Shown>(shown_id());
        shown.retain(|(w, _), asked| *w != window || asked.pass + 1 >= pass);
        shown.insert((window, place), Asked { pass, question, turn });
    });
    match (turn, focused_button(ctx)) {
        (Turn::New, Some((id, _))) => ctx.memory_mut(|m| m.surrender_focus(id)),
        // egui still clicks it in the pass after the modal comes up.
        (Turn::Covered, Some((id, on))) if on == layer => ctx.memory_mut(|m| m.surrender_focus(id)),
        _ => {}
    }
    if turn == Turn::Covered {
        return turn;
    }
    // Enter and Space write in a text field, and so do their repeats.
    let typing = ctx.text_edit_focused();
    let mut heard = [false; KEYS.len()];
    ctx.input_mut(|i| {
        take_out(&mut i.events, |place, repeat| {
            let writes = typing && KEYS[place] != Key::Escape;
            heard[place] |= turn == Turn::New || !writes;
            turn == Turn::New || (repeat && !writes)
        });
    });
    spend(ctx, heard);
    turn
}

/// [`asking`] for an [`egui::Modal`] drawn with the id `modal`.
pub(crate) fn asking_modal(ctx: &Context, modal: Id, question: Id) -> Turn {
    asking(ctx, LayerId::new(egui::Order::Foreground, modal), modal, question)
}

/// The next question at `place` is a new one, even if it looks the same.
pub(crate) fn forget(ctx: &Context, place: Id) {
    let key = (ctx.viewport_id(), place);
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Shown>(shown_id()).remove(&key));
}

/// From now on `viewport` draws another window. What was asked there was about the one before it, so what the
/// new one asks is new, even when it looks the same and the keyboard is on the same button.
pub(crate) fn another_window(ctx: &Context, viewport: ViewportId) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Shown>(shown_id()).retain(|(window, _), _| *window != viewport));
}

/// What [`asking`] said in this pass of the question at `place`; one that never called it is not asking.
pub(crate) fn turn_of(ctx: &Context, place: Id) -> Turn {
    let key = (ctx.viewport_id(), place);
    let pass = ctx.cumulative_pass_nr();
    let asked = ctx.data(|d| d.get_temp::<Shown>(shown_id())).unwrap_or_default().get(&key).copied();
    asked.filter(|asked| asked.pass == pass).map_or(Turn::New, |asked| asked.turn)
}

/// The keys `heard` in a pass that still holds them down mean nothing else until they go up.
fn spend(ctx: &Context, heard: [bool; KEYS.len()]) {
    let (down, now) = ctx.input(|i| (KEYS.map(|key| i.key_down(key)), i.time));
    let window = ctx.viewport_id();
    held(ctx, |h| {
        for ((spent, heard), down) in h.spent.iter_mut().zip(heard).zip(down) {
            if heard && down {
                *spent = Some(Spent { window, down_at: now, just_heard: true });
            }
        }
    });
}

/// `key` did something outside a question, which closed what heard it: as if a question had, its repeats mean
/// nothing until it goes up.
pub(crate) fn used(ctx: &Context, key: Key) {
    spend(ctx, KEYS.map(|k| k == key));
}

/// Whether `key` went down in this pass. The repeats of a held one don't count.
fn went_down(ctx: &Context, key: Key) -> bool {
    ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key)))
}

/// Says that the text field `field` takes Enter as a new line, in every pass that draws it.
pub(crate) fn lines(field: &egui::Response) {
    if field.has_focus() {
        field.ctx.data_mut(|d| d.insert_temp(Id::unique("localsheets.answer_keys.lines"), field.id));
    }
}

/// Enter as the default answer of the question whose turn it is. With the focus on a button it is the click
/// of that button, and in a field of several lines ([`lines`]) a new line.
pub(crate) fn enter(ctx: &Context, turn: Turn) -> bool {
    if turn != Turn::Ours || !went_down(ctx, Key::Enter) || focused_button(ctx).is_some() {
        return false;
    }
    let lines = ctx.data(|d| d.get_temp::<Id>(Id::unique("localsheets.answer_keys.lines")));
    if lines.is_some() && lines == ctx.memory(|m| m.focused()) {
        return false;
    }
    used(ctx, Key::Enter);
    true
}

/// Escape as the answer that changes nothing, of the question whose turn it is.
pub(crate) fn escape(ctx: &Context, turn: Turn) -> bool {
    turn == Turn::Ours && went_down(ctx, Key::Escape)
}

#[cfg(test)]
mod tests;
