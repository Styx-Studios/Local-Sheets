//! No test touches the system of whoever runs it: the clipboard, the printers, the file dialogs, the
//! app's real folders (settings, recovery, the updater's `window.lock`, the control token's), the AI's
//! keys.
//!
//! Said of the text of the sources, so nothing of the system is touched to prove it: a test that called
//! the real thing to see it refuse would erase what the person had copied on the day the refusal is gone.
//!
//! Known limits: only `apps` and `crates` are read, not `libs/` or `xtask/`; what a macro puts together is
//! not seen; and a test that calls a function of the app which itself reaches the system passes, unless
//! `NOT_IN_TESTS` names it. The `#[ignore]` tests of the AI read a real key when a person runs them. What is
//! only read is not here: the fonts installed and the language of the system.

use std::path::{Path, PathBuf};

const SYSTEM: &str = "crates/ui-egui/src/system.rs";
const MAIN: &str = "apps/localsheets/src/main.rs";
const CONTROL: &str = "apps/localsheets/src/control_server.rs";
const AI: &str = "crates/ui-egui/src/ai.rs";
const TOKEN: &str = "crates/mcp/src/control_auth.rs";
const MCP: &str = "crates/mcp/src/backend.rs";
const MCP_TESTS: &str = "crates/mcp/src/tests.rs";
const AI_TESTS: &str = "crates/ai/tests/sse_e2e.rs";
/// Run the program and the command line for the tests, in folders of their own.
const RUN: &str = "apps/localsheets/tests/it/run.rs";
const CLI: &str = "apps/localsheets-cli/tests/it/main.rs";
const CLI_TOKEN: &str = "apps/localsheets-cli/tests/it/control_token.rs";

/// What reaches the system, as whole words of the Rust that says it, and the only files that may.
const REACHES: [(&str, &[&str]); 41] = [
    // The clipboard and the native file dialogs.
    ("arboard", &[MAIN]),
    ("clipboard_win", &[MAIN]),
    ("wl_clipboard_rs", &[]),
    ("rfd", &[MAIN]),
    (".pick_file()", &[MAIN]),
    (".pick_folder()", &[]),
    (".save_file()", &[MAIN]),
    ("MessageDialog", &[]),
    // The printers.
    ("craft_print", &["apps/localsheets/src/print.rs"]),
    // The AI's connections and their keys.
    ("load_all", &[AI]),
    ("save_all", &[AI]),
    ("set_key", &[AI]),
    ("has_key", &[]),
    ("key_for_models", &[AI]),
    ("LiveBackend", &[AI, "crates/ai/src/backend.rs", "crates/ai/src/lib.rs"]),
    ("keyring", &[]),
    // The network.
    ("ureq", &[]),
    ("craft_update::Http", &[]),
    ("UdpSocket", &[]),
    ("UnixListener", &[]),
    ("TcpStream", &[CONTROL, MCP, CLI_TOKEN, AI_TESTS]),
    ("TcpListener", &[CONTROL, MCP_TESTS, CLI_TOKEN, AI_TESTS]),
    // The registry.
    ("HKEY", &[]),
    ("winreg", &[]),
    ("Command::new(\"reg\")", &[]),
    // The app's real folders.
    ("storage_dir", &[]),
    ("config_dir", &[MAIN, RUN]),
    ("recovery_dir", &[MAIN]),
    ("\"APPDATA\"", &[MAIN, RUN, CLI]),
    ("\"LOCALAPPDATA\"", &[MAIN, RUN, CLI, "crates/ui-egui/src/fonts.rs"]),
    ("Paths::for_app", &[]),
    ("token_path", &[TOKEN]),
    ("write_token_file", &[TOKEN, CONTROL]),
    ("client_token", &[TOKEN, MCP]),
    // The browser and the window itself.
    ("ShellExecuteW", &[]),
    ("ShellExecuteExW", &[]),
    ("webbrowser", &[]),
    ("run_native", &[]),
    ("run_to_exit_code", &[MAIN, RUN]),
    // The program and the command line are started by these alone.
    ("env!(\"CARGO_BIN_EXE_localsheets\")", &[RUN]),
    ("env!(\"CARGO_BIN_EXE_localsheets-cli\")", &[CLI]),
];

/// The programs that any file, test or not, may start.
const STARTS: [&str; 7] = [
    // Themselves again, for one test.
    "apps/localsheets/src/graphics.rs",
    "crates/ui-egui/src/closing_tests.rs",
    CONTROL,
    MCP_TESTS,
    // The browser, for a link.
    MAIN,
    RUN,
    CLI,
];

/// What no test may say, whatever would stop it further down.
const NOT_IN_TESTS: [&str; 9] = [
    "use_system(",
    "use_user_store(",
    "Store::User",
    "config_dir(",
    "services()",
    "write_token_file(",
    "client_token(",
    "Remote::connect(",
    "Paths::for_app(",
];

