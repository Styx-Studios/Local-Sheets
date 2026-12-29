//! `cargo xtask i18n-report`: the interface strings each language doesn't translate yet, read from
//! the catalogs in `crates/ui-egui/src/i18n/`. A string a catalog lacks shows in English.
//!
//! Brazilian Portuguese is held to more: the command fails when that catalog lacks a string another
//! one has or the name of a command or of its place in the ribbon ([`command_names`]), or when the
//! sources of `crates/ui-egui` hold text for the screen that it does not know ([`untranslated`]).
//! So are the errors of the engine, which it keeps in English and the interface words: a fixed one
//! the catalog lacks ([`error_texts`]), and a message with a value in the middle that `pt_errors.rs`
//! keeps under a text the engine no longer has ([`stale_messages`]).
//! `cargo xtask ci` runs it first, and a test here runs the same check in CI.
//!
//! The reference set is every key any catalog translates. A catalog is a source file with a
//! `fn translate`; its keys are the string literals that start a match arm (`"key" => …`) or open a
//! table row (`("key", …)`). With the `engine` feature it also lists function help rows keyed by
//! English the function catalog no longer has: those show the English help.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Missing keys listed per language; the rest are counted.
const LIST_CAP: usize = 50;

/// Sources of the interface whose text is not looked up in the catalogs.
const SKIPPED: &[&str] = &[
    // The catalogs themselves, and Excel's command names in the KeyTips tables, which no one sees.
    "i18n",
    "keytips",
    // Font names.
    "craft_fonts_policy.rs",
    "theme/font_setup.rs",
    // Command names of the control channel, for agents.
    "control.rs",
    // About > Contributors and Models: still in English.
    "credits.rs",
];

/// Text that stays as it is, by source and by how it starts.
const NOT_TRANSLATED: &[(&str, &[&str])] = &[
    // Undo labels, which the engine keeps in English, and what the model is told.
    ("ai.rs", &["AI: ", "You are an assistant", "The answer ", "The table around it:"]),
    // Followed by the system's own error, and a line of the log.
    ("app/clipboard.rs", &["The picture on the clipboard can't be pasted: ", "HTML clipboard unavailable"]),
    ("equation.rs", &["LaTeX:"]),
    // The name is translated before the shortcut joins it.
    ("formula_bar.rs", &["{label} (Ctrl"]),
    // Sentences the editor and the engine build around parameters and errors: still in English.
    (
        "macro_editor.rs",
        &[
            "Set {c} to ",
            "Select {r}",
            "Repeat for each {",
            "If {cell} ",
            "Stop: {message}",
            "There is no command ",
            "Choose the range to repeat over.",
            "Choose the cell to test.",
            "Macro: {}",
            "The macro “{}” is in ",
            "The macro step editor ",
            "Needs approval before it can run",
            "Check passed: ",
            "Ran {} step",
            "Finished: {executed} step",
            "The macro failed; ",
            "Stopped after {executed} step",
            "Stopped: {msg}",
            "Stopped; the changes were undone.",
            "A macro is being debugged: ",
        ],
    ),
    // Font names.
    ("ribbon/home.rs", &["Aptos ", "Courier New", "Helvetica ", "Segoe UI", "Times New Roman", "Trebuchet MS"]),
];

/// Crates whose errors reach the screen.
const ERROR_CRATES: &[&str] = &["engine", "formula", "model"];

/// Their sources without errors: what commands are for, for programs, and the sample workbooks.
const WITHOUT_ERRORS: &[&str] = &["engine/src/catalog.rs", "engine/src/sample.rs"];

