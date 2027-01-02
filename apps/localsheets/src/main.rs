//! Local Sheets desktop app.
//!
//! Usage: `localsheets [--control <port> [--control-token <token>]] [--sample [name]] [--] [files…]`;
//! `--help` prints `USAGE`.
//!
//! `--control <port>` (or `LOCALSHEETS_CONTROL_PORT`) starts a localhost JSON-lines control
//! server: `{"id":1,"method":"ui.inspect","params":{}}` → `{"id":1,"ok":true,"result":…}`.
//! The first line of each connection must carry the token (`docs/control-protocol.md`).
//! See `localsheets_ui_egui::control` and `docs/control-protocol.md` for the methods.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[cfg(target_os = "macos")]
mod apple_events;
mod args;
mod control_server;
#[cfg(any(target_os = "macos", test))]
mod graphics;
mod logging;
#[cfg(target_os = "macos")]
mod native_menu;
mod prefs;
mod print;
mod recovery;
#[cfg(test)]
mod test_temp;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use craft_platform::graphics::{FailureText, Launch, OpenGlProbe};
use localsheets_engine::Session;
use localsheets_ui_egui::doc_windows::DocWindows;
use localsheets_ui_egui::i18n::Language;
use localsheets_ui_egui::{ClipboardBusy, CopyError, Services, SheetApp};
use prefs::Prefs;
use recovery::Recovery;
use serde_json::json;

/// The app and what the desktop keeps around it.
struct App {
    app: SheetApp,
    /// A native window per workbook window.
    windows: DocWindows,
    /// `None` in a run without preferences.
    prefs: Option<Prefs>,
    /// The copies of the unsaved workbooks; the same.
    recovery: Option<Recovery>,
    #[cfg(target_os = "macos")]
    menu: Option<native_menu::NativeMenu>,
    /// The files Finder hands over.
    #[cfg(target_os = "macos")]
    finder: fmv_macos_events::Inbox,
}

impl App {
    fn save_prefs(&mut self, wait: std::time::Duration) {
        if let Some(prefs) = &mut self.prefs {
            prefs.save(&self.app, wait);
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        {
            if self.menu.is_none() && std::env::var_os("LOCALSHEETS_NO_NATIVE_MENU").is_none() {
                self.menu = Some(native_menu::NativeMenu::install(ctx));
            }
            if let Some(m) = &mut self.menu {
                m.poll(&mut self.app, ctx, self.windows.focused_viewport());
            }
            apple_events::poll(&self.finder, &mut self.app, ctx);
        }
        self.app.logic(ctx);
        self.windows.logic(&mut self.app, ctx);
        #[allow(clippy::disallowed_methods)] // the desktop app reads the clock here on purpose
        if let Some(prefs) = &mut self.prefs {
            prefs.tick(&self.app, ctx, Instant::now());
        }
        if let Some(recovery) = &mut self.recovery
            && recovery.tick(&mut self.app)
        {
            ctx.request_repaint();
        }
        #[allow(clippy::disallowed_methods)] // the desktop app reads the clock here on purpose
        if let Some(recovery) = &mut self.recovery
            && let Some(sleep) = recovery.keep_up(&mut self.app, Instant::now())
        {
            ctx.request_repaint_after(sleep);
        }
        stay_open_while_printing(&mut self.app, ctx);
    }
    /// Forwards raw input to the shared app, then opens every non-empty dropped file path as a workbook.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.app.raw_input_hook(ctx, raw);
        // Files dropped on the window open as workbooks.
        for f in std::mem::take(&mut raw.dropped_files) {
            if let Some(p) = f.path().to_str().map(str::to_string).filter(|p| !p.is_empty()) {
                self.app.open_path(&p);
            }
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.windows.show(&mut self.app, ui);
    }
    /// The user signs out or the system shuts down (Windows alone says so). Nothing is asked and no file of
    /// the person's is written, with AutoSave on or off: the copies come back at the next start, and
    /// `on_exit` does not run.
    fn on_session_end(&mut self, ending: &eframe::SessionEnding) {
        #[allow(clippy::disallowed_methods)] // the desktop app reads the clock here on purpose
        let deadline = Instant::now() + recovery::WAIT;
        if ending.phase == eframe::SessionEndPhase::Cancelled {
            if let Some(recovery) = &mut self.recovery {
                recovery.session_goes_on(&self.app);
            }
            return;
        }
        self.save_prefs(prefs::LOCK_WAIT_AT_SESSION_END);
        if let Some(recovery) = &mut self.recovery {
            recovery.session_ending(&self.app, deadline);
        }
    }
    fn on_exit(&mut self) {
        print::finish_pending_jobs();
        self.save_prefs(prefs::LOCK_WAIT);
        if let Some(recovery) = &mut self.recovery {
            recovery.close(&self.app);
        }
        // macOS (#117): end the process here, before eframe tears the window down. AccessKit's
        // macOS adapter subclasses the window's content view and restores its class on teardown;
        // AppKit's Touch Bar support observes that view (KVO), so in the next display cycle
        // `-[_NSTouchBarFinderObservation invalidate]` throws "not registered" and the quit ends
        // in a crash report. eframe calls `on_exit` on every way of quitting (Quit/⌘Q, the Dock,
        // the close button, `app.quit`), and nothing after it is needed: the preferences are
        // saved and the log file is unbuffered. eframe does the same when it doesn't
        // run-and-return. `on_exit` only runs once the app exists, never on a failed start.
        #[cfg(target_os = "macos")]
        std::process::exit(0);
    }
}

/// Calls off a close of the app while it prints. The next one asks again about what is unsaved by then.
fn stay_open_while_printing(app: &mut SheetApp, ctx: &egui::Context) {
    if app.printing.busy() && ctx.input(|input| input.viewport().close_requested()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        app.allow_close = false;
    }
}

/// The settings folder: the preferences and, in `logs`, the log files.
fn config_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/LocalSheets"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("LocalSheets"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|c| c.join("localsheets"))
    }
}

