//! The preferences files in the settings folder: `ui.json` (the interface) and `prefs.json` (the
//! engine's). Read when the app starts, written when a preference has changed and stayed so for a
//! moment, and again when the app closes or the session of the system ends: a computer that loses
//! power keeps what was chosen until a few seconds before.
//!
//! Several copies of the app share the files. A save writes only what this one changed since it last
//! loaded or saved them ([`merge`]), and holds a lock from the read to the rename.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use localsheets_engine::{Prefs as EnginePrefs, recent};
use localsheets_ui_egui::i18n::{Language, saved_language};
use localsheets_ui_egui::{RECENT_MAX, SheetApp, UiState};
use serde_json::{Map, Value};

const UI: &str = "ui.json";
const ENGINE: &str = "prefs.json";

/// How long a save waits for another process's save to finish before going ahead anyway: a save takes
/// milliseconds, and a process stuck holding the lock mustn't stop this one from saving.
pub const LOCK_WAIT: Duration = Duration::from_secs(2);
/// The same at the end of the system's session, which gives the app a few seconds for everything.
pub const LOCK_WAIT_AT_SESSION_END: Duration = Duration::from_millis(150);

/// How often the preferences are compared with the files': a changed one is saved when it is still
/// the same at the next look.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// Preferences that keep changing (the interface size being dragged) are saved this often all the same.
const CHANGING_FOR: Duration = Duration::from_secs(5);
/// A save that failed is tried again after this long, or when the app closes.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// What both files hold, as JSON objects.
#[derive(Clone, Debug, Default, PartialEq)]
struct Both {
    ui: Value,
    engine: Value,
}

impl Both {
    fn of(app: &SheetApp) -> Result<Self, String> {
        let json = |value: Result<Value, serde_json::Error>| value.map_err(|e| format!("cannot serialize: {e}"));
        Ok(Self { ui: json(serde_json::to_value(&app.ui))?, engine: json(serde_json::to_value(&app.session.prefs))? })
    }
}

/// The preferences of this process and the folder they are kept in. A run without preferences has
/// none, and only `main` makes one outside the tests.
pub struct Prefs {
    dir: PathBuf,
    /// The preferences as this process last loaded or saved them.
    base: Both,
    watch: Watch,
    /// The last save failed, and that was logged.
    failed: bool,
}

impl Prefs {
    /// Applies what the settings folder `dir` holds to `app`.
    pub fn load(app: &mut SheetApp, dir: &Path) -> Self {
        // First run (or a ui.json without a usable language): follow the desktop's language.
        app.ui.language = Language::system();
        // ...and its light or dark appearance (#239), until a theme is chosen and saved in ui.json.
        app.ui.system_theme = true;
        if let Some((ui, saved)) = read::<UiState>(&dir.join(UI)) {
            let language = saved_language(&saved).unwrap_or(app.ui.language);
            app.ui = ui.at_startup();
            app.ui.language = language;
        }
        if let Some((prefs, _)) = read::<EnginePrefs>(&dir.join(ENGINE)) {
            app.session.prefs = prefs;
        }
        // As a save gives them back, so what nobody touched compares equal.
        let base = Both::of(app).unwrap_or_default();
        Self { dir: dir.to_owned(), base, watch: Watch::default(), failed: false }
    }

    /// Called every frame: saves the preferences a moment after they changed. A change with no other
    /// frame after it asks `ctx` for the one that saves it.
    pub fn tick(&mut self, app: &SheetApp, ctx: &egui::Context, now: Instant) {
        match self.watch.look(now, &self.base, || Both::of(app).ok()) {
            Look::Rest => {}
            Look::Again(after) => ctx.request_repaint_after(after),
            Look::Save(ours) => {
                let again = match lock(&self.dir, Duration::ZERO) {
                    // Another process is saving: not worth a wait in the middle of a frame.
                    Lock::Busy => LOOK_EVERY,
                    held => {
                        let saved = self.save_holding(ours, held);
                        if self.told(saved) {
                            return;
                        }
                        RETRY_AFTER
                    }
                };
                self.watch.put_off(now, again);
                ctx.request_repaint_after(again);
            }
        }
    }

