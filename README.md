<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/com.local.localsheets.png" width="96" height="96" alt="Local Sheets icon">
</p>

<h1 align="center">Local Sheets</h1>

<p align="center">
  A desktop spreadsheet for Windows and Linux. It opens and saves <code>.xlsx</code>, works offline,
  needs no account, and is written in Rust, interface included.<br>
  <a href="https://github.com/Styx-Studios/Local-Sheets/releases/latest">Download</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="#where-it-comes-from">Where it comes from</a> ·
  <a href="#how-it-is-made">How it is made</a>
</p>

<!-- screenshot: a sample workbook with a formatted table, a chart and the formula bar in use; dark and light -->

## What it does

- **Write and edit.** A ribbon, a formula bar that points at cells while you build a formula (type
  `=SUM(` and click the range), the Name Box, sheet tabs, a fill handle, in-cell editing, Format
  Cells, Paste Special, Find and Replace, and Flash Fill.
- **Calculate.** A dependency-graph engine with dynamic arrays and spilling, LET and LAMBDA with the
  functions that take one (MAP, REDUCE, SCAN, BYROW, BYCOL, MAKEARRAY), structured table
  references, iterative calculation, and the worksheet function families Excel users look for:
  lookup, text, date, statistics, financial, engineering and database.
- **Format.** Cell styles and themes, borders, conditional formatting (rules, data bars, colour
  scales, icon sets), table styles, and pictures inside a cell as well as floating over the grid.
- **Analyse.** Sort, AutoFilter and Advanced Filter, Text to Columns, Remove Duplicates, data
  validation, outlines and subtotals, PivotTables with a field list, Goal Seek, Solver (linear,
  nonlinear and evolutionary), the Data Analysis tools, and what-if scenarios and data tables.
- **Chart.** Columns and bars, line, area, pie, doughnut, scatter, bubble, radar, histogram,
  waterfall, funnel, treemap, sunburst, box and whisker, stock and combo charts, with a Chart Design
  tab and a format pane.
- **Print and export.** Page setup, Page Break Preview, printing through the system spooler, and a
  self-contained PDF writer: Save As PDF exports the active sheet; every sheet goes through the
  `sheets: "all"` parameter (CLI and MCP).
- **Automate.** Everything the app does to a workbook is a command with undo, and the ribbon, the
  keyboard, the CLI and MCP all run the same command ids. A command search finds any of them.
  Macros are typed lists of those same commands (recorded or written by hand), not VBA.
- **Work in your window.** Each workbook opens in its own window; the interface is translated and
  the View tab switches the language, Spanish also switches formula entry to its Spanish names for
  the common functions, with decimal commas and semicolon separators, and the theme is Automatic,
  Light or Dark.
- **Drive it from outside.** A CLI, a JSON control channel on localhost, and an MCP server use the
  same commands a person does, headless or in the window you are looking at
  ([docs/cli.md](docs/cli.md), [docs/mcp.md](docs/mcp.md)).

What is planned or missing is in the [roadmap](ROADMAP.md).

### Keyboard only and screen readers

`Tab` and `Shift+Tab` walk every control of each screen and dialog, and `Space` or `Enter` activates the focused
one; a test walks them on every change, so a control that Tab cannot reach fails the build. Controls announce a
name and a role to screen readers through AccessKit (UI Automation on Windows, AT-SPI on Linux). We have not yet
run the app end to end with NVDA, Narrator or Orca: if something reads wrong or cannot be reached, please open an
issue.

One place differs, on purpose. On the sheet, `Tab` and `Shift+Tab` move the active cell, and the grid takes
the keyboard whenever nothing else has it, so from the sheet the ribbon is reached with the key tips and the
command shortcuts, and the command palette; the test lifts the grid's hold on `Tab` to walk the ribbon, the
panes and the status bar. The cells themselves are painted on the grid and are not exposed to screen readers
as a table yet. The AI panel with a connection set is not covered by the test.

## Formats

| Format | Read | Write |
| --- | --- | --- |
| `.xlsx`, `.xlsm` (native) | yes: styles, themes, formulas, tables, conditional formatting, validation, comments, links, charts, pictures, sparklines, PivotTables and print setup; an `.xlsm` keeps its VBA project, which is never run | yes (saving to `.xlsm` writes the VBA project back) |
| `.xltx` (template) | yes, as a workbook | yes, by path (CLI and MCP) |
| `.xlt` (Excel 97–2003 template) | partial, like `.xls` below | no |
| `.csv`, `.tsv`, `.txt`, `.tab` | yes (comma and tab-separated text) | yes: CSV in the Save As list; TSV, TXT and TAB by path (CLI and MCP) |
| `.json` | Local Sheets' own JSON workbook, for scripts | yes, by path (CLI and MCP) |
| `.ods` | worksheet data; a formula becomes its last saved result | no |
| `.xlsb` | worksheet data; a formula becomes its last saved result | no |
| `.xls` (Excel 97–2003) | partial: values, formulas, number formats, cell formatting, merges, row and column sizes, names and print setup; charts, pictures, comments, conditional formats and validation are skipped with a warning | no |
| `.slk` (SYLK) | values, formulas and number formats | no |
| `.html` | a page's table, opened as a sheet | yes (Save as Web Page) |
| `.pdf` | — | yes: the active sheet; every sheet with `sheets: "all"` (CLI and MCP) |
| `.xlsx` with a password | yes (Agile and Standard encryption) | saved without the password |

