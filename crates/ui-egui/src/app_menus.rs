//! The menus the app draws by itself over the sheet, with an `egui::Area` instead of `egui::Popup`. egui doesn't
//! know they are menus and none takes the focus, so without a word from here their keys would act on the sheet
//! behind: Delete on the cells, a letter or a digit over what the active one holds. The list of a validation has keys
//! of its own (`grid::editor::list_key`): the character that closes it begins the cell's new content.
//!
//! A new one needs its row in [`MENUS`]: the test at the end reads every `Area::new` of the crate and fails until
//! the row, or the reason for none, is there.

use egui::Context;

use crate::SheetApp;
use crate::grid::GridState;

struct Menu {
    /// The id of its `Area`, which the test looks for in the sources.
    #[cfg_attr(not(test), expect(dead_code, reason = "for the test that looks for menus without a row"))]
    area: &'static str,
    open: fn(&GridState) -> bool,
    close: fn(&mut GridState, &Context),
}

const MENUS: &[Menu] = &[
    Menu {
        area: "filter_menu",
        open: |grid| grid.filter_menu.is_some(),
        close: |grid, ctx| {
            if let Some((col, ..)) = grid.filter_menu.take() {
                crate::grid::forget_filter_menu(ctx, col);
            }
        },
    },
    Menu { area: "cell_context", open: |grid| grid.context_menu.is_some(), close: |grid, _| grid.context_menu = None },
    Menu { area: "fill_menu", open: |grid| grid.fill_menu.is_some(), close: |grid, _| grid.fill_menu = None },
    Menu { area: "object_context", open: |grid| grid.object_menu.is_some(), close: |grid, _| grid.object_menu = None },
    Menu { area: "header_menu", open: |grid| grid.header_menu.is_some(), close: |grid, _| grid.header_menu = None },
    Menu { area: "dv_list", open: |grid| grid.list_picker.is_some(), close: |grid, _| grid.list_picker = None },
];

/// Whether one of the menus of [`MENUS`] is open.
pub(crate) fn drawn_open(app: &SheetApp) -> bool {
    MENUS.iter().any(|menu| (menu.open)(&app.grid))
}

/// Whether a menu is open, one of these or egui's own, which takes no focus either when the mouse opened it. The
/// keys without Ctrl or Cmd are not the sheet's then.
pub(crate) fn any_open(app: &SheetApp, ctx: &Context) -> bool {
    drawn_open(app) || egui::Popup::is_any_open(ctx)
}

/// Closes every menu: a question comes up, and the keys are its. A menu left open under it would take the same Esc.
pub(crate) fn close_all(app: &mut SheetApp, ctx: &Context) {
    egui::Popup::close_all(ctx);
    for menu in MENUS {
        (menu.close)(&mut app.grid, ctx);
    }
}

#[cfg(test)]
mod tests;
