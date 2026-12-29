//! Which presses of a key answer a question: a message, the question of a macro, "Save changes?", the
//! OK of a dialog.
//!
//! Three things make a key answer what nobody has read yet:
//! - egui clicks the focused widget on Enter and Space and leaves the key in the input, so the Enter on
//!   Run in the list of macros also reached the approval that click puts up, drawn later in the same pass.
//! - A key held down repeats, and `key_pressed`, `consume_key` and that click all take a repeat for a press.
//! - A system file dialog that Enter closes gives the window back with the key still down. egui forgets the
//!   keys that are down when the window loses the focus, so their next repeat arrives as a new press.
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

/// How long after a system dialog a press of Enter can still be the one that closed it, when nothing said
/// the key went up. The system waits up to a second before the first repeat of a key.
///
/// An Enter that is really pressed in that time is lost, and has to be pressed again: nothing tells it from
/// the repeat. That costs a second press; taking the repeat for one would answer, unread, whatever the file
/// dialog left on the screen.
const LEFT_DOWN: f64 = 1.2;

/// The keys that answer: the one a question heard means nothing else until it goes up.
const KEYS: [Key; 3] = [Key::Enter, Key::Space, Key::Escape];

#[derive(Clone, Copy, Default)]
struct Held {
    /// The last sign that Enter is down since a system dialog: the dialog's end, the window having the
    /// keyboard back, then each press.
    from_dialog: Option<f64>,
    /// By place in [`KEYS`]: a question heard the press, and the key has not gone up.
    spent: [bool; KEYS.len()],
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
    ctx.input_mut(|i| {
        let now = i.time;
        if after_dialog {
            held.from_dialog = Some(now);
        }
        // A press and a release can share a pass, so they are read in order.
        let mut gone = Vec::new();
        for (at, event) in i.events.iter().enumerate() {
            match event {
                Event::WindowFocused(true) if held.from_dialog.is_some() => held.from_dialog = Some(now),
                // egui forgets what is down, so the next press is new.
                Event::WindowFocused(false) => held.spent = Default::default(),
                Event::Key { key, pressed, repeat, .. } => {
                    let Some(place) = place_of(*key) else { continue };
                    if *key == Key::Enter {
                        if *pressed && held.from_dialog.is_some_and(|since| now - since < LEFT_DOWN) {
                            held.from_dialog = Some(now);
                            gone.push(at);
                            continue;
                        }
                        held.from_dialog = None;
                    }
                    if *pressed && *repeat && held.spent[place] {
                        gone.push(at);
                    } else {
                        held.spent[place] = false;
                    }
                }
                _ => {}
            }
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

/// What [`asking`] said in this pass of the question at `place`; one that never called it is not asking.
pub(crate) fn turn_of(ctx: &Context, place: Id) -> Turn {
    let key = (ctx.viewport_id(), place);
    let pass = ctx.cumulative_pass_nr();
    let asked = ctx.data(|d| d.get_temp::<Shown>(shown_id())).unwrap_or_default().get(&key).copied();
    asked.filter(|asked| asked.pass == pass).map_or(Turn::New, |asked| asked.turn)
}

/// The keys `heard` in a pass that still holds them down mean nothing else until they go up.
fn spend(ctx: &Context, heard: [bool; KEYS.len()]) {
    let down = ctx.input(|i| KEYS.map(|key| i.key_down(key)));
    held(ctx, |h| {
        for ((spent, heard), down) in h.spent.iter_mut().zip(heard).zip(down) {
            *spent |= heard && down;
        }
    });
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
    spend(ctx, KEYS.map(|key| key == Key::Enter));
    true
}

/// Escape as the answer that changes nothing, of the question whose turn it is.
pub(crate) fn escape(ctx: &Context, turn: Turn) -> bool {
    turn == Turn::Ours && went_down(ctx, Key::Escape)
}

#[cfg(test)]
mod tests;