/// Errors that stay in English, by source and by how they start.
const ENGLISH_ERRORS: &[(&str, &[&str])] = &[
    // Refusals of parameters that only the command line, agents and scripts give.
    ("engine/src/cmd/extra/objects.rs", &["ids must be an array of object ids"]),
    ("engine/src/cmd/file.rs", &["invalid base64"]),
    (
        "engine/src/cmd/insert.rs",
        &[
            "expected exclusive or inclusive",
            "placement must be cell or overCells",
            "kind must be chart, image, shape, slicer or equation",
            "mode must be moveAndSize, moveOnly or absolute",
        ],
    ),
    ("engine/src/cmd/insert/objects.rs", &["kind must be chart, image or shape"]),
    ("engine/src/cmd/pivot/charts.rs", &["no suggestion with that index"]),
    ("engine/src/macros/debug.rs", &["No macro is being debugged. Start one with action: start.", "a breakpoint is a step path such as "]),
    ("engine/src/macros/mod.rs", &["Every step must be an object."]),
    // What a command answers to an agent: the window asks the person instead.
    ("engine/src/links.rs", &["Web and e-mail links open only when the user clicks them"]),
    // The end of an error that the window tells by it, to ask the person instead.
    ("engine/src/cmd/analysis.rs", &["already holds data"]),
    ("engine/src/io.rs", &["is password-protected. Enter its password to open it."]),
    // The text of a cell of the report, not an error.
    ("engine/src/cmd/whatif/scenarios.rs", &["Notes: Current Values column represents "]),
];

/// What an error's text is given to: the error itself or a helper that makes it.
const ERRORS: &[&str] =
    &["Other(", "Confirm(", "Refused(", "Bad(", "Edge(", "Err(", "err(", "other(", "bad(", "fail(", "refuse(", "ok_or(", "msg:"];

/// The ones whose first argument is the command, or the parameter, at fault.
const ERRORS_OF_COMMAND: &[&str] = &["bad", "Disabled"];

/// Calls that put their first text on the screen (or in a control's name) as it is given.
const DRAWS: &[&str] = &[
    ".label(",
    ".button(",
    ".small_button(",
    ".menu_button(",
    ".collapsing(",
    ".heading(",
    ".strong(",
    ".weak(",
    ".hint_text(",
    ".on_hover_text(",
    ".on_disabled_hover_text(",
    ".accessible_name(",
    ".prefix(",
    ".suffix(",
    "RichText::new(",
    "Button::new(",
    "Checkbox::new(",
];

/// Calls whose text is for developers.
const FOR_DEVELOPERS: &[&str] = &["expect", "panic!", "unreachable!", "assert!", "assert_eq!", "assert_ne!", "println!", "Id::unique", "Id::new"];

pub fn run(root: &Path) -> Result<(), String> {
    let (catalogs, help) = read_catalogs(root)?;
    print!("{}", render(&catalogs));
    print!("{}", function_help(&help));
    let lacking = portuguese_gaps(root, &catalogs)?;
    if lacking.is_empty() {
        return Ok(());
    }
    Err(format!(
        "i18n-report: {} interface strings have no Brazilian Portuguese (crates/ui-egui/src/i18n/pt.rs), or are drawn without the catalog:\n{}",
        lacking.len(),
        lacking.join("\n")
    ))
}

/// The keys of each catalog, by language.
type Catalogs = BTreeMap<String, BTreeSet<String>>;

/// The keys of the interface catalogs and of the function help catalogs, by language.
fn read_catalogs(root: &Path) -> Result<(Catalogs, Catalogs), String> {
    let mut catalogs = BTreeMap::new();
    let mut help = BTreeMap::new();
    for path in rust_sources(&root.join("crates/ui-egui/src/i18n"))? {
        let Some(stem) = path.file_stem().and_then(std::ffi::OsStr::to_str).map(str::to_owned) else { continue };
        let source = read(&path)?;
        if let Some(language) = stem.strip_suffix("_functions") {
            help.insert(language.to_owned(), catalog_keys(&source));
        } else if source.contains("fn translate(") {
            catalogs.insert(stem, catalog_keys(&source));
        }
    }
    Ok((catalogs, help))
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))
}