/// Where the copies of the unsaved workbooks go: beside the settings, but on Windows in the part of the
/// profile that stays on the computer. A roaming one would carry whole workbooks to a server at every
/// sign-out, and open them on another computer.
///
/// `local` is `%LOCALAPPDATA%`, which no other system has.
fn recovery_dir(settings: &Path, local: Option<std::ffi::OsString>) -> PathBuf {
    let local = local.filter(|dir| cfg!(windows) && !dir.is_empty());
    local.map_or_else(|| settings.to_owned(), |dir| PathBuf::from(dir).join("LocalSheets")).join("recovery")
}

/// Runs without preferences (`LOCALSHEETS_NO_PREFS`, agents' test runs) neither read nor write
/// them, and keep no log file.
fn prefs_enabled() -> bool {
    std::env::var_os("LOCALSHEETS_NO_PREFS").is_none()
}

/// Read the system clipboard through the shared handle, creating it on first use. `None` when it has nothing of
/// the kind.
fn read_clipboard<T>(
    handle: &RefCell<Option<arboard::Clipboard>>,
    mut read: impl FnMut(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
) -> Result<Option<T>, ClipboardBusy> {
    let Ok(mut clipboard) = handle.try_borrow_mut() else { return Ok(None) };
    if clipboard.is_none() {
        *clipboard = arboard::Clipboard::new().ok();
    }
    let Some(clipboard) = clipboard.as_mut() else { return Ok(None) };
    match unless_occupied(|| read(clipboard), || std::thread::sleep(CLIPBOARD_WAIT)) {
        Ok(value) => Ok(Some(value)),
        Err(arboard::Error::ClipboardOccupied) => Err(ClipboardBusy),
        Err(_) => Ok(None),
    }
}

/// `write`, which puts a copy on the clipboard, again after `wait` while another program has it open.
fn publish(write: impl FnMut() -> Result<(), arboard::Error>, wait: impl FnMut()) -> Result<(), CopyError> {
    unless_occupied(write, wait).map_err(copy_error)
}

/// Why a copy did not go out, once `arboard` gave up.
fn copy_error(error: arboard::Error) -> CopyError {
    match error {
        arboard::Error::ClipboardOccupied => CopyError::Busy,
        other => CopyError::Other(other.to_string()),
    }
}

/// How many times the clipboard changed since the person signed in, whichever program did it. Only Windows counts.
fn clipboard_count() -> Option<u32> {
    #[cfg(windows)]
    return clipboard_win::raw::seq_num().map(std::num::NonZeroU32::get);
    #[cfg(not(windows))]
    None
}

/// How many more times an occupied clipboard is tried, and the wait before each. The window waits too, so it is
/// short: `arboard` itself tries for some 25 ms each time, which makes about a fifth of a second in all.
const CLIPBOARD_RETRIES: usize = 3;
const CLIPBOARD_WAIT: std::time::Duration = std::time::Duration::from_millis(30);

/// `read`, or a write, again after `wait` while another program has the clipboard open.
fn unless_occupied<T>(mut read: impl FnMut() -> Result<T, arboard::Error>, mut wait: impl FnMut()) -> Result<T, arboard::Error> {
    for _ in 0..CLIPBOARD_RETRIES {
        match read() {
            Err(arboard::Error::ClipboardOccupied) => wait(),
            done => return done,
        }
    }
    read()
}

/// The name and the types (label, extension) the Save dialog offers for `suggested`. The suggested name's
/// type comes first: an export asks for .pdf, .csv or .html, a workbook with VBA macros for .xlsm, the only
/// one that keeps them.
fn save_offer(suggested: &str) -> (String, Vec<(&'static str, &'static str)>) {
    let mut types = vec![
        ("Excel Workbook (.xlsx)", "xlsx"),
        ("Excel Macro-Enabled Workbook (.xlsm)", "xlsm"),
        ("CSV UTF-8 (.csv)", "csv"),
        ("Web Page (.html)", "html"),
        ("PDF (.pdf)", "pdf"),
    ];
    let path = Path::new(suggested);
    let stem = path.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Book1");
    let ext = path.extension().and_then(std::ffi::OsStr::to_str).unwrap_or_default();
    // Stable: the others keep their order.
    types.sort_by_key(|(_, x)| !ext.eq_ignore_ascii_case(x));
    let ext = types.first().map_or("xlsx", |(_, x)| *x);
    (format!("{stem}.{ext}"), types)
}

fn services() -> Services {
    // Keep the owner alive: X11/Wayland serve clipboard data from this handle.
    let clipboard: Rc<RefCell<Option<arboard::Clipboard>>> = Rc::default();
    let (html_clipboard, text_clipboard) = (clipboard.clone(), clipboard.clone());
    let (image_clipboard, files_clipboard) = (clipboard.clone(), clipboard.clone());
    Services {
        copy_html: Some(Box::new(move |html, text| {
            let mut clipboard = clipboard.borrow_mut();
            if clipboard.is_none() {
                *clipboard = Some(arboard::Clipboard::new().map_err(copy_error)?);
            }
            let Some(clipboard) = clipboard.as_mut() else { return Err(CopyError::Other("clipboard unavailable".into())) };
            publish(|| clipboard.set_html(html, Some(text)), || std::thread::sleep(CLIPBOARD_WAIT))
        })),
        paste_html: Some(Box::new(move || read_clipboard(&html_clipboard, |clipboard| clipboard.get().html()))),
        paste_text: Some(Box::new(move || read_clipboard(&text_clipboard, |clipboard| clipboard.get_text()))),
        clipboard_count: Some(Box::new(clipboard_count)),
        paste_image: Some(Box::new(move || {
            let image = read_clipboard(&image_clipboard, |clipboard| clipboard.get_image()).ok().flatten()?;
            image::RgbaImage::from_raw(u32::try_from(image.width).ok()?, u32::try_from(image.height).ok()?, image.bytes.into_owned())
        })),
        paste_files: Some(Box::new(move || {
            read_clipboard(&files_clipboard, |clipboard| clipboard.get().file_list()).ok().flatten().unwrap_or_default()
        })),
        pick_open: Some(Box::new(|| {
            rfd::FileDialog::new()
                .add_filter("Spreadsheets", &["xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv", "txt", "slk", "json"])
                .add_filter("Excel Workbook", &["xlsx", "xlsm"])
                .add_filter("Excel 97-2003 Workbook (import)", &["xls"])
                .add_filter("Excel Binary Workbook (data import)", &["xlsb"])
                .add_filter("OpenDocument Spreadsheet (data import)", &["ods"])
                .add_filter("CSV", &["csv"])
                .pick_file()
                .and_then(|p| p.to_str().map(str::to_string))
        })),
        pick_picture: Some(Box::new(|| {
            rfd::FileDialog::new()
                .add_filter("Pictures (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
                .and_then(|p| p.to_str().map(str::to_string))
        })),
        pick_save: Some(Box::new(|suggested: &str| {
            let (name, types) = save_offer(suggested);
            let mut dialog = rfd::FileDialog::new().set_file_name(name);
            for (label, ext) in types {
                dialog = dialog.add_filter(label, &[ext]);
            }
            dialog.save_file().and_then(|p| p.to_str().map(str::to_string))
        })),
        open_url: Some(Box::new(|url: &str| open_with_system(url))),
        printers: Some(print::discover()),
        print_native: Some(print::submit()),
        ..Default::default()
    }
}

/// Opens a URL or file with the system's default application.
fn open_with_system(target: &str) {
    // Last line of defence behind `link.open` and the click prompt: the system only ever gets
    // http, https and mailto addresses.
    let localsheets_engine::links::LinkKind::External(target) = localsheets_engine::links::classify(target) else {
        log::warn!("refused to open {target:?}: only http, https and mailto links are opened");
        return;
    };
    let target = target.as_str();
    let cmd = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(cmd).arg(target).spawn() {
        log::warn!("{cmd} {target}: {e}");
    }
}

fn icon() -> Option<egui::IconData> {
    #[cfg(target_os = "macos")]
    let bytes = include_bytes!("../../../assets/app-icon/localsheets-macos-512.png");
    #[cfg(not(target_os = "macos"))]
    let bytes = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/com.local.localsheets.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    Some(egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() })
}

const USAGE: &str = "\
localsheets — the Local Sheets desktop app

USAGE:
  localsheets [--sample [NAME]] [--control PORT [--control-token TOKEN]] [--] [FILE…]

OPTIONS:
  --sample [NAME]         open a sample workbook (sales when no name is given)
  --control PORT          start the localhost control server on PORT, for agents and scripts
                          (or set LOCALSHEETS_CONTROL_PORT); see docs/control-protocol.md
  --control-token TOKEN   the token its clients must send, instead of a new one in a file
                          (or set LOCALSHEETS_CONTROL_TOKEN)
  --                      everything after it is a file, a name that begins with - too
  -V, --version           print the version
  -h, --help              print this help
";

/// Prints `text` and ends well. Unlike `print!`, a closed standard output can't panic.
fn print_and_exit(text: &str) -> ExitCode {
    match std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        // Whoever read it has gone: `localsheets --help | head -1`.
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Says on standard error why the app ends here. The exit code tells it when nobody reads that.
fn fail(why: &str, code: u8) -> ExitCode {
    let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("localsheets: {why}\n"));
    ExitCode::from(code)
}

/// Commands catch their panics (`Session::execute`), but the default hook only prints to standard
/// error; this one sends every panic, caught or not, to the log file too, with a backtrace when
/// `RUST_BACKTRACE` is set.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let trace = std::backtrace::Backtrace::capture();
        let report = if trace.status() == std::backtrace::BacktraceStatus::Captured {
            format!("internal error: {info}\n{trace}")
        } else {
            format!("internal error: {info}")
        };
        // Standard error and the log file; standard error alone when RUST_LOG turned errors off.
        if log::log_enabled!(log::Level::Error) {
            log::error!("{report}");
        } else {
            // `eprintln!` panics on a broken stderr pipe, and a panic inside the panic hook aborts.
            let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("localsheets: {report}\n"));
        }
    }));
}

