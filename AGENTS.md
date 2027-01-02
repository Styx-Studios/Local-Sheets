# AGENTS.md — Local Sheets

Independent fork of gridcraft (GridCraft, ArtCraft), rebranded for João's Local suite.
Pure Rust + egui. No account, no telemetry, no dependency on third-party servers.

## How work reaches `main` (common to every Local app)

This repository is one of the Local apps. The suite-wide rules live in the maintainer's private
`dev-notes` repository (`AGENTS.md`, `MEMORY.md`, `docs/git-protocol.md`, `docs/planos/padrao-craft.md`).
**If you are an agent and that repository is not on this machine, stop and ask the maintainer before
changing anything:** the rules below are the summary, not the whole.

- **Never in the main checkout.** Work in a worktree `<root>/worktree-claude/<repo>-<topic>` on a
  branch `claude/<topic>`, created from an up-to-date `origin/main`; push the branch. The main
  checkout stays clean on `main`. Nothing is committed directly to `main`.
- **Commits:** in Portuguese, one intent per commit, no `Co-Authored-By`. Everything published in the
  repository (README, ROADMAP, docs, code comments, this file) is in English.
- **Local gate before every push:** `cargo xtask ci` (format, clippy with `-D warnings`, build, unit
  and kittest tests, the app's own checks, `cargo deny`, the `local-libs` mirror check). Never
  `cargo fmt --all`: it reformats the vendored code in `libs/`. Changed `packaging/`? The gate still
  runs: tests read the `.wxs`, `.desktop` and metainfo files.
- **Release only through `release.sh`** (`Styx-Studios-Crates/scripts/release.sh <app> <branch> <X.Y.Z>`
  in `dev-notes`): it merges the green branch, bumps the version, waits for CI on `main` and pushes
  the tag; GitHub Actions builds and publishes. Never create a tag or a release by hand. Changes that
  do not alter the binary (docs, this file, README, workflows, `deny.toml`) need no release: open a
  pull request from the `claude/<topic>` branch, wait for green CI and merge it; no version bump, no tag.
- **Delivery standard** for code and UI:
  - a clean-context review of each unit before the next one;
  - a test that fails without the change for every bug, and a test for every new function;
    `cargo test` never reads or writes the user's real settings, files or AI connections;
  - UI: a visual pass in light and dark, at the window's minimum width and at about 1100 px, using
    mouse **and** keyboard;
  - accessibility: every new or touched control has a name, the right role and works from the
    keyboard (visible focus, Tab order, Enter/Space, Esc), with an automatic kittest check on the
    AccessKit tree;
  - docs that the change made false (README, ROADMAP, this file) fixed in the same change.
- **Dependencies:** every added, removed or updated dependency needs the committed `Cargo.lock` and a
  line in the suite's dependency inventory (kept in a private repository of the organization). No git dependencies.
- **Shared code** (`craft-update`, `craft-mcp`, `craft-ai-ui`, `craft-icons`, `craft-palette` under
  `libs/craft-libs/crates/`, the fonts under `assets/craft-fonts/`, and `libs/local-ai/` where the app
  has it): these are mirrors of `Styx-Studios/local-libs` and `Styx-Studios/local-ai`. Change them at
  the source and sync; `scripts/check-mirror.sh` fails otherwise.
- **Secrets:** never read, copy or print keys, keystores, passphrases or `.env` files.

## Rules
- **No git sources:** no dependency may point to `git+` (CI checks this).
  Everything comes from crates.io (pinned by the lock) or from `libs/`/`vendor/` (vendored at the
  exact revs the upstream pins).
- **Disk:** on the maintainer's workstation the `target/` policy of `dev-notes` (`MEMORY.md` §4) applies; elsewhere, `cargo clean` when done.

## Structure
- `crates/` — engine and modules (`localsheets-*`), in layers L0–L7 (`cargo xtask layers`)
- `apps/localsheets` — desktop app + control channel; `apps/localsheets-cli` — CLI/MCP
- `libs/` — vendored forks: `craft-libs` (c5a1cbf, with `vendor/`), `egui` (079906a),
  `winit` (3fd7ae6) and `winprint.rs`
- `packaging/` — Windows (per-machine and per-user WiX/MSI), Linux (AppImage/deb/rpm/FHS tar with `install.sh`), Arch (PKGBUILD),
  macOS, FreeBSD
- `scripts/check-mirror.sh` — checks the crates and assets (`craft-fonts`) mirrored from `local-libs` against the source (CI and `xtask ci`)
- `xtask/` — build/CI tasks (`cargo xtask ci`, `fmt`, `layers`, `parity`, `keytips`, `assets`)

## Agent-native (MCP)
`crates/mcp` (stdio server + headless and `Remote` backends, with the control channel token in
`crates/mcp/src/control_auth.rs`) and `localsheets-cli mcp` (headless or `--connect PORT|HOST:PORT`,
loopback only). The suite's shared crate is **`craft-mcp`** (source `local-libs`, mirror in
`libs/craft-libs/crates/mcp`), used here by `--connect`; `run --script` accepts an array or JSON Lines;
`commands`/`functions --search` filter the catalogues. **Debt**: the flags
`--automation-read-root`/`--automation-write-root` do not exist in this app yet (see `docs/mcp.md`).
Docs: `docs/mcp.md` and `docs/cli.md`.

