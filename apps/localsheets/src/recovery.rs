//! Copies of the unsaved workbooks, written from time to time and when the session of the system ends
//! (Windows: a sign-out, a shutdown), and opened by the next start.
//!
//! The first change that no copy has starts the clock, and the copies are written when it reaches the
//! interval of the preferences ([`Recovery::keep_up`]): an app with nothing to write asks for no frame.
//! With the option off they are written at the end of the session alone.
//!
//! Each is a folder of its own in `recovery`, with an id nobody guesses: the workbook, `record.json`
//! (what it is a copy of), written last, and `owner.lock`. The process that wrote the copy, or that
//! opened it, holds that lock while it runs, so another copy of the app neither offers nor deletes it.
//! It goes when the person saves or closes the workbook, and never before.
//!
//! A copy that ends the app when it is opened, or in the first frames that draw it, must not do so at
//! every start, nor keep the good ones closed: `opening` counts the starts in a row that did not get past
//! it. The copies without one are opened together. A copy that was open when a start ended is a suspect,
//! and those are opened one at a time, each after the frames of the one before: the next crash is its own
//! doing, and after [`TRIES`] the copy is left alone. So with one bad copy the first start ends with all of
//! them on the screen, the second when it gets to the bad one, and the third has every other one. One
//! interrupted start (the computer lost power) blocks nothing. A copy that is not opened, for this or any
//! other reason, stays on the disk, and the app says which and where.
//!
//! What can still go wrong: the app is closed while a copy is written that takes more than
//! [`CLOSE_WAIT`]. That copy stays, and comes back once at the next start.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SendError, TryRecvError};
use std::time::{Duration, Instant};

use localsheets_ui_egui::{SheetApp, Unsaved};
use serde_json::{Value, json};

use crate::prefs::{replace, replace_on_disk};

const RECORD: &str = "record.json";
const LOCK: &str = "owner.lock";
/// How many starts in a row ended while they opened the copy, or drew it for the first time.
const OPENING: &str = "opening";
/// After this many the copy is no longer opened.
const TRIES: u32 = 2;
/// The app has shown what it opened, and goes on.
const FIRST_FRAMES: u32 = 10;
/// How long one phase of the end of the session waits for the copies. Windows gives the app about five
/// seconds for everything; what is not done goes on being written until the system ends the process.
pub const WAIT: Duration = Duration::from_millis(1500);
/// How long a normal exit waits for the copy being written, which it then deletes: the process that ends takes
/// the thread with it, and nobody else would. The ones in line after it are not written.
const CLOSE_WAIT: Duration = Duration::from_secs(30);
/// How often an idle app looks whether the copies being written are done.
const LOOK_AGAIN: Duration = Duration::from_millis(500);
/// A folder without a record is a copy that was cut short, or one being made right now: only one this
/// old is cleared.
const CUT_SHORT: Duration = Duration::from_secs(24 * 60 * 60);

/// A copy on disk, this process's while the lock is held.
struct Copy {
    dir: PathBuf,
    lock: File,
    /// What it holds.
    of: Option<Unsaved>,
    /// It was there when the app started: it goes only when its workbook is saved or closed.
    reopened: bool,
    /// What `opening` said when the app started.
    tries: u32,
}

/// What a workbook's thread has to say: the copy, or why there is none (short: the person reads it), with the
/// one it was to replace.
type Written = (u64, Result<Box<Copy>, Failed>);
type Failed = (String, Option<Box<Copy>>);
/// Writes the copy of a workbook into its folder: [`fill`], or what a test puts in its place.
type Fill = Arc<dyn Fn(&Path, &Unsaved) -> Result<(), String> + Send + Sync>;