/// How the window opens (`craft_platform::graphics`): on Windows never Vulkan, whose enumeration
/// crashes inside some Intel drivers (#120), OpenGL only where DirectX 12 has no usable GPU and its
/// driver loads in a copy of the app, shaders compiled with FXC, which needs no DLL of ours (#339,
/// #354), and a second start when the first finds no graphics.
///
/// When nothing opens, a message says so in `language`, unless a program drives the app (`automated`).
/// The record of the start goes to `graphics.log` in `logs`.
fn graphics(opengl: OpenGlProbe, automated: bool, logs: Option<&Path>, language: Language) -> Launch {
    let text = FailureText::default().translated(|source| language.tr(source).to_owned());
    Launch::new("Local Sheets").probe_opengl(opengl).automated(automated).record_in(logs.map(|dir| dir.join("graphics.log"))).failure_text(text)
}

/// Opens a file whose name isn't valid Unicode. The engine keeps paths as text, so the workbook has
/// the file's name but no file: Save asks where to put it.
fn open_non_unicode(app: &mut SheetApp, path: &Path) {
    let name = path.to_string_lossy().into_owned();
    let read = std::fs::metadata(path).and_then(|found| {
        // Not a pipe or a device, whose read may never end.
        if found.is_file() { std::fs::read(path) } else { Err(std::io::Error::other("only regular files can be opened")) }
    });
    let opened = read
        .map_err(|e| format!("{name}: {e}"))
        .and_then(|bytes| app.run("file.open", json!({"name": name, "base64": localsheets_engine::io::base64_encode(&bytes)})));
    match opened {
        Ok(opened) => app.after_open(None, &opened),
        Err(e) => app.message = Some(("Local Sheets".into(), e)),
    }
    app.after_engine();
}

