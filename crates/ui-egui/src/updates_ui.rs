//! One background check at startup (and on Help ▸ Check for Updates…) and the modal prompt that
//! offers the new release: Update and Restart (direct self-update), Download or Later. The flow
//! itself is `craft_update::updater::Updater`.

use craft_update::CheckResultResponse;
use craft_update::updater::{Status, Updater};

use crate::SheetApp;
use crate::UiState;

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Whether the check at start runs: the option, on by default. The decision is a function of its
/// own because really calling the check goes to the network, which tests don't.
pub(crate) fn startup_check_enabled(ui: &UiState) -> bool {
    ui.check_updates_at_startup
}

pub(crate) struct Runtime {
    pub(crate) updater: Updater,
    /// The check at start was asked for; `tick` starts it with the context.
    startup: bool,
    /// Help ▸ Check for Updates… was chosen; the next `tick` starts it.
    manual: bool,
    /// The result dialog of a requested check is showing.
    result_open: bool,
}

impl Default for Runtime {
    fn default() -> Self {
        Self { updater: detached(), startup: false, manual: false, result_open: false }
    }
}

/// The updater an app is made with. One with a source of its own has no network and no folders, so
/// it neither takes the person's `window.lock` nor calls off an update that waits for their window.
/// The desktop app's own comes from [`SheetApp::use_system`].
fn detached() -> Updater {
    Updater::new(&crate::UPDATE_APP, VERSION).with_source(std::sync::Arc::new(|| Err("this window has no access to the network".to_string())))
}

/// The real thing, but for its folders, which are under `root`.
#[cfg(test)]
pub(crate) fn updater_in(root: &std::path::Path) -> Updater {
    Updater::new(&crate::UPDATE_APP, VERSION).with_paths(craft_update::Paths::under(root))
}

impl SheetApp {
    /// Offers `release` as the background check does, so a test can measure the card.
    #[doc(hidden)]
    pub fn offer_update(&mut self, release: craft_update::Release) {
        self.updates_rt.updater.offer(release);
    }
}

/// Ask for a check; the next frame's `tick` starts it. A manual one reports every outcome.
pub(crate) fn start(app: &mut SheetApp, manual: bool) {
    if manual {
        app.updates_rt.manual = true;
    } else {
        app.updates_rt.startup = true;
    }
}

pub(crate) fn tick(app: &mut SheetApp, ctx: &egui::Context) {
    let rt = &mut app.updates_rt;
    if std::mem::take(&mut rt.manual) {
        rt.updater.check_now(ctx);
        rt.result_open = true;
    } else if std::mem::take(&mut rt.startup) && startup_check_enabled(&app.ui) {
        rt.updater.check_at_start(ctx);
    }
    rt.updater.tick(ctx);
    // A requested check that found a release leaves the status idle and the prompt opens.
    if matches!(rt.updater.status(), Status::Idle) {
        rt.result_open = false;
    }
}

pub(crate) fn show(app: &mut SheetApp, ctx: &egui::Context) {
    app.update_step(ctx, Updater::show_unless);
    if app.updates_rt.result_open {
        let rt = &mut app.updates_rt;
        match craft_update::CheckResultDialog::new(&crate::UPDATE_APP, VERSION).show(ctx, rt.updater.status()) {
            CheckResultResponse::Close => {
                rt.updater.dismiss_status();
                rt.result_open = false;
            }
            CheckResultResponse::CheckAgain => rt.updater.check_now(ctx),
            CheckResultResponse::None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_at_start_follows_the_option_and_is_on_by_default() {
        assert!(startup_check_enabled(&UiState::default()), "the check at start is on by default");
        assert!(!startup_check_enabled(&UiState { check_updates_at_startup: false, ..UiState::default() }));
    }
}