pub struct Recovery {
    root: PathBuf,
    /// By `DocState::uid`.
    copies: HashMap<u64, Box<Copy>>,
    /// The copies being written.
    writing: Option<Receiver<Written>>,
    /// Tells their thread that nobody needs the ones it has not begun.
    called_off: Arc<AtomicBool>,
    /// The end of the session was called off: the copies being written go as they are done.
    cancelled: bool,
    /// The workbooks whose copies were just opened and are being drawn for the first time, and for how many
    /// frames, up to [`FIRST_FRAMES`].
    drawing: Vec<u64>,
    frames: u32,
    /// The copies that were open when an earlier start ended, to be opened one at a time.
    suspects: VecDeque<(Box<Copy>, Record)>,
    /// The copies that were not opened, by title and place, until the person is told.
    left: Vec<(String, PathBuf)>,
    /// When something unsaved was first seen without a copy that holds it.
    since: Option<Instant>,
    /// The copies were being made from time to time when the last frame was drawn.
    keeping: bool,
    /// The workbooks (`DocState::uid`) whose file has a password, of which the person was told.
    told: HashSet<u64>,
    /// The unsaved workbooks whose last copy was not written.
    failing: HashSet<u64>,
    /// Why one was not, until the person is told.
    failed: Option<String>,
    /// The person was told, and not every copy has been written since.
    failure_told: bool,
    fill: Fill,
}