/// The app with its preferences (in `settings`), the workbooks that the end of the last session left
/// unsaved (in `copies`) and what it was asked to open. Made before there is a window: a start
/// that finds no graphics leaves it for the next one.
fn create(request: &args::Request, settings: Option<&Path>, copies: Option<PathBuf>) -> (SheetApp, Option<Prefs>, Option<Recovery>) {
    let mut session = Session::new();
    if let Some(s) = &request.sample
        && let Err(e) = session.execute("file.new", json!({"sample": s}))
    {
        log::warn!("sample {s}: {e}");
    }
    let mut app = SheetApp::new(session, services());
    app.use_system();
    app.start_update_check();
    let prefs = settings.map(|dir| Prefs::load(&mut app, dir));
    // In the language just loaded.
    let mut recovery = copies.map(Recovery::new);
    if let Some(recovery) = &mut recovery {
        recovery.reopen(&mut app);
    }
    // Stamp the startup workbook's author from the persisted user name.
    if app.session.documents().is_empty() {
        app.session.new_workbook();
    }
    app.after_engine(); // Show warnings from the sample.
    // Files named on the command line (a double-click on Windows and Linux) open as File › Open
    // opens them: a password-protected one asks for its password, and errors are shown, not
    // only logged. Each replaces the untouched blank Book1, as a file opened from Finder does.
    for f in &request.files {
        app.open_path(f);
    }
    for f in &request.other_files {
        open_non_unicode(&mut app, f);
    }
    (app, prefs, recovery)
}