    /// Saves the preferences now, waiting up to `wait` for another process that is saving.
    pub fn save(&mut self, app: &SheetApp, wait: Duration) {
        let saved = Both::of(app).and_then(|ours| {
            std::fs::create_dir_all(&self.dir).map_err(|e| format!("cannot create {}: {e}", self.dir.display()))?;
            let held = lock(&self.dir, wait);
            self.save_holding(ours, held)
        });
        self.told(saved);
    }

    /// Logs why a save failed, once until one works. Gives back whether it worked.
    fn told(&mut self, saved: Result<(), String>) -> bool {
        match saved {
            Ok(()) => self.failed = false,
            Err(e) if !self.failed => {
                self.failed = true;
                log::warn!("preferences: {e}");
            }
            Err(e) => log::debug!("preferences: {e}"),
        }
        !self.failed
    }

    /// Writes both files, each merged with what other processes saved there since this one loaded or
    /// saved it, and makes `ours` the new base: a setting changed here before this save and by another
    /// process after it then keeps the other's value. `held` lasts from the read to the rename.
    fn save_holding(&mut self, ours: Both, held: Lock) -> Result<(), String> {
        save_file::<UiState>(&self.dir.join(UI), &self.base.ui, &ours.ui)?;
        self.base.ui = ours.ui;
        save_file::<EnginePrefs>(&self.dir.join(ENGINE), &self.base.engine, &ours.engine)?;
        self.base.engine = ours.engine;
        drop(held);
        Ok(())
    }
}

/// The preferences in `file` and the JSON they were read from. A missing file is a first run; one that
/// can't be read or isn't preferences is logged, and counts as missing.
fn read<T: serde::de::DeserializeOwned>(file: &Path) -> Option<(T, Value)> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            log::warn!("preferences: cannot read {}: {e}", file.display());
            return None;
        }
    };
    let parsed = serde_json::from_slice::<Value>(&bytes).and_then(|json| Ok((T::deserialize(&json)?, json)));
    parsed.inspect_err(|e| log::warn!("preferences: {} isn't preferences, starting from the defaults: {e}", file.display())).ok()
}

/// Writes `ours` to `file`, with the settings this process left as they are in `base` taken from the
/// file.
fn save_file<T: serde::de::DeserializeOwned + serde::Serialize>(file: &Path, base: &Value, ours: &Value) -> Result<(), String> {
    let merged = match (base, ours, disk::<T>(file)) {
        (Value::Object(base), Value::Object(ours), Some(disk)) => Value::Object(merge(base, ours, &disk)),
        _ => ours.clone(),
    };
    let bytes = serde_json::to_vec_pretty(&merged).map_err(|e| format!("cannot serialize: {e}"))?;
    if std::fs::read(file).is_ok_and(|now| now == bytes) {
        return Ok(());
    }
    replace(file, &bytes).map_err(|e| format!("cannot save {}: {e}", file.display()))
}

/// The settings `file` holds now, each as this version reads it. One it doesn't have is left out, as
/// is a language this version doesn't know: they would read as the default, which nobody chose.
fn disk<T: serde::de::DeserializeOwned + serde::Serialize>(file: &Path) -> Option<Map<String, Value>> {
    let (value, raw) = read::<T>(file)?;
    let Value::Object(mut settings) = serde_json::to_value(value).ok()? else { return None };
    settings.retain(|key, _| raw.get(key).is_some() && (key != "language" || saved_language(&raw).is_some()));
    Some(settings)
}

/// `ours`, with every setting that is as in `base` taken from `disk`. A setting both changed takes this
/// process's value, but for the lists, which keep the entries of both.
fn merge(base: &Map<String, Value>, ours: &Map<String, Value>, disk: &Map<String, Value>) -> Map<String, Value> {
    let merged = |(key, ours): (&String, &Value)| {
        let value = match (key.as_str(), base.get(key), ours, disk.get(key)) {
            (_, _, ours, None) => ours.clone(),
            (_, Some(base), ours, Some(disk)) if base == ours => disk.clone(),
            ("recent", Some(Value::Array(base)), Value::Array(ours), Some(Value::Array(disk))) => merge_recent(base, ours, disk, RECENT_MAX),
            ("recentFunctions", Some(Value::Array(base)), Value::Array(ours), Some(Value::Array(disk))) => {
                merge_recent(base, ours, disk, recent::MAX)
            }
            ("userDictionary", Some(Value::Array(base)), Value::Array(ours), Some(Value::Array(disk))) => merge_entries(base, ours, disk),
            _ => ours.clone(),
        };
        (key.clone(), value)
    };
    ours.iter().map(merged).collect()
}