/// The Rust sources under `dir`, in order.
fn rust_sources(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("can't read {}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("can't read {}: {e}", dir.display()))?.path();
        if path.is_dir() {
            out.extend(rust_sources(&path)?);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

/// What Brazilian Portuguese lacks, one line each: strings that other catalogs have, the engine's
/// command names, then text in the interface's sources.
fn portuguese_gaps(root: &Path, catalogs: &Catalogs) -> Result<Vec<String>, String> {
    let portuguese = catalogs.get("pt").ok_or("i18n-report: there is no pt catalog")?;
    let known: BTreeSet<&String> = catalogs.values().flatten().collect();
    let mut out: Vec<String> = known.into_iter().filter(|key| !portuguese.contains(*key)).map(|key| format!("  pt.rs: {key:?}")).collect();
    out.extend(command_names().into_iter().filter(|name| !portuguese.contains(*name)).map(|name| format!("  command name or place: {name:?}")));
    let dir = root.join("crates/ui-egui/src");
    for path in rust_sources(&dir)? {
        let name = path.strip_prefix(&dir).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        let stem = name.trim_end_matches(".rs");
        if name.contains("tests") || SKIPPED.iter().any(|skipped| name == *skipped || stem.split('/').next() == Some(*skipped)) {
            continue;
        }
        let stays: Vec<&str> = NOT_TRANSLATED.iter().filter(|(source, _)| *source == name).flat_map(|(_, starts)| starts.iter().copied()).collect();
        let texts = untranslated(&read(&path)?, portuguese);
        out.extend(texts.iter().filter(|text| !stays.iter().any(|start| text.starts_with(start))).map(|text| format!("  {name}: {text:?}")));
    }
    out.extend(engine_gaps(root, portuguese)?);
    Ok(out)
}

/// The errors of the engine that Brazilian Portuguese lacks, and the messages it keeps for errors
/// that are gone.
fn engine_gaps(root: &Path, portuguese: &BTreeSet<String>) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut written = BTreeSet::new();
    let crates = root.join("crates");
    // The messages of a file that can't be read come from `xlsx`, inside the engine's: only what
    // `pt_errors.rs` has of them is looked for, since most tell what is damaged in the file.
    for name in ERROR_CRATES.iter().chain(&["xlsx"]) {
        for path in rust_sources(&crates.join(name).join("src"))? {
            let source = read(&path)?;
            let file = path.strip_prefix(&crates).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            written.extend(literals(&source).into_iter().map(|(text, _, _)| text));
            if *name == "xlsx" || file.contains("tests") || WITHOUT_ERRORS.contains(&file.as_str()) {
                continue;
            }
            let stays: Vec<&str> =
                ENGLISH_ERRORS.iter().filter(|(source, _)| *source == file).flat_map(|(_, starts)| starts.iter().copied()).collect();
            let lacking = error_texts(&source).into_iter().filter(|text| !portuguese.contains(text));
            out.extend(lacking.filter(|text| !stays.iter().any(|start| text.starts_with(start))).map(|text| format!("  {file}: {text:?}")));
        }
    }
    let messages = read(&crates.join("ui-egui/src/i18n/pt_errors.rs"))?;
    out.extend(stale_messages(&messages, &written).into_iter().map(|text| format!("  pt_errors.rs: no error of the engine reads {text:?}")));
    Ok(out)
}

/// The fixed texts of errors in a source: what an error is given ([`ERRORS`]), and any other whole
/// sentence or constant, for the ones that reach it by a name or a match. One with a value in the middle has its
/// Portuguese in `pt_errors.rs`; one with a `parameter` in backquotes is for programs.
fn error_texts(source: &str) -> Vec<String> {
    let source = without_test_module(source);
    let mut out = Vec::new();
    for (text, start, _) in literals(source) {
        let words = text.split(' ').filter(|word| has_word(word)).count();
        if words < 2 || text.contains(['{', '`']) {
            continue;
        }
        let before = source.get(..start).unwrap_or("").trim_end();
        // The help of a worksheet function follows its signature: `"ROW([reference])", "Row number …"`.
        let help = before.ends_with(")\",");
        let sentence = is_phrase(&text) && text.ends_with(['.', '?']) && !help;
        let constant = before.ends_with(": &str =");
        if sentence || constant || ERRORS.iter().any(|call| before.ends_with(call)) || second_of_error(before) {
            out.push(text);
        }
    }
    out
}

/// Whether the text that follows `before` is the second argument of one of [`ERRORS_OF_COMMAND`].
fn second_of_error(before: &str) -> bool {
    let statement = before.rsplit([';', '{']).next().unwrap_or(before).replace(".into()", "");
    before.ends_with(',')
        && statement.rsplit_once('(').is_some_and(|(call, first)| !first.contains(')') && ERRORS_OF_COMMAND.iter().any(|name| call.ends_with(name)))
}

/// The whole messages of `pt_errors.rs` that aren't in any of the texts `written` in the engine.
fn stale_messages(messages: &str, written: &BTreeSet<String>) -> Vec<String> {
    let whole = messages.split("const PIECES").next().unwrap_or(messages);
    catalog_keys(whole).into_iter().filter(|key| !written.iter().any(|text| text.contains(key.as_str()))).collect()
}

/// The names of the engine's commands and of the tabs and groups they are in, which the command
/// search and the macro step editor look up in the catalogs. The interface's sources don't hold them.
#[cfg(feature = "engine")]
fn command_names() -> BTreeSet<&'static str> {
    localsheets_engine::command_specs().iter().flat_map(|command| command.menu.iter().copied().chain([command.label])).collect()
}

#[cfg(not(feature = "engine"))]
fn command_names() -> BTreeSet<&'static str> {
    BTreeSet::new()
}