fn main() -> ExitCode {
    // First of all. Windows: `Launch` may start a copy of this program just to see whether the OpenGL
    // driver loads; in that copy this ends the process. Whatever came before would run in the copy
    // too: the update helper's arguments, the log.
    let opengl = craft_platform::graphics::answer_opengl_probe();

    // The restart helper a self-update spawns: it finishes the swap and relaunches, then exits.
    if let Some(done) = craft_update::self_update::finish(&localsheets_ui_egui::UPDATE_APP, &std::env::args_os().skip(1).collect::<Vec<_>>()) {
        return done.map_or_else(|e| fail(&format!("the update helper failed: {e}"), 1), |_| ExitCode::SUCCESS);
    }
    // Before anything with an effect: what only prints, and a command line with something wrong in it,
    // leave no folder, file or window behind.
    let mut request = match args::read(std::env::args_os().skip(1)) {
        args::Asked::Open(request) => request,
        args::Asked::Version => return print_and_exit(&format!("Local Sheets {}\n", env!("CARGO_PKG_VERSION"))),
        args::Asked::Help => return print_and_exit(USAGE),
        args::Asked::Refused(why) => return fail(&why, 2),
    };
    // So the panic hook and every start-up warning are recorded (`logging`): kept until the file opens.
    let logger = logging::install();
    install_panic_hook();
    if request.control_port.is_none()
        && let Ok(port) = std::env::var("LOCALSHEETS_CONTROL_PORT")
    {
        request.control_port = port.trim().parse::<std::num::NonZeroU16>().ok().map(std::num::NonZeroU16::get);
        if request.control_port.is_none() {
            log::warn!("LOCALSHEETS_CONTROL_PORT is not a port number from 1 to 65535: no control channel");
        }
    }
    let control_token = request.control_token.take().or_else(|| std::env::var("LOCALSHEETS_CONTROL_TOKEN").ok());
    // Runs without preferences (agents' test runs) have no settings folder. The log file lives in it,
    // next to the preferences; records logged until now are written to it first. Runs without
    // preferences log to standard error only, so they don't rotate away the user's own logs.
    let settings = config_dir().filter(|_| prefs_enabled());
    let logs = settings.as_deref().map(|dir| dir.join("logs"));
    if let Some(logger) = logger {
        match &logs {
            Some(dir) => match logger.attach_dir(dir) {
                Ok(path) => log::info!("Local Sheets {}, log file {}", env!("CARGO_PKG_VERSION"), path.display()),
                // Standard error only by now (`attach_dir` gave up on the file); unlike `eprintln!`, never panics.
                Err(e) => log::warn!("no log file: {e}"),
            },
            None => logger.no_file(),
        }
    }
    let (mut app, prefs, recovery) =
        create(&request, settings.as_deref(), settings.as_deref().map(|dir| recovery_dir(dir, std::env::var_os("LOCALAPPDATA"))));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Local Sheets")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([640.0, 420.0])
        .with_app_id("com.local.localsheets")
        .with_drag_and_drop(true);
    if cfg!(target_os = "macos") {
        viewport = viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false);
    }
    if let Some(i) = icon() {
        viewport = viewport.with_icon(i);
    }
    let window_builder = viewport.clone();
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(unix)]
    let mut options = options;
    // Intel Macs: Metal's compiler aborts on wgpu's indirect-validation shaders (see graphics.rs).
    #[cfg(target_os = "macos")]
    graphics::configure_indirect_validation(&mut options, graphics::skips_indirect_validation(true, cfg!(target_arch = "x86_64")));
    // winit has no file drag-and-drop on Wayland (only on X11), so dropping files from the file
    // manager showed a "no" cursor. Run through XWayland when it's there; LOCALSHEETS_WAYLAND=1
    // keeps the native Wayland backend.
    #[cfg(all(unix, not(target_os = "macos")))]
    if std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty()) && std::env::var_os("LOCALSHEETS_WAYLAND").is_none() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            b.with_x11();
        }));
    }
    // Registered before the event loop starts, so it catches the Finder event that launched us as
    // well as later ones. Lives until the event loop returns; the app creator only borrows it.
    #[cfg(target_os = "macos")]
    let apple_events = apple_events::AppleEvents::install();
    #[cfg(target_os = "macos")]
    let apple_events = &apple_events;
    let control_port = request.control_port;
    let launch = graphics(opengl, control_port.is_some(), logs.as_deref(), app.ui.language);
    launch.run_to_exit_code(
        options,
        Box::new(move |cc| {
            SheetApp::setup_context_for_language(&cc.egui_ctx, app.ui.dark, app.ui.language);
            // Linux: the desktop's light/dark choice, which winit does not report.
            craft_desktop_theme::follow(&cc.egui_ctx);
            if let Some(port) = control_port {
                match control_server::start(port, control_token, cc.egui_ctx.clone()) {
                    Ok(rx) => app.control_rx = Some(rx),
                    Err(e) => log::error!("control channel on port {port}: {e}"),
                }
            }
            let windows = DocWindows::new(&mut app, window_builder, DocWindows::platform_quits_with_last_window());
            Ok(Box::new(App {
                app,
                windows,
                prefs,
                recovery,
                #[cfg(target_os = "macos")]
                menu: None,
                #[cfg(target_os = "macos")]
                finder: apple_events.connect(&cc.egui_ctx),
            }))
        }),
    )
}