/// A list with the latest first: what this process added or used again, then the file's, without what
/// this process removed.
fn merge_recent(base: &[Value], ours: &[Value], disk: &[Value], max: usize) -> Value {
    // What wasn't used again is still in the order of `base`, at the end.
    let mut old = base.iter().rev();
    let untouched = ours.iter().rev().take_while(|entry| old.any(|other| other == *entry)).count();
    let used = ours.get(..ours.len().saturating_sub(untouched)).unwrap_or_default();
    let kept = disk.iter().filter(|entry| !used.contains(entry) && (ours.contains(entry) || !base.contains(entry)));
    Value::Array(used.iter().chain(kept).take(max).cloned().collect())
}

/// A list of the person's own entries: the file's, without those this process removed, then those it
/// added.
fn merge_entries(base: &[Value], ours: &[Value], disk: &[Value]) -> Value {
    let kept = disk.iter().filter(|entry| ours.contains(entry) || !base.contains(entry));
    let added = ours.iter().filter(|entry| !base.contains(entry) && !disk.contains(entry));
    Value::Array(kept.chain(added).cloned().collect())
}

/// When the preferences are looked at, and what they were at the last look.
#[derive(Default)]
struct Watch {
    /// Not looked at before then.
    next: Option<Instant>,
    /// Changed preferences not saved yet, and when a change was first seen.
    changed: Option<(Both, Instant)>,
}

#[derive(Debug, PartialEq)]
enum Look {
    Rest,
    /// Too soon to say: look again after this long.
    Again(Duration),
    Save(Both),
}

impl Watch {
    /// Compares the preferences `now` with the `base` last loaded or saved.
    fn look(&mut self, now: Instant, base: &Both, prefs: impl FnOnce() -> Option<Both>) -> Look {
        if let Some(next) = self.next
            && now < next
        {
            // For the change of the last frame before the app rests.
            return Look::Again(next.saturating_duration_since(now));
        }
        self.next = Some(now + LOOK_EVERY);
        let Some(ours) = prefs() else { return Look::Rest };
        if ours == *base {
            self.changed = None;
            return Look::Rest;
        }
        let (settled, since) = match &self.changed {
            Some((last, since)) => (*last == ours, *since),
            None => (false, now),
        };
        if settled || now.saturating_duration_since(since) >= CHANGING_FOR {
            self.changed = None;
            return Look::Save(ours);
        }
        self.changed = Some((ours, since));
        Look::Again(LOOK_EVERY)
    }

    /// The save did not happen: nothing is looked at before `after`.
    fn put_off(&mut self, now: Instant, after: Duration) {
        self.next = Some(now + after);
    }
}

/// The turn to read, merge and replace the preferences files.
enum Lock {
    /// Taken, until this is dropped.
    Held { _file: std::fs::File },
    /// Another process still has it.
    Busy,
    /// There is no lock to take: its file can't be opened or locked.
    None,
}

/// Takes the advisory lock of the settings folder (`.prefs.lock`), waiting up to `wait` for it, so
/// that two processes saving at once (logging out closes every window together) take turns.
#[allow(clippy::disallowed_methods)] // the desktop app reads the clock here on purpose
fn lock(dir: &Path, wait: Duration) -> Lock {
    let lock = dir.join(".prefs.lock");
    let file = match std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock) {
        Ok(file) => file,
        Err(e) => {
            log::debug!("preferences: cannot open {}, saving without it: {e}", lock.display());
            return Lock::None;
        }
    };
    let start = std::time::Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Lock::Held { _file: file },
            Err(std::fs::TryLockError::WouldBlock) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(10)),
            Err(std::fs::TryLockError::WouldBlock) => return Lock::Busy,
            Err(e) => {
                log::debug!("preferences: cannot lock {}, saving without it: {e}", lock.display());
                return Lock::None;
            }
        }
    }
}

/// [`replace`], with the bytes on the disk before the rename: after a power cut `path` holds the one or
/// the other whole. Waits for the disk.
pub fn replace_on_disk(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    replace_by(path, |tmp| {
        let mut file = std::fs::File::create(tmp)?;
        std::io::Write::write_all(&mut file, bytes)?;
        file.sync_all()
    })
}