XLSX is the native format because it is the one other tools read: the fork introduces no format of
its own. Parts of a workbook the app does not model (ActiveX controls, OLE objects, XML maps and
similar) are carried through a save, so opening and saving does not throw them away; that
pass-through has never been checked in Excel ([architecture notes](docs/architecture.md)).

CSV fields are read like typed cell input, so `000123` is read as a number; the `file.open` command
takes `csvAsText` to keep every field as text, which matters for SKUs, GTINs and ZIP codes. Python
cells (`PY`) that a file carries are kept and saved, but this build runs no Python: new or changed
code shows `#BLOCKED!`. PDF export uses the 14 standard PDF fonts and embeds no font; characters
outside them are written in a predefined Adobe-GB1 CID font, and scripts that need shaping (Arabic,
Devanagari, Thai) are not shaped yet.

## AI

The AI tab is off until you add a connection: a provider preset (Google Gemini, OpenAI, Groq,
OpenRouter, OpenCode Zen or Go, or any OpenAI-compatible endpoint), an editable base URL, a model
from the provider's own list, and your key. The key goes to the operating system's keychain, not to
a file in the repository.

Its actions: write a table from a description, continue a column, write one formula for a cell, and
label the columns of a table so the app can apply one of its own formatting presets. An answer is
applied through the app's own commands in one undo step, so a failed apply rolls back, and an answer
that does not fit the sheet is a message, not a half-written sheet. A generated table comes back in
the language you wrote the description in (when the app cannot tell, the model is asked to follow
your text, with the interface language as the tie-break); its dates are
date cells, its money columns take the currency you named (else the one of that language), and the
colours you ask for fill the header and the columns, whatever the preset. The text you send goes
only to the provider you chose; a local server such as llama.cpp or Ollama works the same way.

## Network and privacy

- Your workbooks never leave the computer through the app.
- When it starts, the app asks GitHub whether a newer release exists and offers it. "Check for
  updates at startup" in File › Settings turns the check off; a check that fails stays in the log
  and says nothing.