#[cfg(test)]
mod packaging_tests {
    use localsheets_engine::io::FileKind;

    /// The text between `start` and `end` that follows each `marker` in `text`, sorted (e.g. the
    /// `xlsb` in `Classes\.xlsb\OpenWithProgids`).
    fn extensions(text: &str, marker: &str, start: &str, end: char) -> Vec<String> {
        let mut v: Vec<String> = text.split(marker).skip(1).filter_map(|s| s.split_once(start)?.1.split(end).next()).map(str::to_string).collect();
        v.sort();
        v
    }

    /// macOS Open With (`CFBundleDocumentTypes`) offers Local Sheets for the same files as Windows
    /// Open with, and Local Sheets opens each of them. #321 added `.xlsb` and `.ods` on Windows and
    /// Linux only.
    #[test]
    fn macos_and_windows_offer_the_same_file_types() {
        let plist = include_str!("../../../packaging/macos/Info.plist.in");
        let wxs = include_str!("../../../packaging/windows/localsheets.wxs");
        let mac = extensions(plist, "<key>CFBundleTypeExtensions</key>", "<string>", '<');
        // Only the "Open with" keys: the installer also writes .xlsx's own class and New-menu entry.
        let mut win: Vec<String> = wxs
            .split("Key=\"Software\\Classes\\.")
            .skip(1)
            .filter_map(|s| s.split_once('\\').filter(|(_, rest)| rest.starts_with("OpenWithProgids\"")).map(|(ext, _)| ext.to_string()))
            .collect();
        win.sort();
        assert!(mac.iter().any(|e| e == "xlsx"), "Info.plist.in extensions not found: {mac:?}");
        assert_eq!(mac, win);
        for ext in &mac {
            assert!(FileKind::from_path(&format!("book.{ext}")).is_some(), "Local Sheets doesn't open .{ext}");
        }
    }
}