/// The text for the screen in an interface source that `catalog` doesn't know: what a drawing call
/// is given as it is ([`DRAWS`]), and any phrase (a capital, then more than one word) that is not
/// for developers. A single word on its way to a widget that translates is not seen.
fn untranslated(source: &str, catalog: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for (value, start, _) in literals(without_test_module(source)) {
        if value == "Local Sheets" || catalog.contains(&value) {
            continue;
        }
        let before = source.get(..start).unwrap_or("").trim_end();
        let call = before.strip_suffix("format!(").unwrap_or(before).trim_end();
        let drawn = has_word(&value) && DRAWS.iter().any(|draw| call.ends_with(draw));
        if drawn || (is_phrase(&value) && !for_developers(before)) {
            out.push(value);
        }
    }
    out
}

/// `source` up to its `mod tests { … }`, which ends the file.
fn without_test_module(source: &str) -> &str {
    const GATE: &str = "\n#[cfg(test)]\n";
    for (at, _) in source.match_indices(GATE) {
        let item = source.get(at + GATE.len()..).unwrap_or("").lines().find(|line| !line.starts_with("#["));
        if item.is_some_and(|line| line.starts_with("mod ") && line.ends_with('{')) {
            return source.get(..at).unwrap_or(source);
        }
    }
    source
}

/// Whether the text that follows `before` is an argument of one of the [`FOR_DEVELOPERS`] calls.
fn for_developers(before: &str) -> bool {
    before.rsplit_once('(').is_some_and(|(call, arguments)| !arguments.contains([')', '"']) && FOR_DEVELOPERS.iter().any(|name| call.ends_with(name)))
}

/// Two letters in a row outside `{placeholders}`.
fn has_word(text: &str) -> bool {
    let shown: String = text.split('{').enumerate().map(|(i, part)| if i == 0 { part } else { part.split_once('}').map_or(part, |x| x.1) }).collect();
    shown.as_bytes().windows(2).any(|pair| pair.iter().all(u8::is_ascii_alphabetic))
}

/// A capital (or an opening bracket or quote) and then a space between words.
fn is_phrase(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let ends_word = |c: char| c.is_ascii_alphabetic() || matches!(c, '.' | ',' | ':');
    let starts_word = |c: char| c.is_ascii_alphabetic() || matches!(c, '“' | '\'' | '{' | '(');
    chars.first().is_some_and(|c| c.is_ascii_uppercase() || matches!(c, '(' | '“'))
        && chars.windows(4).any(|w| matches!(w, [a, b, ' ', c] if ends_word(*a) && ends_word(*b) && starts_word(*c)))
}