impl Recovery {
    /// The copies in the folder `root`. Nothing is read or made yet.
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            copies: HashMap::new(),
            writing: None,
            called_off: Arc::default(),
            cancelled: false,
            drawing: Vec::new(),
            frames: 0,
            suspects: VecDeque::new(),
            left: Vec::new(),
            since: None,
            keeping: false,
            told: HashSet::new(),
            failing: HashSet::new(),
            failed: None,
            failure_told: false,
            fill: Arc::new(fill),
        }
    }

    /// Opens every copy that no running app holds, the oldest first. One that can't be opened stays where
    /// it is.
    pub fn reopen(&mut self, app: &mut SheetApp) {
        self.reopen_with(app, open_recovered);
    }

    fn reopen_with(&mut self, app: &mut SheetApp, open: impl Fn(&mut SheetApp, &Path, &Record) -> Result<u64, String>) {
        let entries = match std::fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => return log::warn!("recovery: cannot read {}: {e}", self.root.display()),
        };
        let mut found = Vec::new();
        for dir in entries.flatten().map(|entry| entry.path()).filter(|dir| dir.is_dir()) {
            match self::found(&dir) {
                Ok(copy) => found.extend(copy),
                Err(e) => {
                    log::warn!("recovery: the copy in {} can't be read, and stays there: {e}", dir.display());
                    self.left.push((String::new(), dir));
                }
            }
        }
        found.sort_by(|(_, a), (_, b)| a.saved.total_cmp(&b.saved));
        let (blocked, open_ones): (Vec<_>, Vec<_>) = found.into_iter().partition(|(copy, _)| copy.tries >= TRIES);
        for (copy, record) in blocked {
            self.leave(&copy, &record, "the app ended each time it was opened");
        }
        let (suspects, clean): (Vec<_>, Vec<_>) = open_ones.into_iter().partition(|(copy, _)| copy.tries > 0);
        self.suspects = suspects.into();
        for (copy, record) in clean {
            self.open(app, copy, &record, &open);
        }
        // Something to start with, in the place of a blank workbook.
        while self.drawing.is_empty()
            && let Some((copy, record)) = self.suspects.pop_front()
        {
            self.open(app, copy, &record, &open);
        }
    }

    /// Opens one copy, to be watched while it is drawn for the first time.
    fn open(
        &mut self,
        app: &mut SheetApp,
        mut copy: Box<Copy>,
        record: &Record,
        open: &impl Fn(&mut SheetApp, &Path, &Record) -> Result<u64, String>,
    ) {
        // Before the workbook is read: what ends the process runs nothing after it.
        mark(&copy.dir, copy.tries.saturating_add(1));
        let file = copy.dir.join(&record.file);
        let opened = catch_unwind(AssertUnwindSafe(|| open(app, &file, record))).unwrap_or_else(|_| Err("internal error".into()));
        // Another copy that ends the app is not this one's doing. The frames that draw it count next.
        mark(&copy.dir, if opened.is_ok() { copy.tries } else { 0 });
        match opened {
            Ok(uid) => {
                // The copy holds what was just read from it, until the person changes it.
                copy.of = app.unsaved().into_iter().find(|work| work.doc == uid);
                self.copies.insert(uid, copy);
                self.drawing.push(uid);
            }
            Err(e) => self.leave(&copy, record, &e),
        }
    }

    /// `copy` stays where it is, for the person to be told of.
    fn leave(&mut self, copy: &Copy, record: &Record, why: &str) {
        log::warn!("recovery: the copy in {} is not opened, and stays there: {why}", copy.dir.display());
        self.left.push((record.title.clone(), copy.dir.join(&record.file)));
    }

    /// The session of the system is ending: writes a copy of every unsaved workbook that has none like
    /// it, and waits for them until `deadline`. Asks nothing, and gives back how many are not on disk.
    #[allow(clippy::disallowed_methods)] // the desktop app reads the clock here on purpose
    pub fn session_ending(&mut self, app: &SheetApp, deadline: Instant) -> usize {
        self.cancelled = false;
        self.got_past_the_copies();
        // What the last phase left being written comes first: it may be all there is to write.
        self.wait(deadline);
        if self.writing.is_none() {
            let stale = self.stale(app);
            if !stale.is_empty() {
                self.write(stale);
                self.wait(deadline);
            }
        }
        let missing = self.stale(app).len();
        let protected = app.unsaved().iter().filter(|work| work.encrypted).count();
        if protected > 0 {
            log::warn!("recovery: {protected} unsaved workbooks came from files with a password, and have no copy");
        }
        if missing > 0 {
            log::warn!("recovery: {missing} unsaved workbooks have no copy yet");
        }
        missing.saturating_add(protected)
    }

    /// The end of the session was called off, and the app goes on. Its copies stay as the ones written from
    /// time to time do; with those turned off they go, but for the ones the app opened with.
    pub fn session_goes_on(&mut self, app: &SheetApp) {
        if app.ui.recovery_interval().is_some() {
            return;
        }
        self.cancelled = true;
        self.take_written();
        self.remove_if(|_, copy| !copy.reopened);
    }

    /// Called every frame, after [`Recovery::tick`]: writes the copies when it is time to, and tells of a
    /// workbook that gets none. How long the app may sleep before the next call, `None` when there is
    /// nothing to come back for.
    pub fn keep_up(&mut self, app: &mut SheetApp, now: Instant) -> Option<Duration> {
        let Some(interval) = app.ui.recovery_interval() else {
            self.since = None;
            // Only when it is turned off: the copies of the end of the session are not to be touched.
            if std::mem::take(&mut self.keeping) {
                self.cancelled = true;
                self.failed = None;
                self.remove_if(|_, copy| !copy.reopened);
            }
            return None;
        };
        self.keeping = true;
        // The copies the app starts with come first.
        if !self.drawing.is_empty() || !self.suspects.is_empty() {
            return None;
        }
        if self.writing.is_some() {
            return Some(LOOK_AGAIN);
        }
        let stale = self.stale(app);
        let untold: Vec<_> = app.unsaved().into_iter().filter(|work| work.encrypted && !self.told.contains(&work.doc)).collect();
        if stale.is_empty() && untold.is_empty() {
            self.since = None;
            return None;
        }
        let waited = now.saturating_duration_since(*self.since.get_or_insert(now));
        if waited < interval {
            return Some(interval - waited);
        }
        // One at a time, each when the notice before it was closed.
        if let Some(work) = untold.first()
            && app.tell_no_copy(work)
        {
            self.told.insert(work.doc);
        }
        if stale.is_empty() {
            return None;
        }
        self.since = None;
        self.cancelled = false;
        self.write(stale);
        Some(LOOK_AGAIN)
    }

    /// Called every frame, before it is drawn: a copy whose workbook was saved or closed goes. Whether the
    /// next frame should come by itself.
    pub fn tick(&mut self, app: &mut SheetApp) -> bool {
        self.take_written();
        self.settle(app);
        if let Some(why) = &self.failed
            && app.tell_copy_failed(why)
        {
            self.failed = None;
            self.failure_told = true;
        }
        // All of them at once: the suspects still to be opened may add to it.
        if self.suspects.is_empty() && !self.left.is_empty() && app.tell_unopened_copies(&self.left) {
            self.left.clear();
        }
        if self.drawing.is_empty() {
            let Some((copy, record)) = self.suspects.pop_front() else { return false };
            self.open(app, copy, &record, &open_recovered);
            if self.drawing.is_empty() {
                // It was not opened: the next frame says so, and goes on to the next one.
                return true;
            }
        }
        // Only now: a start that finds no graphics never gets here, and says nothing about the copies.
        if self.frames == 0 {
            self.drawn().for_each(|copy| mark(&copy.dir, copy.tries.saturating_add(1)));
        }
        self.frames += 1;
        if self.frames >= FIRST_FRAMES {
            self.got_past_the_copies();
        }
        true
    }

    /// The copies being drawn for the first time.
    fn drawn(&self) -> impl Iterator<Item = &Copy> {
        self.drawing.iter().filter_map(|doc| self.copies.get(doc)).map(|copy| &**copy)
    }

    /// The app got here with these copies open: they are harmless.
    fn got_past_the_copies(&mut self) {
        self.drawn().for_each(|copy| mark(&copy.dir, 0));
        self.drawing.clear();
        self.frames = 0;
    }

    fn settle(&mut self, app: &SheetApp) {
        if !self.copies.is_empty() || !self.failing.is_empty() {
            let unsaved: Vec<_> = app.unsaved().iter().map(|work| work.doc).collect();
            self.remove_if(|doc, _| !unsaved.contains(doc));
            self.failing.retain(|doc| unsaved.contains(doc));
            // Saved or closed before it was said: nothing is at risk any more.
            if self.failing.is_empty() {
                self.failed = None;
            }
        }
    }

    /// The app closes in the usual way, every workbook saved or discarded: no copy of those may be left,
    /// one still being written included.
    #[allow(clippy::disallowed_methods)] // the desktop app reads the clock here on purpose
    pub fn close(&mut self, app: &SheetApp) {
        if app.unsaved().is_empty() {
            self.cancelled = true;
            self.called_off.store(true, Ordering::Relaxed);
        }
        self.wait(Instant::now() + CLOSE_WAIT);
        self.settle(app);
        self.got_past_the_copies();
    }

    fn remove_if(&mut self, gone: impl Fn(&u64, &Copy) -> bool) {
        let docs: Vec<_> = self.copies.iter().filter(|(doc, copy)| gone(doc, copy)).map(|(doc, _)| *doc).collect();
        for copy in docs.iter().filter_map(|doc| self.copies.remove(doc)) {
            remove(*copy);
        }
    }

    /// The unsaved workbooks whose copy is missing or holds something else. One from a file with a
    /// password has none: nothing of it goes to the disk in the clear.
    fn stale(&self, app: &SheetApp) -> Vec<Unsaved> {
        let has = |work: &Unsaved| self.copies.get(&work.doc).and_then(|copy| copy.of.as_ref()).is_some_and(|of| of.same(work));
        app.unsaved().into_iter().filter(|work| !work.encrypted && !has(work)).collect()
    }

    /// Writes the copies on a thread, one after the other: a big workbook must not hold the answer the
    /// system waits for.
    fn write(&mut self, works: Vec<Unsaved>) {
        self.write_on(works, |write| std::thread::Builder::new().name("recovery".into()).spawn(write).map(drop));
    }

    fn write_on(&mut self, works: Vec<Unsaved>, start: impl FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<()>) {
        self.called_off = Arc::default();
        let (root, fill, called_off) = (self.root.clone(), self.fill.clone(), self.called_off.clone());
        let (give, jobs) = std::sync::mpsc::channel::<(Option<Box<Copy>>, Unsaved)>();
        let (tx, rx) = std::sync::mpsc::channel();
        let write = move || {
            for (old, work) in jobs {
                let doc = work.doc;
                // The one before goes back, to be deleted by whoever called this off.
                let written =
                    if called_off.load(Ordering::Relaxed) { Err(("the app is closing".into(), old)) } else { copy(&root, old, work, &*fill) };
                if tx.send((doc, written)).is_err() {
                    return;
                }
            }
        };
        if let Err(e) = start(Box::new(write)) {
            log::warn!("recovery: no thread to write the copies: {e}");
            return self.not_written(works.iter().map(|work| work.doc), e.to_string());
        }
        // The copies there are leave this side only now that somebody takes them.
        for work in works {
            let doc = work.doc;
            if let Err(SendError((Some(old), _))) = give.send((self.copies.remove(&doc), work)) {
                self.copies.insert(doc, old);
            }
        }
        self.writing = Some(rx);
    }

    /// Waits for the copies being written, until `deadline`.
    #[allow(clippy::disallowed_methods)] // the desktop app reads the clock here on purpose
    fn wait(&mut self, deadline: Instant) {
        while let Some(rx) = &self.writing {
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(written) => self.keep(written),
                Err(RecvTimeoutError::Timeout) => return,
                Err(RecvTimeoutError::Disconnected) => self.writing = None,
            }
        }
    }

    /// Takes the copies done since, without waiting.
    fn take_written(&mut self) {
        while let Some(rx) = &self.writing {
            match rx.try_recv() {
                Ok(written) => self.keep(written),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.writing = None,
            }
        }
    }

    fn keep(&mut self, (doc, written): Written) {
        let copy = match written {
            Ok(copy) => {
                self.failing.remove(&doc);
                if self.failing.is_empty() {
                    self.failed = None;
                    self.failure_told = false;
                }
                Some(copy)
            }
            Err((why, old)) => {
                log::warn!("recovery: a copy was not written in {}: {why}", self.root.display());
                self.not_written([doc], why);
                old
            }
        };
        match copy {
            Some(copy) if self.cancelled && !copy.reopened => remove(*copy),
            Some(copy) => {
                self.copies.insert(doc, copy);
            }
            None => {}
        }
    }

    /// The copies of `docs` were not written: to be told once, until they all are again. Nobody waits for one
    /// that was called off.
    fn not_written(&mut self, docs: impl IntoIterator<Item = u64>, why: String) {
        if self.cancelled {
            return;
        }
        self.failing.extend(docs);
        if !self.failure_told {
            self.failed = Some(why);
        }
    }
}