#[cfg(test)]
mod clipboard_tests {
    use super::*;

    #[test]
    fn only_an_occupied_clipboard_is_read_again_and_not_for_ever() {
        let tries = |answers: &[fn() -> Result<u8, arboard::Error>]| {
            let (mut reads, mut waits) = (0, 0);
            let read = || {
                reads += 1;
                answers.get(reads - 1).or(answers.last()).unwrap()()
            };
            let result = unless_occupied(read, || waits += 1);
            (result.ok(), reads, waits)
        };
        let occupied: fn() -> Result<u8, arboard::Error> = || Err(arboard::Error::ClipboardOccupied);
        assert_eq!(tries(&[|| Ok(1)]), (Some(1), 1, 0));
        assert_eq!(tries(&[|| Err(arboard::Error::ContentNotAvailable)]), (None, 1, 0), "no text is an answer");
        assert_eq!(tries(&[occupied, occupied, || Ok(2)]), (Some(2), 3, 2));
        assert_eq!(tries(&[occupied]), (None, CLIPBOARD_RETRIES + 1, CLIPBOARD_RETRIES));
    }

    #[test]
    fn a_copy_waits_for_an_occupied_clipboard_and_then_says_so() {
        let copy = |free_at: usize| {
            let mut tries = 0;
            let write = || {
                tries += 1;
                if tries < free_at { Err(arboard::Error::ClipboardOccupied) } else { Ok(()) }
            };
            let copied = publish(write, || ());
            (copied, tries)
        };
        assert_eq!(copy(1), (Ok(()), 1));
        assert_eq!(copy(3), (Ok(()), 3));
        assert_eq!(copy(usize::MAX), (Err(CopyError::Busy), CLIPBOARD_RETRIES + 1));
        // One that does not take it is not asked again.
        let mut tries = 0;
        let refuse = || {
            tries += 1;
            Err(arboard::Error::ConversionFailure)
        };
        assert!(matches!(publish(refuse, || ()), Err(CopyError::Other(_))));
        assert_eq!(tries, 1);
    }
}

#[cfg(test)]
mod start_tests {
    use super::*;

    /// The copy of the app that tries the OpenGL driver runs `main` down to the probe, and no further.
    #[test]
    fn main_answers_the_opengl_probe_before_anything_else() {
        if let Err(why) = craft_platform::graphics::main_answers_first(include_str!("main.rs")) {
            panic!("{why}");
        }
    }

    /// The message that nothing opens is the only one the person gets.
    #[test]
    fn every_line_of_the_message_that_nothing_opens_is_translated() {
        for language in Language::ALL.into_iter().filter(|language| *language != Language::En) {
            let lines = std::cell::Cell::new(0);
            let _text = FailureText::default().translated(|source| {
                lines.set(lines.get() + 1);
                let line = language.tr(source);
                assert_ne!(line, source, "{language:?}");
                for name in ["{app}", "{backends}", "WGPU_BACKEND"] {
                    assert_eq!(line.contains(name), source.contains(name), "{language:?}: {name} in {line}");
                }
                line.to_owned()
            });
            assert_eq!(lines.get(), 9, "{language:?}");
        }
    }

