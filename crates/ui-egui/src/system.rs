//! The way to the system of the person at the window that the app does not get from its host
//! ([`crate::Services`]): the updater's network and folders, and the AI connections with their keys.
//!
//! An app is made without it ([`SheetApp::new`]), and only the start of the desktop app turns it on
//! ([`SheetApp::use_system`]): an app made by a test finds nothing and changes nothing.
//! `system_tests.rs` holds the sources to it.

use craft_update::updater::Updater;

use crate::SheetApp;
use crate::updates_ui::VERSION;

impl SheetApp {
    /// Gives the app the person's updates and AI connections. Called by the start of the desktop
    /// app, and by no test.
    pub fn use_system(&mut self) {
        self.updates_rt.updater = updater();
        self.ai.use_user_store();
    }
}

/// The updater of the desktop app: the network, and the app's folder of downloads with its
/// `window.lock`.
fn updater() -> Updater {
    Updater::new(&crate::UPDATE_APP, VERSION)
}