/// What `record.json` says.
struct Record {
    title: String,
    path: Option<String>,
    /// The workbook's file in the same folder.
    file: String,
    /// Milliseconds since 1970.
    saved: f64,
}

impl Record {
    fn read(dir: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(dir.join(RECORD)).map_err(|e| e.to_string())?;
        let record: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let text = |key: &str| record.get(key).and_then(Value::as_str).map(str::to_owned);
        // Only a name: the record can't point anywhere else.
        let file = text("file").filter(|file| ["book.xlsx", "book.xlsm"].contains(&file.as_str())).ok_or("it names no workbook")?;
        let saved = record.get("savedAtMs").and_then(Value::as_f64).unwrap_or_default();
        Ok(Self { title: text("title").unwrap_or_default(), path: text("path"), file, saved })
    }
}

fn open_recovered(app: &mut SheetApp, file: &Path, record: &Record) -> Result<u64, String> {
    app.open_recovered(&file.to_string_lossy(), &record.title, record.path.as_deref())
}

/// The copy in `dir`, taken by this process. `None` when there is none, or another process holds it.
fn found(dir: &Path) -> Result<Option<(Box<Copy>, Record)>, String> {
    let recorded = dir.join(RECORD).exists();
    if !recorded && !cut_short(dir) {
        return Ok(None);
    }
    let Some(lock) = take(dir).map_err(|e| format!("{LOCK}: {e}"))? else { return Ok(None) };
    let copy = Box::new(Copy { dir: dir.to_owned(), lock, of: None, reopened: true, tries: tries(dir) });
    if !recorded {
        remove(*copy);
        return Ok(None);
    }
    // Read under the lock: whoever held it may have deleted the copy meanwhile.
    if !dir.join(RECORD).exists() {
        return Ok(None);
    }
    let record = Record::read(dir).map_err(|e| format!("{RECORD}: {e}"))?;
    Ok(Some((copy, record)))
}