## Opening the window (`apps/localsheets/src/main.rs`)
- **The first statement of `main` answers the OpenGL probe**, and nothing may come before it: the copy of the app that
  tries the driver runs `main` down to there. A test checks the source, and `tests/it/opengl_probe_copy.rs` runs the copy.
  Then the command line (`args.rs`): what only prints or is refused (an unknown option, named without its value, code 2)
  ends before any folder, log or window; `tests/it/command_line.rs` holds it to that in a profile of its own.
- **`craft_platform::graphics::Launch`** opens the window: on Windows it chooses the backends (DirectX 12 with the system's
  own shader compiler; OpenGL only where DirectX 12 has no usable GPU and the driver loads in a copy; `WGPU_BACKEND` decides
  alone) and starts a second time when the first finds no graphics. When nothing opens it says so in the language of
  the preferences (on stderr with `--control`), the exit code is not 0, and `logs/graphics.log` in the settings folder has
  the record. The app's own is `graphics.rs` alone (macOS on Intel) and XWayland.
- **Preferences** (`prefs.rs`) are merged into `ui.json` and `prefs.json` a moment after they change, when the session of the
  system ends and at exit, under a lock and through a temporary file: what another copy of the app saved is kept.
- **No test reaches the system of whoever runs it**: an app is made without the updater's folders and the AI's
  connections, and only `main` calls `SheetApp::use_system` (`crates/ui-egui/src/system.rs`). `system_tests.rs` reads the
  sources and lists the files that may name each way to the system.