/// Per language: how many reference keys it lacks, then the first [`LIST_CAP`] of them.
pub fn render(catalogs: &Catalogs) -> String {
    let reference: BTreeSet<&String> = catalogs.values().flatten().collect();
    let mut out =
        format!("i18n-report: {} interface strings across {} catalogs; a string a catalog lacks shows in English\n", reference.len(), catalogs.len());
    for (language, keys) in catalogs {
        let missing: Vec<&&String> = reference.iter().filter(|key| !keys.contains(key.as_str())).collect();
        let _ = writeln!(out, "  {language}: {} missing", missing.len());
        list(&mut out, missing.iter().map(|key| key.as_str()), missing.len());
    }
    out
}

fn list<'a>(out: &mut String, keys: impl Iterator<Item = &'a str>, count: usize) {
    for key in keys.take(LIST_CAP) {
        let _ = writeln!(out, "      {key:?}");
    }
    if count > LIST_CAP {
        let _ = writeln!(out, "      … and {} more", count - LIST_CAP);
    }
}

/// Function help rows whose English the function catalog no longer has (an English description
/// reworded, an argument renamed).
#[cfg(feature = "engine")]
fn function_help(help: &Catalogs) -> String {
    let catalog = localsheets_engine::cmd::formulas::function_list();
    let mut known: BTreeSet<&str> = catalog.iter().filter_map(|f| f["description"].as_str()).collect();
    known.extend(catalog.iter().filter_map(|f| f["signature"].as_str()).flat_map(argument_names));
    let mut out = String::new();
    for (language, keys) in help {
        let stale: Vec<&str> = keys.iter().map(String::as_str).filter(|key| !known.contains(key)).collect();
        let _ = writeln!(out, "  {language} function help: {} rows, {} keyed by English the function catalog no longer has", keys.len(), stale.len());
        list(&mut out, stale.iter().copied(), stale.len());
    }
    out
}

#[cfg(not(feature = "engine"))]
fn function_help(_: &Catalogs) -> String {
    String::new()
}

/// `SUM(number1, [number2], ...)` -> `number`, `number`: brackets, index and `...` dropped.
#[cfg(feature = "engine")]
fn argument_names(signature: &str) -> Vec<&str> {
    let Some(inner) = signature.split_once('(').and_then(|(_, rest)| rest.strip_suffix(')')) else { return Vec::new() };
    inner
        .split(", ")
        .map(|arg| {
            let arg = arg.strip_prefix('[').unwrap_or(arg);
            let arg = arg.strip_suffix(']').unwrap_or(arg);
            arg.trim_end_matches(|c: char| c.is_ascii_digit())
        })
        .filter(|name| !name.is_empty() && *name != "...")
        .collect()
}

/// The keys of one catalog source: string literals that start a match arm or open a table row.
/// Comments and the test module are skipped.
pub fn catalog_keys(source: &str) -> BTreeSet<String> {
    let source = source.split("#[cfg(test)]").next().unwrap_or(source);
    let mut keys = BTreeSet::new();
    for (value, start, end) in literals(source) {
        let before = source.get(..start).unwrap_or("").trim_end();
        let after = source.get(end..).unwrap_or("").trim_start();
        if after.starts_with("=>") || (before.ends_with('(') && after.starts_with(',')) {
            keys.insert(value);
        }
    }
    keys
}

/// The character a `\u{...}` escape stands for, if it names a valid code point.
fn unicode_escape(chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>) -> Option<char> {
    let mut hex = String::new();
    for (_, c) in chars.by_ref() {
        match c {
            '}' => break,
            '{' => {}
            c => hex.push(c),
        }
    }
    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
}