/// The starts in a row that the copy in `dir` ended.
fn tries(dir: &Path) -> u32 {
    match std::fs::read_to_string(dir.join(OPENING)) {
        // One that says nothing was there all the same.
        Ok(text) => text.trim().parse().unwrap_or(1),
        Err(_) => 0,
    }
}

/// Notes that `tries` starts did not get past the copy in `dir`.
fn mark(dir: &Path, tries: u32) {
    let file = dir.join(OPENING);
    let marked = if tries == 0 { std::fs::remove_file(&file) } else { replace(&file, tries.to_string().as_bytes()) };
    match marked {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => log::warn!("recovery: {}: {e}", file.display()),
        _ => {}
    }
}

fn cut_short(dir: &Path) -> bool {
    let age = std::fs::metadata(dir).and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok());
    age.is_some_and(|age| age > CUT_SHORT)
}

/// Takes the lock of the copy in `dir`: `None` when another process has it.
fn take(dir: &Path) -> std::io::Result<Option<File>> {
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(LOCK))?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Writes the copy of `work`, over the `old` one of the same workbook if there is one.
fn copy(root: &Path, old: Option<Box<Copy>>, work: Unsaved, fill: &dyn Fn(&Path, &Unsaved) -> Result<(), String>) -> Result<Box<Copy>, Failed> {
    let mut copy = match old {
        Some(old) => old,
        None => new_copy(root).map_err(|e| (e, None))?,
    };
    // One workbook the writer fails on must not take the others with it.
    let filled = catch_unwind(AssertUnwindSafe(|| fill(&copy.dir, &work))).unwrap_or_else(|_| Err("internal error".into()));
    match filled {
        Ok(()) => {
            copy.of = Some(work);
            Ok(copy)
        }
        // What was there before stays.
        Err(e) if copy.reopened || copy.of.is_some() => Err((e, Some(copy))),
        Err(e) => {
            remove(*copy);
            Err((e, None))
        }
    }
}