## Closing the app (`crates/ui-egui/src/closing.rs`)
- **An update** closes every window through the normal quit, whose question covers workbooks alone, so it waits while
  `open_work` says what holds it, in the words the card shows (a new sentence goes into every catalogue): an unsaved workbook; in any window, a cell, a text box, a sheet's name or a header being typed and a
  dialog that takes something (`ONLY_SHOW` lists those that don't; a new dialog holds until it is placed there); the AI's
  dialogs and connections; steps of a macro not saved, recorded or being debugged, and a macro's question; a reply typed in the
  Comments pane; printing; the button of the mouse down or a text field with the keyboard; an answer of the AI. Everything
  there ends by itself or is on the screen; an answer that says nothing new for 10 minutes stops counting. Not held, and
  lost: a question typed to the assistant whose field no longer has the keyboard, and the chat itself.
- **Under a modal** (the update's card, a message) the keyboard is the modal's: `widgets::modal_open` (the cell editors:
  `modal_open_besides_message`) keeps what is being typed as it was, with the focus given back when it closes, and
  `widgets::enter_pressed` is how a dialog reads the Enter that confirms it. A new field or dialog over the sheet uses
  them.
- **The question about saving** is opened by `open_dialog` alone, which puts the update's offer away: it is drawn over all.
  A Save that leaves the workbook unsaved (called off, refused, a copy in another format, which a message explains) keeps the
  question there. The question is a modal of its own (`dialogs/save_changes.rs`): Tab goes round its three buttons, Enter with none of
  them focused saves, Escape cancels. When the first window closes and another workbook moves into it, `answer_keys::another_window`
  makes the next question a new one, or the focus left on "Don't Save" would answer it.
- **No file open in the app is written over**: `Session::refuse_open_file` refuses in the engine (so for the command line, agents and macros
  too) a Save As over a file another workbook has open and an export over any open one, before the question about replacing.
  `io::same_file` compares the files, not the texts, so it reads the disk of the other workbooks: a save to the workbook's own path (plain
  Save, AutoSave) skips it, as one of them can be on a network that does not answer. It knows only the workbooks of this process, and not one that has no path (opened
  with a password, or imported).
- **A file is written over only after a question that named it.** The system's save dialog asks about the name typed, which may
  not be the one written (no type, a dot at the end, another type in an export). `app/save_to.rs` has the one function that says
  the final name, and asks by itself when a file has it and the dialog didn't ask. Every save that the person starts goes through
  `save_where` (with the dialog) or `save_at` (a path typed in the app); a test reads the sources for another use of `pick_save`.
- **A close the person asks for** (`file.close` and `window.close` through `run_or_alert`, and `request_quit`) loses nothing in
  silence. `settle_drafts` first enters what is typed over the sheet (cell, text box, header or footer, a sheet's name), and what
  the workbook refuses stops the close. `close_has_to_wait` says what has no question of its own: a dialog in which
  something was typed or chosen since it opened (`Dialog::changed` compares `values`, so what a dialog takes has to be there; not
  Find or Go To), recorded steps, a reply not sent. For a dialog left as it opened, and for a question with no answer, the
  close is Cancel. A script's `run` asks nothing. A new kind of draft goes into
  `Open::typing` and `settle_drafts`.
- **The end of the Windows session** asks nothing and writes no file of the person's, with AutoSave on or off:
  `apps/localsheets/src/recovery.rs` writes a copy of every unsaved workbook of every window, on a thread, and waits 1.5
  seconds at most in each of the two phases. A cell or text box being typed goes into the copy alone. The next start opens the
  copies as unsaved workbooks with no file, under a notice, and each is deleted when its workbook is saved or closed. A
  lock tells the copies of a running app from those of one that ended. The copies are in `LocalSheets\recovery` of
  `%LOCALAPPDATA%`, which does not roam (the settings folder on other systems). One that ends the app while it is opened or
  first drawn is opened again once, by itself, and then no more (`opening` counts the starts in a row); a copy that is not
  opened stays on the disk, and a message says which and where. Not in a copy: what is typed in a dialog, a header or
  a comment, the undo history, and **any workbook opened with a password**, which would be written in the clear (a notice says so once
  for each).
- **The same copies are made while the app works** (`Recovery::keep_up`, on by default, 5 minutes; File › Settings › Save): the
  first change that no copy has starts the clock, only what changed since its copy is written, on the same thread, and an app
  with nothing to write asks for no frame. A copy replaces the one before by rename, after its bytes are on the disk. One that
  can't be written is told in a notice, with the reason, once until all of them are written again. With
  the option on, a shutdown that is called off deletes no copy.

## Keyboard over the sheet (`crates/ui-egui`)
- **A question is confirmed only by a key given to it** (`answer_keys.rs`): an Enter, Space or Escape that was already down when
  it appeared, a repeat of a held key (also in another window, where egui takes the first one for a new press), and what comes right
  after a dialog of the system do nothing. Enter is the default answer
  only with the keyboard on an answer or on nothing. A new dialog, message or question goes through `answer_keys`.
- **A menu the app draws with `egui::Area`** is in the registry of `app_menus.rs` (a test reads the sources for one that is not):
  under it a plain key does not reach the sheet, Esc closes it, and a question that appears closes them all. The list of a
  validation also has the arrows and Enter, and a character closes it and begins the cell's new content (`grid/editor.rs`).
- **Paste over the grid** (`app/clipboard.rs`): text and a picture come with `Ctrl+V` as events; when the clipboard has neither, the key
  itself comes (S5 of `libs/egui/PATCHES.md`) and does what the ribbon's Paste does: picture files copied in the file manager, or
  "Nothing to paste.". The cells copied here go in, with Paste or with Enter while their border shows, only
  while `copy_is_current`: what was copied after them, in any program, wins. Windows counts the clipboard's changes, and the
  mark in the HTML of each copy tells when a clipboard manager or a remote desktop only wrote it again; elsewhere the text tells, and the
  same text copied in another program passes for the cells. A copy that finds the clipboard held by another program says so and stays
  here (`keep_copy_here`, as a script's does): what was on the clipboard before it is never pasted in its place. Every copy of cells goes
  through `copy_to_clipboard`. A new command that pastes the cells copied here goes in `run_asked`, which
  asks the same for Paste Special and Insert Copied Cells; a script's `run` doesn't.
- **Format Cells** shows the active cell and stores only what the person chose (`Chosen`, `dialogs/format_cells.rs`): the other cells
  selected can have other formats. A new control there tells it the field that a click chooses, also when the value is the one shown.
  Typing again the number that a box shows is no choice.
- **A field the app also writes to** (a reference clicked, a function picked) tells its undo with `field_undo::Shown`, or `Ctrl+Z`
  skips what the app wrote.
- **A field that every window draws** takes its id from `widgets::field_of_window`: egui keeps the selection by id, and a window
  without the keyboard would take it away from the one that has it.
- **Text for the screen goes through the catalog** (`widgets::tr(ui, "…")`, `Language::tr`, or `tr_error` for a message of the
  engine), whole, with `{placeholders}` for what changes. A new key gets its Portuguese in `i18n/pt.rs` or
  `cargo xtask i18n-report` (and a test) fails; what stays in English on purpose is listed, with the reason, in
  `xtask/src/i18n_report.rs`. The same goes for the label and the menu path of a new engine command: the engine keeps them in
  English, `ui-egui/src/command_names.rs` names them, and the ribbon and the search give a command the same name.
- **An error of the engine stays in English there** (the command line, agents and macros read it) and `tr_error` words it on the
  screen: a fixed text from `i18n/pt.rs`; one with a value in the middle from `i18n/pt_errors.rs`, under the engine's `format!`
  text letter for letter (`i18n/errors.rs` matches it). A name a person gave never takes a mark there, so it is never translated.
  `i18n-report` fails when a fixed error lacks its Portuguese, or when `pt_errors.rs` keeps a text the engine no longer has; a
  new error with a value is not reported, so add it there.
- **What the author of a sheet or a server wrote is shown as written**: `tr_error` would translate the half it knows. A message or toast with
  such a text goes with `SheetApp::by_author`.
- **`tr_error` can run in every frame**, so one message looks up at most `MAX_LOOKS` texts and the rest stays in English; a message box, a
  toast and the notice bar also keep the result (`widgets::worded`).
- **The command search offers only what can run from there** (`dialogs/command_search.rs`): a command that needs a parameter gets the dialog that
  asks for it in `asks`, or, when only macros and agents can say it, a line in `TOLD_WHAT`. A command that only answers (`cmd!(query …)`)
  goes the same way: the dialog or pane that shows the answer, or `TOLD_WHAT`. Tests run every item and fail on a missing parameter, and
  on an answer nobody sees.
- **What the app draws by itself has a name for the screen reader** (`widget_info`, `widgets::tab_for_readers`); `tests/it/control_names.rs`
  fails on something that takes a click and has none.
- **Never translate inside `widget_info`, `ctx.data`, `ctx.input` and the like**: egui runs those closures with its context locked,
  `tr(ui, …)` locks it again, and the app freezes (in `widget_info`, only for who has a screen reader on). Make the text before; a
  test reads the sources for it.

## Build
```
cargo build --locked          # debug
cargo test --locked           # tests (on Windows: -- --test-threads=1, UI tests); the vendored sources are always used (.cargo/config.toml), same as CI
cargo xtask ci                # the local gate: i18n, fmt, clippy, tests, assets, layers, cargo-deny, local-libs mirrors
packaging/windows/package.ps1 # MSI + portable (Windows)
packaging/linux/package.sh    # AppImage/deb/rpm/tar (Linux)
```

Technical code rules (never-crash, layers, everything is a command, assets policy):
`docs/architecture.md`; syncing with the upstream (what comes in and what stays out):
`docs/UPSTREAM-SYNC.md`. State and queue: `ROADMAP.md`.


## Upstream and the `C:\Dev\storytold` folder

Mentions of `storytold/*` in code, comments, docs and attributions (NOTICE/ATTRIBUTION) are historical reference and a license obligation. **Nothing** is read from `C:\Dev\storytold` in build, test or release: everything comes from the repo itself (crates.io pinned by the lock + vendored `libs/`/`vendor/` + vendored `assets/craft-fonts`). That folder exists only as a local reference for the `sync-upstream` skill.
