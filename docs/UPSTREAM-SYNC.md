# Upstream sync (storytold/gridcraft)

The Local suite's port/rebrand: `main` is ours, the upstream is a source of candidate changes and
nothing enters without review.

## Base

- Upstream: `storytold/gridcraft`, tag **v0.16.1** = commit **e581bc95** (`Release 0.16.1`,
  2026-11-04). The tree was copied without history in the port's first commit (`4032f89`, phases
  A+B).
- Checked in the 2026-11-21 sync: the imported tree is not exactly the diff of `e581bc95` — two
  commits from the `main` of Nov 3 already came in it (`065f05db` MODE by index/FREQUENCY by binary
  search and `db05400e` each dependent listed once), with code and tests. They are not reappliable;
  the base for the next syncs stays `e581bc95`.
- Fork: `Styx-Studios/Local-Sheets`, own version on the `0.2.x` line (a new numbering avoids a false
  auto-update to the upstream).
- Nothing is read from `C:\Dev\storytold` in build, test or release; the folder is only a local
  reference for the `sync-upstream` skill.
- `docs/UPSTREAM-MAP.toml` records the paths that differ, what can be applied by script and what
  requires review.

## Vendored (outside the normal sync)

| Path | Origin | Rev |
|---|---|---|
| `libs/craft-libs` | `storytold/craft-libs` | `c5a1cbf` (with `vendor/`) |
| `libs/craft-libs/crates/update` | **`Styx-Studios/local-libs`** (the suite's single source) | checked by `scripts/check-mirror.sh` |
| `libs/craft-libs/crates/platform`, `libs/craft-libs/crates/i18n`, `libs/craft-libs/crates/window` | **`Styx-Studios/local-libs`** (ours since 2026-12-04) | `HASHES.platform`, `HASHES.i18n`, `HASHES.window` of the source | **out of `sync-upstream`**, like `update`: change them in the source and replicate with `scripts/sync.ps1 -Crate <crate> -Mode push`; `scripts/check-mirror.sh` fails on an edited copy |
| `libs/egui` | `storytold/egui` | `079906a` |
| `libs/winit` | `storytold/winit` | `3fd7ae6` |
| `libs/winprint.rs` | `storytold/winprint.rs` | `f084d35` |

`libs/winprint.rs` is the upstream tree at `f084d35`, byte for byte, the same tree as in Local Raster and Local
Vector (Local PDF has the same content). What came in with it: PDF job by stream (`17f5f1e`, `b334ebb`, `03a4fb6`, `800a6f9`), page rendered at the
job's resolution (`6f3012d`), multi-thread Direct2D factory (`f256775`), XML ticket (`2390a37`, `cbffb07`),
`PrintTicket::from_dev_mode` and `PrinterDevice::is_xps_driver` unused for now (`8ae097e`, `bc06a7c`), the teardown of
the tests' file ports (`f084d35`) and the PDFium download's build-dependencies optional behind the `pdfium` feature
(`6758393`). Left out: the upstream's CI, StepSecurity and Harden-Runner commits (`.github/workflows/` stays at
`c32b8e7` and `675a33c`) and `crates/gdi/Cargo.lock`. The app uses `winprint` with `default-features = false`;
`reqwest`, `sigstore-*` and `aws-lc-sys` are not compiled.

`craft-update` is a **conscious permanent fork** and stays outside the sync: bugfixes go straight
into the source (`local-libs`) and are replicated with `sync.ps1 -Mode push` (hash guard; the copy
here is a mirror). Never edit `libs/craft-libs/crates/update` by hand.

## Rebrand divergences (what is ours)

- Identity: crates `localsheets-*`, binaries `localsheets`/`localsheets-cli`, app id, ProgIds and
  the MSI's UpgradeCode, registry keys and configuration folder of our own.
- XLSX stays the native format — the fork introduces no format of its own, so files and tools from
  the upstream stay compatible.
- Own CI: no `storytold` org workflows; release by tag `vX.Y.Z` on Actions.
- Packaging in the suite's mold (per-machine and per-user MSI, AppImage/deb/rpm/tar, PKGBUILD).
- The `craft-fonts` fonts go through the asset policy filter
  (`crates/ui-egui/src/craft_fonts_policy.rs`).
- The AI tab (BYOK) is ours: vendored `libs/local-ai` + crate `localsheets-ai`, key in the OS
  keychain.
- MCP/CLI: server `crates/mcp` (stdio + headless/`Remote` backends) and the shared crate
  `craft-mcp` on `--connect`.

## Sync log

The base stays `e581bc95`: only chosen points enter (skill `sync-upstream`), not a bump.

| Date | Target (gridcraft) | Taken | Relevant discards |
|---|---|---|---|
| 2026-11-21 | `origin/main` of 2026-11-21 (`11a5711a`); commits from 2026-11-03 to 2026-11-11 | `aa4951fd` → `304690e` (WORKDAY, PIVOTBY, SORT and the D functions stop rescanning the input); `bbe08254` → `f8ca170` (TEXTJOIN builds the result inside the text limit); `7cb00883`+`9ab297ce` → `47045bf` (structural edit rewrites only the formulas it changes, with the `adjust_oracle` and `structural_edit_rewrite` oracles); `35e98156` → `d6f0f32` (a single work budget for all the calls of a hoisted function); `67a0b7f3`+`bc162524` → `293e380` (rasterization, splines and category labels with a cap) | `065f05db` and `db05400e` were already in the base; from `bc162524`, the `needs_sanitizing` fast path (we always sanitize and the levels already have a cap), the `BarRun` patch (we don't have bar merging) and the moving-average one (we sum the window directly, without block sums) |

No item asked for a crate or API we don't have; the only prerequisite was `Formula::with_expr`
(from `b6bbdcd5`, which we don't have), brought along in item 3's commit.