    /// A close that was let through and then called off by a print job let every later one through: what
    /// changed meanwhile was gone without a question.
    #[test]
    fn a_close_called_off_by_printing_does_not_let_the_next_one_through() {
        let mut session = Session::new();
        session.new_workbook();
        let (answer, print) = std::sync::mpsc::channel();
        let print = RefCell::new(Some(print));
        let submit = move |_, _| print.borrow_mut().take().expect("one job");
        let mut app = SheetApp::new(session, Services { print_native: Some(Box::new(submit)), ..Default::default() });
        app.follow_active_window();
        app.printing.printers = vec![localsheets_ui_egui::printing::Printer { name: "Test".into(), label: String::new(), default: true }];
        app.run("cell.set", json!({"cell": "A1", "input": "12"})).expect("something to print");
        app.run("ui.printSettings", json!({"printer": "Test"})).expect("the printer");
        app.run("ui.printSubmit", json!({"sheets": "active"})).expect("the job");
        assert!(app.printing.busy());
        let step = |app: &mut SheetApp, close: bool| {
            let mut input = egui::RawInput::default();
            if close {
                input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
            }
            let mut output = egui::Context::default().run_ui(input, |ui| stay_open_while_printing(app, ui.ctx()));
            output.textures_delta.clear();
            let sent = output.viewport_output.into_values().flat_map(|view| view.commands);
            sent.filter(|command| *command == egui::ViewportCommand::CancelClose).count()
        };
        app.allow_close = true;
        assert_eq!((step(&mut app, false), app.allow_close), (0, true), "nobody closes it");
        assert_eq!((step(&mut app, true), app.allow_close), (1, false));
        drop(answer);
    }

    #[test]
    fn the_copies_go_where_the_profile_does_not_roam() {
        let settings = Path::new("Roaming").join("LocalSheets");
        let beside = settings.join("recovery");
        let local = Path::new("Local").join("LocalSheets").join("recovery");
        assert_eq!(recovery_dir(&settings, None), beside);
        assert_eq!(recovery_dir(&settings, Some("".into())), beside);
        assert_eq!(recovery_dir(&settings, Some("Local".into())), if cfg!(windows) { local } else { beside });
    }

    #[test]
    fn the_save_dialog_offers_the_type_of_the_suggested_name_first() {
        for (suggested, name, first) in [
            ("Book1", "Book1.xlsx", "xlsx"),
            ("Old.xls", "Old.xlsx", "xlsx"),
            ("Budget.xlsm", "Budget.xlsm", "xlsm"),
            ("Budget.XLSM", "Budget.xlsm", "xlsm"),
            ("Report.pdf", "Report.pdf", "pdf"),
        ] {
            let (offered, types) = save_offer(suggested);
            assert_eq!((offered.as_str(), types[0].1, types.len()), (name, first, 5), "{suggested}");
        }
    }

    /// The desktop app as the system finds it when the session ends: the preferences and the copies are
    /// written at both phases, no window is asked anything, and a session that goes on leaves nothing.
    /// (No macOS: it never says so, and the app there has parts of the running system in it.)
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_end_of_the_session_writes_preferences_and_copies_and_asks_nothing() {
        use eframe::App as _;
        let dir = test_temp::Folder::new("session-end");
        let mut app = SheetApp::new(Session::new(), Services::default());
        let prefs = Prefs::load(&mut app, dir.path());
        app.session.new_workbook();
        let windows = DocWindows::new(&mut app, egui::ViewportBuilder::default(), false);
        app.run("cell.set", json!({"cell": "A1", "input": "12"})).expect("a change");
        app.ui.dark = true;
        // AutoSave stops the clock, not this.
        app.ui.autosave = false;
        // Nor does this, but a session that goes on would keep the copies.
        app.ui.recovery_copies = false;
        let recovery = Some(Recovery::new(dir.path().join("recovery")));
        let mut desktop = App { app, windows, prefs: Some(prefs), recovery };
        let copies = || std::fs::read_dir(dir.path().join("recovery")).map_or(0, |all| all.count());
        for phase in [eframe::SessionEndPhase::Query, eframe::SessionEndPhase::Ending] {
            desktop.on_session_end(&eframe::SessionEnding::new(phase));
            assert_eq!(copies(), 1, "{phase:?}");
        }
        let ui = std::fs::read_to_string(dir.path().join("ui.json")).expect("the preferences");
        assert!(ui.contains("\"dark\": true"), "{ui}");
        assert!(desktop.app.dialog.is_none() && !desktop.app.allow_close);
        assert!(desktop.app.session.active().is_some_and(|doc| doc.is_dirty() && doc.path.is_none()));
        desktop.on_session_end(&eframe::SessionEnding::new(eframe::SessionEndPhase::Cancelled));
        assert_eq!(copies(), 0);
    }
}