/// Writes `bytes` to a file beside `path` and renames it over `path`, so a failed or interrupted
/// write leaves what was there. A `path` that is a symbolic link (preferences kept with other dotfiles)
/// stays one: what it points at is replaced.
pub fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    replace_by(path, |tmp| std::fs::write(tmp, bytes))
}

fn replace_by(path: &Path, write: impl FnOnce(&Path) -> std::io::Result<()>) -> std::io::Result<()> {
    let target = if cfg!(unix) { std::fs::canonicalize(path).ok() } else { None };
    let path = target.as_deref().unwrap_or(path);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let written = write(&tmp).and_then(|()| std::fs::rename(&tmp, path));
    if written.is_err()
        && let Err(e) = std::fs::remove_file(&tmp)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::debug!("{} stays behind: {e}", tmp.display());
    }
    written
}

#[allow(clippy::disallowed_methods)] // the clock of the machine, for deadlines
#[cfg(test)]
mod tests {
    use localsheets_engine::Session;
    use localsheets_ui_egui::Services;
    use serde_json::json;

    use super::*;
    use crate::test_temp::Folder;

    fn app() -> SheetApp {
        SheetApp::new(Session::new(), Services::default())
    }

    /// The app and preferences of a copy of the program that starts now.
    fn started(dir: &Folder) -> (SheetApp, Prefs) {
        let mut app = app();
        let prefs = Prefs::load(&mut app, dir.path());
        (app, prefs)
    }

