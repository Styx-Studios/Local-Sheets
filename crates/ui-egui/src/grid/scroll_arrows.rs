//! The arrows at the ends of the grid's two scroll bars: a click scrolls one row or column, and
//! holding the button down goes on scrolling.

use super::{Rect, Sense, Tokens, vec2};
use crate::widgets::tr;

/// How much of the bar each arrow takes.
const LENGTH: f32 = 14.0;
/// A shorter bar has no arrows: its thumb needs what there is.
const MIN_BAR: f32 = 2.0 * LENGTH + 32.0;
/// Seconds a pressed arrow waits before it scrolls again, and between the steps after that.
const REPEAT_DELAY: f64 = 0.4;
const REPEAT_INTERVAL: f64 = 0.05;

/// What the arrows of a scroll bar leave to its track, and what they were asked for this frame.
pub(super) struct BarArrows {
    pub track: Rect,
    pub hovered: bool,
    /// The scroll offset to go to.
    pub scroll: Option<f32>,
}

/// Draws the arrows of `bar`. `targets` are the scroll offsets one step up or left and one step
/// down or right; `None` where the sheet ends, which dims the arrow.
pub(super) fn bar_arrows(ui: &egui::Ui, bar: Rect, vertical: bool, targets: [Option<f32>; 2], t: &Tokens) -> BarArrows {
    let mut out = BarArrows { track: bar, hovered: false, scroll: None };
    if (if vertical { bar.height() } else { bar.width() }) < MIN_BAR {
        return out;
    }
    let (size, names) = if vertical {
        out.track = bar.shrink2(vec2(0.0, LENGTH));
        (vec2(bar.width(), LENGTH), ["Scroll up", "Scroll down"])
    } else {
        out.track = bar.shrink2(vec2(LENGTH, 0.0));
        (vec2(LENGTH, bar.height()), ["Scroll left", "Scroll right"])
    };
    let rects = [Rect::from_min_size(bar.min, size), Rect::from_min_size(bar.max - size, size)];
    for (i, ((rect, name), target)) in rects.into_iter().zip(names).zip(targets).enumerate() {
        // Not focusable: the keyboard stays with the sheet. The drag is for the hold: egui gives up a click that
        // lasts, or whose pointer moves away, and the arrow would stop there.
        let resp = ui.interact(rect, ui.scope_id().with(("scroll_arrow", vertical, i)), Sense::CLICK | Sense::DRAG);
        let name = tr(ui, name);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, target.is_some(), name));
        if fires(ui, &resp) && target.is_some() {
            out.scroll = target;
        }
        out.hovered |= resp.hovered();
        let fill = match target {
            Some(_) if resp.is_pointer_button_down_on() => t.pressed,
            Some(_) if resp.hovered() => t.hover,
            _ => t.tab_bar,
        };
        ui.painter().rect_filled(rect, 0.0, t.tab_bar);
        ui.painter().rect_filled(rect, 2.0, fill);
        let sign = if i == 0 { -1.0 } else { 1.0 };
        let ahead = if vertical { vec2(0.0, sign) } else { vec2(sign, 0.0) };
        let (tip, base, side) = (rect.center() + ahead * 2.5, rect.center() - ahead * 2.0, ahead.rot90() * 4.0);
        let color = if target.is_some() { t.text_dim } else { t.text_disabled };
        ui.painter().add(egui::Shape::convex_polygon(vec![tip, base - side, base + side], color, egui::Stroke::NONE));
    }
    out
}

/// Whether the arrow scrolls in this frame: when it is pressed, again and again while it is held
/// under the pointer, and when a screen reader clicks it.
fn fires(ui: &egui::Ui, resp: &egui::Response) -> bool {
    let next_step = resp.id.with("next_step");
    let (now, down) = ui.input(|i| (i.time, i.pointer.primary_down()));
    if !(down && resp.is_pointer_button_down_on()) {
        // The release of a press that already scrolled is a click too.
        return ui.ctx().data_mut(|d| d.remove_temp::<f64>(next_step)).is_none() && resp.clicked();
    }
    let next = ui.ctx().data(|d| d.get_temp::<f64>(next_step));
    let wait = match next {
        None => Some(REPEAT_DELAY),
        Some(at) if now >= at && resp.contains_pointer() => Some(REPEAT_INTERVAL),
        Some(_) => None,
    };
    if let Some(wait) = wait {
        ui.ctx().data_mut(|d| d.insert_temp(next_step, now + wait));
    }
    if resp.contains_pointer() {
        let left = wait.unwrap_or_else(|| next.map_or(0.0, |at| at - now));
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.0)));
    }
    wait.is_some()
}