fn new_copy(root: &Path) -> Result<Box<Copy>, String> {
    let mut id = [0u8; 16];
    getrandom::fill(&mut id).map_err(|e| e.to_string())?;
    let dir = root.join(id.iter().map(|byte| format!("{byte:02x}")).collect::<String>());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let lock = take(&dir).map_err(|e| e.to_string())?.ok_or("another process has its lock")?;
    Ok(Box::new(Copy { dir, lock, of: None, reopened: false, tries: 0 }))
}

fn fill(dir: &Path, work: &Unsaved) -> Result<(), String> {
    let file = dir.join(work.file_name());
    let bytes = work.bytes(&file.to_string_lossy())?;
    replace_on_disk(&file, &bytes).map_err(|e| e.to_string())?;
    let record = json!({"title": work.title, "path": work.path, "file": work.file_name(), "savedAtMs": localsheets_ui_egui::now_ms()});
    replace_on_disk(&dir.join(RECORD), record.to_string().as_bytes()).map_err(|e| e.to_string())
}

/// Deletes a copy this process holds. The record goes first: whatever stops halfway leaves nothing to
/// open.
fn remove(copy: Copy) {
    let Copy { dir, lock, .. } = copy;
    let gone = |file: &str| match std::fs::remove_file(dir.join(file)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    let files = [RECORD, "book.xlsx", "book.xlsm"].iter().try_for_each(|file| gone(file));
    drop(lock);
    let removed = files.and_then(|()| std::fs::remove_dir_all(&dir));
    if let Err(e) = removed {
        log::warn!("recovery: {} stays behind: {e}", dir.display());
    }
}

#[cfg(test)]
#[path = "recovery_tests.rs"]
#[allow(clippy::disallowed_methods)] // the clock of the machine, for deadlines
mod tests;