- AI does nothing until you add a provider and your own key (see [AI](#ai)); then the text you send
  goes to that provider and nowhere else.
- The JSON control channel listens on localhost only, and only when you start the app with
  `--control <port>`. Every connection must present the app's token, and the CLI sends it only to
  this machine.
- No account, analytics or crash reporting.

Security notes, all checkable in this repository:

- The app's own crates and both binaries forbid `unsafe` (a workspace lint). Lower layers do not,
  as in every desktop app: the window system (winit), the GPU (wgpu) and the Windows print layer
  (`libs/winprint.rs`, which isolates its Win32 calls in one module).
- Updates and AI requests use rustls with a pure-Rust provider (RustCrypto); no C TLS library is in
  the installed program.
- A downloaded update is checked against the release's SHA-256, and a file that no published
  checksum vouches for is refused before it is installed.
- Releases are built only by GitHub Actions from a tagged commit with locked dependencies.
  `cargo-deny` checks licenses, bans and sources, and no dependency may come from a git URL; the
  accepted advisory exceptions are written down with their reasons in
  [deny.toml](deny.toml).

## Download

Windows 10 version 1709 or later, 64-bit: an `.msi` per-machine or per-user installer, or a portable
`.zip` with `localsheets.exe` and `localsheets-cli.exe`. Without a graphics card that DirectX 12 or
OpenGL can use, the processor draws the window, more slowly; if nothing can draw it, the app says so
and does not open. Linux (x86_64): `.AppImage`, `.deb`, `.rpm`, `.tar.gz`
or an Arch `.pkg.tar.zst`. All in
[Releases](https://github.com/Styx-Studios/Local-Sheets/releases/latest). macOS and BSD build from
source; no artifacts are published for them.

Each release has a `SHA256SUMS.txt` with the SHA-256 of every file. To check a download, compare
its hash with the file's line there (`sha256sum <file>` on Linux, `Get-FileHash <file>` in
PowerShell). The in-app updater makes the same check and refuses a file that doesn't match.

The `.deb` and `.rpm` depend on xkbcommon and Vulkan or EGL, and recommend the X11 and Wayland
client libraries and a desktop portal, because the app opens those when it starts; a tarball install
has to provide them itself. The lists are in
[packaging/linux/nfpm.yaml](packaging/linux/nfpm.yaml).

## Where it comes from

Local Sheets is a fork of [GridCraft](https://github.com/storytold/gridcraft) by
[ArtCraft](https://getartcraft.com), MIT or Apache-2.0, started from the upstream `v0.16.1` tree.
The spreadsheet engine is their work: the formula language, the calculation engine, the XLSX reader
and writer, and the decision to write all of it in Rust.

**Why a fork.** We wanted a set of desktop apps that look and behave the same, update and sign the
same way, and follow our own priorities: Windows and Linux first, files that stay local, AI only
with your own key, and agents able to drive every app. A fork lets us decide that without asking the
upstream to change direction.

We also wanted "written in Rust" to hold for everything the app runs. The updater and the AI client
reach the network through a pure-Rust TLS provider (rustls with RustCrypto, in
`libs/rustls-rustcrypto`), so `ring`, `aws-lc` and OpenSSL are not in the program you install.

**What changed here:**

- Name, icon, app and installer identifiers, and the configuration folder.
- The shell shared by all Local apps: Automatic/Light/Dark themes, settings, command search, the AI
  tab and the update prompt.
- Our own updater (a permanent fork of the suite's updater) and our own release pipeline: MSIs
  per-machine and per-user, plus a portable ZIP on Windows; AppImage, deb, rpm, tarball and an Arch
  package on Linux; all published from a tag.
- XLSX stays the native format, so files and tools from the upstream and from Excel stay
  compatible.
- Live automation of the open app goes through `craft-mcp`, shared by the Local apps.

**What we still take from upstream:** bug fixes that matter to us (crashes, data loss, security,
file compatibility), reviewed one by one and adapted. New features and UI changes are not merged
automatically. Each sync is recorded in [docs/UPSTREAM-SYNC.md](docs/UPSTREAM-SYNC.md).

## How the app is built

| Part | What it holds |
|---|---|
| `crates/core`, `crates/model`, `crates/numfmt` | cell addresses and values, the document model, number formats. No UI |
| `crates/formula`, `crates/functions`, `crates/calc` | the formula language, the function library, and the calculation engine with dependency-driven recalculation |
| `crates/xlsx` | file formats: XLSX, CSV, XLSB, ODS and `.xls` import, encrypted workbooks |
| `crates/chart`, `crates/pdf`, `crates/math` | chart layout, the PDF writer, equation layout |
| `crates/engine` | the command layer every front end goes through: commands with ids, undo, journal |
| `crates/ui-egui` | the egui window: ribbon, formula bar, grid, dialogs |
| `crates/mcp`, `crates/ai` | the MCP server and the optional AI actions |
| `apps/localsheets`, `apps/localsheets-cli` | the desktop app and the command-line tool |
| `libs/` | vendored forks and shared libraries (egui, winit, craft-libs, local-ai, rustls-rustcrypto) |

More in [docs/architecture.md](docs/architecture.md).

## Build from source

Rust 1.95 or newer.

```sh
git clone https://github.com/Styx-Studios/Local-Sheets
cd Local-Sheets
cargo run --release -p localsheets   # the app
cargo xtask ci                       # all local checks
```

The bundled fonts come from `assets/craft-fonts`, which is vendored and always embedded by the
build. On Linux the build needs, among others, `pkg-config` and the X11, Wayland, GTK3 and
xkbcommon development packages; the exact list is in the
[CI workflow](.github/workflows/ci.yml).

## How it is made

Local Sheets follows the same rules as every Local app: local files and no account, Rust only
(including the UI and the cryptography), one self-contained repository per app, forks with selective
sync, governed dependencies, releases built from a tag, optional AI with your own provider,
and MCP so agents can use the app. Most of the code is written by AI coding agents from written plans, reviewed by the maintainer and held to the same checks and CI. The
reasons for each decision:
[How we make the Local apps](https://github.com/Styx-Studios/.github/blob/main/profile/README.md#how-we-make-the-local-apps).

## License

MIT or Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE),
[NOTICE](NOTICE)). The upstream GridCraft and ArtCraft credits are kept in `NOTICE`; every bundled
font, icon and image with its author, source and license is in [ATTRIBUTION.md](ATTRIBUTION.md).
Builds embed the `craft-fonts` fonts (SIL Open Font License 1.1), listed there too.

Local Sheets is an independent app and is not affiliated with Microsoft; the Excel names in the
interface describe compatible behaviour.
Other Local apps: [the full list](https://github.com/Styx-Studios).