    fn saved(dir: &Folder, file: &str) -> Value {
        serde_json::from_slice(&std::fs::read(dir.path().join(file)).unwrap()).unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link() {
        let dir = Folder::new("prefs-link");
        let (link, file) = (dir.path().join("ui.json"), dir.path().join("kept.json"));
        std::fs::write(&file, "old").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();
        replace(&link, b"new").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
    }

    #[test]
    fn what_a_copy_saves_the_next_one_loads() {
        let dir = Folder::new("prefs-round");
        let (mut app, mut prefs) = started(&dir);
        assert!(app.ui.system_theme, "a first run follows the desktop's theme");
        app.ui.language = Language::Ja;
        app.ui.ribbon_tab = "Data".into();
        app.session.prefs.user_name = "Ana".into();
        prefs.save(&app, LOCK_WAIT);
        let (next, _) = started(&dir);
        assert_eq!((next.ui.language, next.session.prefs.user_name.as_str()), (Language::Ja, "Ana"));
        assert_eq!(next.ui.ribbon_tab, "Home", "the app opens on Home");
    }

    /// Two copies open: the last to close wrote back what it had loaded, and the other's choices and
    /// recent files were lost.
    #[test]
    fn a_copy_that_closes_keeps_what_another_one_saved() {
        let dir = Folder::new("prefs-two");
        {
            let (mut app, mut prefs) = started(&dir);
            app.ui.recent = vec!["old.xlsx".into(), "older.xlsx".into()];
            app.session.prefs.user_dictionary = vec!["zug".into(), "zog".into()];
            prefs.save(&app, LOCK_WAIT);
        }
        let ((mut a, mut a_prefs), (mut b, mut b_prefs)) = (started(&dir), started(&dir));
        b.ui.dark = true;
        b.ui.recent.insert(0, "b.xlsx".into());
        b.session.prefs.user_dictionary = vec!["zug".into(), "bee".into()];
        b_prefs.save(&b, LOCK_WAIT);
        a.ui.autosave = true;
        // Used again: it goes to the front.
        a.ui.recent = vec!["older.xlsx".into(), "old.xlsx".into()];
        a.session.prefs.user_dictionary.push("ant".into());
        a_prefs.save(&a, LOCK_WAIT);
        let (ui, engine) = (saved(&dir, UI), saved(&dir, ENGINE));
        assert_eq!((&ui["dark"], &ui["autosave"]), (&json!(true), &json!(true)));
        assert_eq!(ui["recent"], json!(["older.xlsx", "b.xlsx", "old.xlsx"]));
        assert_eq!(engine["userDictionary"], json!(["zug", "bee", "ant"]), "{engine}");
        // And b, closing with nothing new, writes back none of what it had.
        b_prefs.save(&b, LOCK_WAIT);
        assert_eq!((saved(&dir, UI), saved(&dir, ENGINE)), (ui, engine));
    }

    #[test]
    fn a_setting_the_file_lacks_is_not_read_as_a_choice() {
        let dir = Folder::new("prefs-lacks");
        std::fs::write(dir.path().join(UI), br#"{"language": "tlh", "autosave": true}"#).unwrap();
        let (mut app, mut prefs) = started(&dir);
        app.ui.language = Language::Ko;
        prefs.base = Both::of(&app).unwrap();
        prefs.save(&app, LOCK_WAIT);
        let ui = saved(&dir, UI);
        assert_eq!((&ui["language"], &ui["autosave"]), (&json!("ko"), &json!(true)));
    }

    #[test]
    fn files_that_are_not_preferences_leave_the_defaults() {
        let dir = Folder::new("prefs-broken");
        for text in ["", "{", "[]", r#"{"recent": 3}"#] {
            std::fs::write(dir.path().join(UI), text).unwrap();
            std::fs::write(dir.path().join(ENGINE), text).unwrap();
            let (app, _) = started(&dir);
            assert_eq!((app.ui.recent.len(), app.ui.language), (0, Language::system()), "{text}");
        }
    }

    /// The app with no close: a choice is in the file a moment later, and frames with nothing changed
    /// write nothing.
    #[test]
    fn a_changed_preference_is_saved_while_the_app_is_open() {
        let dir = Folder::new("prefs-open");
        let ctx = egui::Context::default();
        let (mut app, mut prefs) = started(&dir);
        let start = Instant::now();
        let mut at = |app: &SheetApp, seconds: f32| prefs.tick(app, &ctx, start + Duration::from_secs_f32(seconds));
        for second in 0..8u8 {
            at(&app, f32::from(second));
        }
        let file = dir.path().join(UI);
        assert!(!file.exists(), "nothing changed, nothing written");
        app.ui.dark = true;
        at(&app, 8.0);
        at(&app, 8.5);
        assert!(!file.exists(), "neither at the first look nor at every frame");
        at(&app, 9.1);
        assert_eq!(saved(&dir, UI)["dark"], json!(true));
    }

    #[test]
    fn preferences_that_keep_changing_are_saved_every_few_seconds() {
        let (mut watch, start, base) = (Watch::default(), Instant::now(), Both::default());
        let mut saves = Vec::new();
        for second in 1..=13u64 {
            let now = Both { ui: json!(second), engine: json!(0) };
            if let Look::Save(both) = watch.look(start + Duration::from_secs(second), &base, || Some(now)) {
                saves.push(both.ui);
            }
        }
        assert_eq!(saves, [json!(6), json!(12)]);
    }

    /// A save that fails is told once, leaves the file as it was, and works when tried again.
    #[test]
    fn a_failed_save_keeps_the_old_file_and_is_tried_again() {
        let dir = Folder::new("prefs-failed");
        let (mut app, mut prefs) = started(&dir);
        prefs.save(&app, LOCK_WAIT);
        // A folder with the temporary file's name.
        let squatter = dir.path().join(format!(".{UI}.{}.tmp", std::process::id()));
        std::fs::create_dir(&squatter).unwrap();
        app.ui.dark = true;
        prefs.save(&app, LOCK_WAIT);
        assert!(prefs.failed);
        assert_eq!(saved(&dir, UI)["dark"], json!(false));
        std::fs::remove_dir(&squatter).unwrap();
        prefs.save(&app, LOCK_WAIT);
        assert!(!prefs.failed);
        assert_eq!(saved(&dir, UI)["dark"], json!(true));
    }

    #[test]
    fn a_save_waits_for_another_process_saving_at_the_same_moment() {
        let dir = Folder::new("prefs-lock");
        let held = lock(dir.path(), Duration::ZERO);
        assert!(matches!(held, Lock::Held { .. }), "the lock is free");
        assert!(matches!(lock(dir.path(), Duration::ZERO), Lock::Busy));
        let path = dir.path().to_owned();
        let waiting = std::thread::spawn(move || matches!(lock(&path, LOCK_WAIT), Lock::Held { .. }));
        std::thread::sleep(Duration::from_millis(100));
        drop(held);
        assert!(waiting.join().unwrap(), "it went ahead without the lock");
    }
}