/// Said of the whole of a file named here: this list, which has every word in it.
const THIS: &str = "crates/ui-egui/src/system_tests.rs";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub(crate) fn source(name: &str) -> String {
    std::fs::read_to_string(root().join(name)).unwrap_or_default().replace('\r', "")
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rs_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every Rust file of the app and of its own crates, by its path from the root of the repository.
pub(crate) fn sources() -> Vec<String> {
    let mut files = Vec::new();
    for folder in ["apps", "crates"] {
        rs_files(&root().join(folder), &mut files);
    }
    files.iter().map(|path| path.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/")).filter(|name| name != THIS).collect()
}

/// `code` without its lines of comments, and with no space but between two words: a call broken over lines reads the same.
pub(crate) fn squeezed(code: &str) -> String {
    let code: String = code.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|line| [line, "\n"]).collect();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::with_capacity(code.len());
    for part in code.split_whitespace() {
        if word(out.chars().next_back()) && word(part.chars().next()) {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

/// Whether `line` says `what` in whole words.
fn says(line: &str, what: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let (first, last) = (word(what.chars().next()), word(what.chars().next_back()));
    line.match_indices(what).any(|(at, _)| {
        let (before, after) = (line[..at].chars().next_back(), line[at + what.len()..].chars().next());
        !(first && word(before) || last && word(after))
    })
}

/// The names of what reaches the system that a `use` of `code` gives another name: under it, nothing here
/// would be recognised.
fn renamed(code: &str) -> Vec<String> {
    const WATCHED: [&str; 14] = [
        "arboard",
        "rfd",
        "craft_print",
        "TcpStream",
        "TcpListener",
        "la",
        "localsheets_ai",
        "Paths",
        "Command",
        "process",
        "net",
        "Updater",
        "Store",
        "Launch",
    ];
    let mut found = Vec::new();
    for (at, _) in code.match_indices("use ") {
        // Only a statement: nothing before it on its line but a `pub`.
        let before = code[..at].rsplit('\n').next().unwrap_or_default().trim();
        if !(before.is_empty() || before.starts_with("pub")) {
            continue;
        }
        let statement = code[at + 4..].split(';').next().unwrap_or_default();
        for name in statement.split([',', '{', '}']).map(str::trim) {
            if let Some((from, _)) = name.split_once(" as ")
                && !name.ends_with(" as _")
                && from.split("::").any(|part| WATCHED.contains(&part.trim()))
            {
                found.push(name.to_string());
            }
        }
    }
    found
}

/// The part of `text`, the source of `name`, that is tests: all of a file of tests, and what follows the first test
/// module of the others.
pub(crate) fn tests_of<'a>(name: &str, text: &'a str) -> &'a str {
    let file = name.rsplit('/').next().unwrap_or(name);
    if name.contains("/tests/") || file == "tests.rs" || file.ends_with("_tests.rs") {
        return text;
    }
    text.match_indices("#[cfg(test)]\n")
        .find(|(at, all)| {
            let next = text[at + all.len()..].trim_start();
            next.starts_with("mod ") && next.lines().next().is_some_and(|line| line.ends_with('{'))
        })
        .map_or("", |(at, _)| &text[at..])
}

/// What `text`, the source of `name`, reaches that it may not.
fn reached(name: &str, text: &str) -> Vec<String> {
    let code: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|line| [line, "\n"]).collect();
    let all = squeezed(text);
    let mut found: Vec<String> = Vec::new();
    // The files that may do the thing may also name it their way.
    if !REACHES.iter().any(|(_, by)| by.contains(&name)) || name == MAIN {
        found.extend(renamed(&code).iter().map(|names| format!("{name}: another name, {names}")));
    }
    let may_not = REACHES.iter().filter(|(what, by)| !by.contains(&name) && says(&all, &squeezed(what)));
    found.extend(may_not.map(|(what, _)| format!("{name}: {what}")));
    if says(&all, "Command::new") && !STARTS.contains(&name) {
        found.push(format!("{name}: starts a program"));
    }
    // `run.rs` only looks for these names in the text of `main`.
    if name != RUN {
        let tests = squeezed(tests_of(name, text));
        found.extend(NOT_IN_TESTS.iter().filter(|what| tests.contains(**what)).map(|what| format!("the tests of {name}: {what}")));
    }
    found
}

#[test]
fn only_these_files_reach_the_system_and_no_test_calls_them() {
    let names = sources();
    assert!(names.len() > 300, "the scan found only {} files", names.len());
    let found: Vec<_> = names.iter().flat_map(|name| reached(name, &source(name))).collect();
    assert!(found.is_empty(), "reaches the system:\n{}", found.join("\n"));
}

/// The scan itself: another name for a crate, or a test file without a `mod tests`, does not get past it.
#[test]
fn the_scan_sees_other_names_and_every_test_file() {
    let missed: Vec<_> = [
        ("crates/ui-egui/src/view.rs", "let mut c = arboard::Clipboard::new();"),
        ("crates/ui-egui/src/view.rs", "use arboard as paste;"),
        ("crates/ui-egui/src/view.rs", "use rfd::{AsyncFileDialog as Panel, x};\nuse rfd as native;"),
        ("crates/ui-egui/src/view.rs", "let pick = dialog\n    .pick_file\n    ();"),
        ("crates/ui-egui/src/view.rs", "use std::process::Command as Run;"),
        ("crates/ui-egui/src/view.rs", "std::process::Command::\n    // The browser.\n    new(\"explorer.exe\")"),
        ("crates/ui-egui/src/view.rs", "let all = la::Connection::load_all(ID);"),
        ("crates/ui-egui/src/view.rs", "#[cfg(test)]\nmod tests {\n    app.use_system();"),
        ("crates/ui-egui/src/view.rs", "#[cfg(test)]\nmod more_tests {\n    app.ai.use_user_store();"),
        ("crates/ui-egui/src/view_tests.rs", "app.use_system\n    ();"),
        ("crates/ui-egui/tests/it/any.rs", "app.use_system();"),
        ("crates/mcp/src/tests.rs", "crate::control_auth::write_token_file(port, TOKEN).unwrap();"),
        ("crates/mcp/src/tests.rs", "Remote::connect(&addr)"),
        ("apps/localsheets/src/control_server.rs", "#[cfg(test)]\nmod tests {\n    control_auth::write_token_file(port, TOKEN);"),
        ("apps/localsheets/tests/it/any.rs", "Command::new(env!(\"CARGO_BIN_EXE_localsheets\"))"),
        ("apps/localsheets-cli/tests/it/any.rs", "Command::new(env!(\"CARGO_BIN_EXE_localsheets-cli\"))"),
        ("apps/localsheets/src/main.rs", "#[cfg(test)]\nmod tests {\n    let app = SheetApp::new(session, services());"),
    ]
    .into_iter()
    .filter(|(name, text)| reached(name, text).is_empty())
    .collect();
    assert!(missed.is_empty(), "not seen: {missed:#?}");
    let clean = "use std::fmt::Write as _;\n// arboard::\nlet my_rfd = arboards(1);\nlet dir = my_config_dirs(q);";
    assert_eq!(reached("crates/ui-egui/src/view.rs", clean), Vec::<String>::new());
}

/// The way to the system is made in one place, which only the desktop app's start calls.
#[test]
fn only_the_start_of_the_desktop_app_turns_the_system_on() {
    let callers: Vec<_> = sources().into_iter().filter(|name| squeezed(&source(name)).contains(".use_system()")).collect();
    assert_eq!(callers, [MAIN]);
    let callers: Vec<_> = sources().into_iter().filter(|name| squeezed(&source(name)).contains(".use_user_store()")).collect();
    assert_eq!(callers, [SYSTEM]);
}

/// An updater with neither a stand-in for the network nor its own folders takes the person's `window.lock`,
/// and calls off an update that waits for their window.
#[test]
fn every_updater_but_the_desktop_apps_has_its_own_source_or_folders() {
    let mut real = Vec::new();
    for name in sources() {
        let text = squeezed(&source(&name));
        for (at, _) in text.match_indices("Updater::new(") {
            let statement = text[at..].split([';', '}']).next().unwrap_or_default();
            if !statement.contains(".with_source(") && !statement.contains(".with_paths(") {
                real.push(name.clone());
            }
        }
    }
    assert_eq!(real, [SYSTEM], "the real updater is made here");
}

/// The desktop program is run by the tests only with what prints or is refused, before anything of `main`
/// that has an effect. One line of these files has a file name, next to an unknown option.
#[test]
fn the_desktop_program_is_only_run_by_a_test_to_print_and_exit() {
    let text = source("apps/localsheets/tests/it/command_line.rs");
    let ends = ["--version", "--help", "-h", "--smaple", "--control", "--control-token"];
    let lists: Vec<_> = text.lines().filter(|l| l.contains("&[\"") || l.contains("in [\"")).collect();
    assert!(lists.len() > 5, "{lists:#?}");
    let opens: Vec<_> =
        lists.iter().filter(|l| !ends.iter().any(|end| l.contains(&format!("\"{end}\"")) || l.contains(&format!("\"{end}=")))).collect();
    assert!(opens.is_empty(), "{opens:#?}");
    let others: Vec<_> =
        sources().into_iter().filter(|name| name.starts_with("apps/localsheets/tests/") && says(&squeezed(&source(name)), "Profile::new")).collect();
    assert_eq!(others.len(), 2, "{others:?}");
}

/// An app made by a test has no way to the system, and what asks for it finds nothing.
#[test]
fn an_app_made_by_a_test_has_no_access_to_the_system() {
    let app = crate::SheetApp::new(localsheets_engine::Session::new(), crate::Services::default());
    assert_eq!(app.ai.store(), crate::ai::Store::Detached);
    let source = squeezed(&source("crates/ui-egui/src/updates_ui.rs"));
    assert!(source.contains("Self{updater:detached(),"), "a new app's updater is not the detached one");
}