/// The value of a string literal whose opening quote was just read, and the byte offset past
/// its closing quote (`len`, the source's length, when it is never closed).
fn string_literal(chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>, len: usize) -> (String, usize) {
    let mut value = String::new();
    let mut end = len;
    while let Some((j, c)) = chars.next() {
        match c {
            '"' => {
                end = j + 1;
                break;
            }
            '\\' => match chars.next().map(|(_, c)| c) {
                Some('n') => value.push('\n'),
                Some('t') => value.push('\t'),
                Some('r') => value.push('\r'),
                Some('0') => value.push('\0'),
                Some(c @ ('\\' | '"' | '\'')) => value.push(c),
                Some('u') => {
                    if let Some(c) = unicode_escape(chars) {
                        value.push(c);
                    }
                }
                // A line continuation skips the newline and the next line's indentation.
                Some('\n') => {
                    while chars.peek().is_some_and(|(_, c)| c.is_whitespace()) {
                        chars.next();
                    }
                }
                _ => {}
            },
            c => value.push(c),
        }
    }
    (value, end)
}

/// Where a character literal that opens at `at` ends; `None` for the quote of a lifetime.
fn char_literal(source: &str, at: usize) -> Option<usize> {
    let rest = source.get(at + 1..)?;
    let body = match rest.strip_prefix('\\') {
        // The escaped character may itself be a quote: the closing one comes after it.
        Some(escaped) => {
            let first = escaped.chars().next()?.len_utf8();
            1 + first + escaped.get(first..)?.find('\'')?
        }
        None => rest.chars().next()?.len_utf8(),
    };
    rest.get(body..)?.starts_with('\'').then_some(at + body + 2)
}

/// A raw string (`r"…"`, `r#"…"#`) whose `r` is at `at`: its value and where it ends.
fn raw_string(source: &str, at: usize) -> Option<(String, usize)> {
    let named = source.get(..at)?.chars().next_back().is_some_and(|c| c != 'b' && (c.is_alphanumeric() || c == '_'));
    let rest = source.get(at..)?.strip_prefix('r')?;
    let hashes = rest.len() - rest.trim_start_matches('#').len();
    let body = rest.get(hashes..)?.strip_prefix('"').filter(|_| !named)?;
    let close = format!("\"{}", "#".repeat(hashes));
    let len = body.find(&close)?;
    Some((body.get(..len)?.to_owned(), at + 2 + hashes + len + close.len()))
}

/// Every string literal outside `//` comments: its decoded value, and the byte range from its
/// start to just past its closing quote.
fn literals(source: &str) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    let mut chars = source.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '/' && source.get(i..).is_some_and(|rest| rest.starts_with("//")) {
            for (_, c) in chars.by_ref() {
                if c == '\n' {
                    break;
                }
            }
            continue;
        }
        let skip_to = match c {
            '\'' => char_literal(source, i),
            'r' => raw_string(source, i).map(|(value, end)| {
                out.push((value, i, end));
                end
            }),
            _ => None,
        };
        if let Some(end) = skip_to {
            while chars.next_if(|(j, _)| *j < end).is_some() {}
            continue;
        }
        if c != '"' {
            continue;
        }
        let (value, end) = string_literal(&mut chars, source.len());
        out.push((value, i, end));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_match_arms_and_table_rows_and_lists_what_each_catalog_lacks() {
        let matched = r#"
pub(super) fn translate(text: &str) -> Option<&'static str> {
    Some(match text {
        "Paste" => "Einfügen", // "Commented" => "x",
        "Line\nbreak \"quoted\"" => {
            "Zeile"
        }
        _ => return None,
    })
}
#[cfg(test)]
mod tests { const T: &[(&str, &str)] = &[("Test only", "x")]; }
"#;
        let table = r#"
