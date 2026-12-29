# ROADMAP — Local Sheets

Fork of gridcraft (gridcraft v0.16.1), rebranded for the Local suite. Pure Rust + egui, desktop.
**XLSX is the native format** — the fork invents no format of its own, so files and tools from the
upstream and from Excel stay compatible. How it is built: `docs/architecture.md`; decisions and the
why: `docs/decisions.md`.

**Stage: alpha.** It opens, edits and saves real-world spreadsheets; what is missing below is the
path to "ready for real work".

## What is missing (by area, in no order of difficulty)

- **XLSX fidelity.** The round-trip is tested with our own files; a corpus of third-party files and
  a real Excel are still to go through it (PivotTables, charts, conditional formatting, validation,
  dynamic arrays, tables): a repair prompt or silent loss is what costs the most. Unmodeled content
  (slicers, timelines, the data model, `extLst`) passes intact through the pass-through, but has
  never been checked in Excel.
- **Large spreadsheets.** No streaming read, and recalculation on a single thread.
- **Charts.** Shallow model: axis scale, label options, error bars and per-point formatting.
- **Non-Latin text.** No shaping (Arabic, Devanagari, Thai) and no bidi; the PDF export uses only
  the 14 standard fonts.
- **`.xls` and protected files.** `.xls` (BIFF) is only partly read and never written; encrypted
  `.xlsx` opens with the password, but is saved without it.
- **PivotTables.** Slicers, PivotCharts and calculated fields exist; calculated items do not. PivotTables
  were never checked in Excel.
- **Recovery.** Unsaved workbooks are copied every few minutes and when Windows signs out or shuts down, and
  come back at the next start; what was typed after the last copy, or in a dialog, is lost in a crash. A workbook opened with a password is never copied. A copy that makes the app crash is tried twice and
  then left on the disk, with a message that says where.
- **Keyboard.** Ribbon keytips are still partial, with fewer shortcuts than Excel.
- **Screen readers.** The ribbon, the tabs, the formula bar and the scroll bars have names; the cells of the grid are not
  exposed yet.
- **New spreadsheet from the file manager on Linux.** The packages install the `.desktop` file and
  the MIME types, but a "New document" template lives in each user's `~/Templates` (XDG), which a
  system package does not write; not done.
- **Localization.** The interface offers 19 languages. Brazilian Portuguese has every string, and
  `cargo xtask i18n-report` fails when a new one lacks it; the others show English where a string is
  missing (the report lists them per language), many command names in the command search and most
  errors of the engine among them. Still in English everywhere: the sentences of the macro step
  editor ("Set A1 to 5", "Repeat for each row of …"), the engine's rarer errors with a value in the
  middle (the ranges of a saved Solver model, the limits of a macro) and its details of what is
  damaged in a file, the reports of Solver, and About › Contributors and Models.

## Formats

| Format | Read | Write |
| --- | --- | --- |
| `.xlsx` (native) | yes, with styles, themes, formulas, tables, conditional formatting, validation, comments, links, charts, images, sparklines, pivots and print setup | yes |
| `.ods` | yes: data, numbers, text, booleans, dates, repeated cells/rows and merges (formulas become the last saved result) | no |
| `.xlsb` | yes: names, visibility, numbers, text, booleans, errors and merges (formulas become the last saved result) | no |
| `.xls` (BIFF8) | partial: values, formulas, number formats, merges, sizes, names and cell formatting; exact theme, charts, images, comments, conditional formatting and validation no | no |
| `.csv`/`.tsv`/`.txt` | yes (including `csvAsText`) | yes |
| `.xlsx` with password | yes (Agile and Standard) | without password |

Known import limits: `docs/ods-import.md`, `docs/xlsb-import.md`; pictures in cells:
`docs/cell-pictures.md`.

## Desktop integration

- Windows: Explorer's **New › Local Sheets Spreadsheet** (desktop and any folder) creates an empty
  `.xlsx` from `packaging/windows/new-spreadsheet.xlsx`. Explorer only offers the New entry of an
  extension's own class, so **installing Local Sheets makes it the owner of `.xlsx`** (also over
  Excel); uninstalling gives `.xlsx` back to the class it had before. The entry's name is English
  only (the MSI is English). Details: `packaging/windows/INSTALLATION.md`.

## References

`docs/architecture.md` · `docs/decisions.md` · `docs/cli.md` · `docs/control-protocol.md` ·
`docs/mcp.md` · `docs/macros.md` · `docs/releasing.md` · `docs/UPSTREAM-SYNC.md`