pub(super) const CORE: &[(&str, &str)] = &[
    ("Paste", "貼り付け"),
    (
        "Long \u{2026}",
        "長い",
    ),
];
pub(super) fn translate(text: &str) -> Option<&'static str> { None }
"#;
        let de = catalog_keys(matched);
        assert_eq!(de.iter().map(String::as_str).collect::<Vec<_>>(), ["Line\nbreak \"quoted\"", "Paste"]);
        let ja = catalog_keys(table);
        assert_eq!(ja.iter().map(String::as_str).collect::<Vec<_>>(), ["Long …", "Paste"]);

        let report = render(&BTreeMap::from([("de".to_owned(), de), ("ja".to_owned(), ja)]));
        assert!(report.starts_with("i18n-report: 3 interface strings across 2 catalogs"), "{report}");
        assert!(report.contains("  de: 1 missing\n      \"Long …\"\n"), "{report}");
        assert!(report.contains("  ja: 1 missing\n      \"Line\\nbreak \\\"quoted\\\"\"\n"), "{report}");
    }

    #[test]
    fn text_drawn_or_worded_without_portuguese_is_found() {
        let source = r##"
fn page<'a>(ui: &mut Ui, quote: char) {
    if quote == '"' || quote == '\'' {}
    ui.button("Raw");
    ui.label(egui::RichText::new(format!("{n} raw")).strong());
    ui.label(tr(ui, "Known"));
    ui.label(format!("{a} · {b}"));
    menu(&[("New phrase", "id.new"), ("Known phrase", "id.known")]);
    let pattern = r#"Not "a" string that ends early"#;
    value.expect("Never on the screen");
}
#[cfg(test)]
use nothing;
fn more(ui: &mut Ui) { ui.heading("After a gated import"); }
#[cfg(test)]
mod tests {
    const T: &str = "Only in tests";
}
"##;
        let catalog = BTreeSet::from(["Known".to_owned(), "Known phrase".to_owned(), "Not \"a\" string that ends early".to_owned()]);
        assert_eq!(untranslated(source, &catalog), ["Raw", "{n} raw", "New phrase", "After a gated import"]);
    }

    #[test]
    fn the_fixed_texts_of_errors_are_found() {
        let source = r##"
const BUSY: &str = "finish the macro first";
fn run() -> Result<()> {
    need(EngineError::Other("The file is empty.".into()))?;
    let at = cell().ok_or("no such cell")?;
    if at.row > MAX {
        return Err(bad("cell.set", "too many rows"));
    }
    Err(EngineError::Disabled("edit.undo".into(), "nothing to undo".into()))?;
    let why = if at.row == 0 { "Pick up a format first." } else { "" };
    Err(bad("cell", "`range` must be text"))?;
    Err(EngineError::Other(format!("There is no sheet {name}.")))?;
    help("ROW", "ROW([reference])", "Row number of a reference.");
    s.grouped("Clear All", |s| s.run("edit.clear", "of no error"))
}
#[cfg(test)]
mod tests {
    const T: &str = "Only in the tests.";
}
"##;
        let found = ["finish the macro first", "The file is empty.", "no such cell", "too many rows", "nothing to undo", "Pick up a format first."];
        assert_eq!(error_texts(source), found);
    }

    #[test]
    fn a_message_the_engine_no_longer_has_is_found() {
        let messages = r#"
const WHOLE: &[(&str, &str)] = &[("No macro '{name}'.", "Sem macro '{name}'."), ("No sheet {}.", "Sem planilha {0}.")];
const PIECES: &[(&str, &str)] = &[("{} rows", "{0} linhas")];
"#;
        let written = BTreeSet::from(["\n\nNo macro '{name}'.".to_owned(), "There is no sheet {}.".to_owned()]);
        assert_eq!(stale_messages(messages, &written), ["No sheet {}."]);
    }

    /// The gate itself, here too because GitHub's CI runs the tests and not the whole `xtask ci`.
    #[test]
    fn the_interface_is_all_in_portuguese() {
        let root = crate::root();
        let (catalogs, _) = read_catalogs(&root).unwrap();
        let lacking = portuguese_gaps(&root, &catalogs).unwrap();
        assert!(lacking.is_empty(), "add these to crates/ui-egui/src/i18n/pt.rs and draw them through `tr`:\n{}", lacking.join("\n"));
    }
}
