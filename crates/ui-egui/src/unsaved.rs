//! What would be lost if the app went away now, for the copies the desktop writes from time to time and
//! when the session of the system ends, and the way such a copy comes back.

use std::path::PathBuf;
use std::sync::Arc;

use localsheets_engine::model::{Workbook, python};
use localsheets_engine::{DocState, Session, Trust, io};
use serde_json::{Value as Json, json};

use crate::app::vba_notice;
use crate::{Notice, NoticeKind, SheetApp, editor, formula_locale};

/// The notice over a workbook that came back from a copy. The copies are made from time to time, so it can lack
/// what was done right before the end.
const RECOVERED: &str = "Recovered: unsaved changes from before Local Sheets closed. The last ones may be missing. Save the workbook to keep them.";

/// The message about copies that were not opened.
const UNOPENED: &str = "Copies of workbooks with unsaved changes could not be opened, and are still on this computer. To stop this message, delete the folder of each one:";

/// The notice about a workbook that gets no copy.
const NO_COPY: &str = "{name}: no recovery copy is made of a workbook whose file has a password. Save it often to keep your changes.";

/// The notice when copies are not being written. What to do comes before the reason, which can be long.
const COPY_FAILED: &str = "Recovery copies can't be written. Save often. Reason: {why}";

/// Engine commands that enter one draft (a cell or a text box) into the copy of its workbook.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    /// The sheet that has to be active first.
    sheet: Option<usize>,
    command: &'static str,
    params: Json,
    /// What enters the characters as they are when the command refuses them: a formula half typed.
    as_text: Option<Json>,
}

/// A workbook with unsaved changes, or with something being typed in it.
#[derive(Clone, Debug)]
pub struct Unsaved {
    /// `DocState::uid`.
    pub doc: u64,
    pub title: String,
    pub path: Option<String>,
    /// It came from a file with a password: nothing of it may be written in the clear.
    pub encrypted: bool,
    workbook: Arc<Workbook>,
    drafts: Vec<Draft>,
}

impl Unsaved {
    /// Whether a copy of `other` holds the same.
    pub fn same(&self, other: &Self) -> bool {
        self.doc == other.doc && Arc::ptr_eq(&self.workbook, &other.workbook) && self.drafts == other.drafts
    }

    /// The name of its copy, with the extension that keeps a VBA project.
    pub fn file_name(&self) -> &'static str {
        if self.workbook.vba_project.is_some() { "book.xlsm" } else { "book.xlsx" }
    }

    /// The bytes of a copy at `path`, the drafts entered in it. The open workbook stays as it is. Takes
    /// as long as a save: not for the thread of the interface.
    pub fn bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let with_drafts = if self.drafts.is_empty() { None } else { Some(self.with_drafts()) };
        io::save_file_bytes(with_drafts.as_deref().unwrap_or(&self.workbook), path).map_err(|e| e.to_string())
    }

    fn with_drafts(&self) -> Arc<Workbook> {
        let mut session = Session::new();
        session.add_document(DocState::from_saved((*self.workbook).clone(), None, String::new(), Trust::FromFile));
        for draft in &self.drafts {
            if let Some(sheet) = draft.sheet
                && let Err(e) = session.execute("sheet.activate", json!({"sheet": sheet}))
            {
                log::warn!("a text being typed is not in the copy: {e}");
                continue;
            }
            let entered = session.execute(draft.command, draft.params.clone());
            let entered = match (entered, &draft.as_text) {
                (Err(_), Some(params)) => session.execute(draft.command, params.clone()),
                (entered, _) => entered,
            };
            if let Err(e) = entered {
                log::warn!("a text being typed is not in the copy: {e}");
            }
        }
        session.active().map_or_else(|| self.workbook.clone(), |doc| doc.wb.clone())
    }
}

/// How `ed` would be entered, `None` when that changes nothing.
fn cell_draft(ed: &editor::EditState, wb: &Workbook) -> Option<Draft> {
    let sheet = ed.sheet_in(wb)?;
    let cell = ed.cell.a1();
    if ed.python {
        let old = wb.sheet(sheet).and_then(|sh| sh.cell(ed.cell)).and_then(|c| c.py.as_deref()).map(|py| py.code.as_str());
        let changed = old.unwrap_or_default() != python::normalize_code(&ed.text);
        // No code at all clears the cell, as entering it does.
        let (command, params) = if ed.text.is_empty() {
            ("cell.set", json!({"sheet": sheet, "cell": cell, "input": ""}))
        } else {
            ("python.set", json!({"sheet": sheet, "cell": cell, "code": ed.text}))
        };
        return changed.then_some(Draft { sheet: None, command, params, as_text: None });
    }
    if ed.original.as_ref() == Some(&ed.text) {
        return None;
    }
    let set = |input: &str| json!({"sheet": sheet, "cell": cell, "input": input});
    let as_text = set(&format!("'{}", ed.text));
    let params = formula_locale::canonical(&ed.text, ed.locale, wb, sheet, ed.cell).map_or_else(|_| as_text.clone(), |text| set(&text));
    Some(Draft { sheet: None, command: "cell.set", params, as_text: Some(as_text) })
}

impl SheetApp {
    /// Every workbook with unsaved changes, and every one with something typed and not entered yet, in
    /// any window: the active one first.
    pub fn unsaved(&self) -> Vec<Unsaved> {
        let mut drafts: Vec<(u64, Draft)> = Vec::new();
        let drawn = (self.editor.as_ref(), self.text_box_editor.as_ref());
        for (cell, text_box) in self.parked_windows().map(|w| (w.editor, w.text_box)).chain([drawn]) {
            if let Some(ed) = cell
                && let Some(i) = self.session.document_index(ed.doc)
                && let Some(draft) = self.session.documents().get(i).and_then(|doc| cell_draft(ed, &doc.wb))
            {
                drafts.push((ed.doc, draft));
            }
            if let Some((doc, sheet, params)) = text_box.and_then(crate::text_box::EditState::unsaved) {
                drafts.push((doc, Draft { sheet: Some(sheet), command: "shape.setText", params, as_text: None }));
            }
        }
        let of = |doc: &DocState| -> Vec<Draft> { drafts.iter().filter(|(uid, _)| *uid == doc.uid).map(|(_, draft)| draft.clone()).collect() };
        let mut unsaved: Vec<_> = self
            .session
            .documents()
            .iter()
            .map(|doc| (doc, of(doc)))
            .filter(|(doc, drafts)| doc.is_dirty() || !drafts.is_empty())
            .map(|(doc, drafts)| Unsaved {
                doc: doc.uid,
                title: doc.display_title(),
                path: doc.path.clone(),
                encrypted: doc.encrypted,
                workbook: doc.wb.clone(),
                drafts,
            })
            .collect();
        let active = self.session.active().map(|doc| doc.uid);
        unsaved.sort_by_key(|work| Some(work.doc) != active);
        unsaved
    }

    /// Opens a copy written by [`Unsaved::bytes`] as an unsaved workbook with no file, so that Save asks
    /// where to put it: `original` is only what the workbook says of itself. `file` is the copy's own
    /// path. Gives back the document's `uid`.
    pub fn open_recovered(&mut self, file: &str, title: &str, original: Option<&str>) -> Result<u64, String> {
        let bytes = io::read_file(file).map_err(|e| e.to_string())?;
        // Anything that is no known format would open as text.
        if !bytes.starts_with(b"PK") {
            return Err("it is not a workbook".into());
        }
        let (mut workbook, warnings) = io::open_bytes(file, &bytes).map_err(|e| e.to_string())?;
        // Where the relative paths to other workbooks were written for.
        workbook.source_dir = io::source_dir(file);
        workbook.source_path = original.and_then(io::source_path);
        let mut doc = DocState::new(workbook, None, title.to_owned(), Trust::FromFile);
        // Not what any file holds.
        doc.saved = Arc::new((*doc.wb).clone());
        let uid = doc.uid;
        self.session.add_document(doc);
        self.follow_active_window();
        let recovered = self.ui.language.tr(RECOVERED);
        let warnings: Vec<_> = warnings.iter().map(String::as_str).collect();
        // Saved as .xlsx it would lose its macros: both things are said.
        self.notice = Some(match vba_notice(&warnings) {
            Some(vba) => Notice { text: format!("{recovered} {}", self.ui.language.tr(&vba.text)), ..vba },
            None => Notice { text: recovered.to_owned(), kind: NoticeKind::Info, action: None },
        });
        Ok(uid)
    }
}

impl SheetApp {
    /// Says which `copies` were not opened: the title of the workbook, when it is known, and where the copy
    /// is. `false` while another message is on the screen: to be tried again.
    pub fn tell_unopened_copies(&mut self, copies: &[(String, PathBuf)]) -> bool {
        if self.message.is_some() {
            return false;
        }
        let mut text = self.ui.language.tr(UNOPENED).to_owned();
        for (title, path) in copies {
            text.push('\n');
            if !title.is_empty() {
                text.push_str(title);
                text.push_str(": ");
            }
            text.push_str(&path.to_string_lossy());
        }
        self.message = Some(("Local Sheets".into(), text));
        true
    }
}

impl SheetApp {
    /// Says that `work`, from a file with a password, has no copy. `false` while another notice is on the
    /// screen: to be tried again.
    pub fn tell_no_copy(&mut self, work: &Unsaved) -> bool {
        self.tell(self.ui.language.tr(NO_COPY).replace("{name}", &work.title))
    }

    /// Says that a copy was not written, and `why`. `false` as in [`SheetApp::tell_no_copy`].
    pub fn tell_copy_failed(&mut self, why: &str) -> bool {
        let language = self.ui.language;
        self.tell(language.tr(COPY_FAILED).replace("{why}", &language.tr_error(why)))
    }

    fn tell(&mut self, text: String) -> bool {
        if self.notice.is_some() {
            return false;
        }
        self.notice = Some(Notice { text, kind: NoticeKind::Info, action: None });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;

    fn app() -> SheetApp {
        let mut session = Session::new();
        session.new_workbook();
        let mut app = SheetApp::new(session, Services::default());
        app.follow_active_window();
        app
    }

    fn input(app: &mut SheetApp, cell: &str) -> Json {
        app.run("cell.get", json!({"cell": cell})).unwrap()
    }

    /// The copy of the only unsaved workbook of `app`, opened by an app that starts.
    fn reopened(app: &SheetApp) -> SheetApp {
        let works = app.unsaved();
        assert_eq!(works.len(), 1);
        let (mut workbook, _) = io::open_bytes("book.xlsx", &works[0].bytes("book.xlsx").unwrap()).unwrap();
        workbook.source_dir = None;
        let mut next = app_with(workbook);
        next.follow_active_window();
        next
    }

    fn app_with(workbook: Workbook) -> SheetApp {
        let mut session = Session::new();
        session.add_document(DocState::new(workbook, None, "Copy".into(), Trust::FromFile));
        SheetApp::new(session, Services::default())
    }

    #[test]
    fn a_cell_being_typed_is_in_the_copy_and_only_there() {
        for (typed, formula, value) in [("=1+2", Some("1+2"), json!(3.0)), ("12", None, json!(12.0)), ("=1+(", None, json!("=1+("))] {
            let mut app = app();
            assert!(app.unsaved().is_empty());
            app.begin_edit(Some(typed.into()), false);
            let mut copy = reopened(&app);
            let cell = input(&mut copy, "A1");
            assert_eq!(cell["value"], value, "{typed}: {cell}");
            assert_eq!(cell["formula"].as_str().map(|f| f.trim_start_matches('=')), formula, "{typed}");
            let doc = app.session.active().unwrap();
            assert!(!doc.is_dirty() && doc.undo.is_empty(), "{typed}: the open workbook was changed");
            assert_eq!(app.editor.as_ref().unwrap().text, typed);
        }
    }

    /// F2 and nothing typed is no change.
    #[test]
    fn a_cell_opened_and_left_as_it_was_is_nothing_unsaved() {
        let mut app = app();
        app.run("cell.set", json!({"cell": "A1", "input": "=1+1"})).unwrap();
        let doc = app.session.active_mut().unwrap();
        doc.saved = doc.wb.clone();
        app.begin_edit(None, false);
        assert!(app.editor.is_some() && app.unsaved().is_empty());
    }

    #[test]
    fn a_text_box_and_the_cells_of_every_window_are_in_the_copies() {
        let mut app = app();
        let id = app.run("insert.textBox", json!({"at": "B2", "text": "One"})).unwrap()["shape"].as_u64().unwrap();
        assert!(app.begin_text_box_edit(u32::try_from(id).unwrap()));
        app.text_box_editor.as_mut().unwrap().text = "Two".into();
        // Not `file.new`, which enters the text first.
        app.session.new_workbook();
        app.follow_active_window();
        app.begin_edit(Some("typed".into()), false);
        let works = app.unsaved();
        assert_eq!(works.len(), 2, "{works:?}");
        assert_eq!(works[0].doc, app.session.active().unwrap().uid, "the active one first");
        assert!(works[0].with_drafts().sheets[0].cells.len() == 1);
        assert_eq!(works[1].with_drafts().sheets[0].shapes[0].text, "Two");
        assert_eq!(app.session.documents()[0].wb.sheets[0].shapes[0].text, "One");
    }

    #[test]
    fn a_copy_comes_back_unsaved_and_without_a_file() {
        let folder = std::env::temp_dir().join(format!("localsheets-unsaved-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("book.xlsx");
        let file = file.to_str().unwrap();
        let mut app = app();
        app.run("cell.set", json!({"cell": "A1", "input": "12"})).unwrap();
        std::fs::write(file, app.unsaved()[0].bytes(file).unwrap()).unwrap();
        let mut next = SheetApp::new(Session::new(), Services::default());
        next.ui.language = crate::i18n::Language::PtBr;
        let uid = next.open_recovered(file, "Budget.xlsx", Some("C:\\Docs\\Budget.xlsx")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(input(&mut next, "A1")["value"], json!(12.0));
        let doc = next.session.active().unwrap();
        assert!(doc.uid == uid && doc.is_dirty() && doc.path.is_none(), "Save has to ask");
        assert_eq!(doc.display_title(), "Budget.xlsx");
        let notice = next.notice.as_ref().unwrap();
        assert!(notice.text != RECOVERED && !notice.text.is_empty(), "translated");
    }

    #[test]
    fn what_is_said_of_the_copies_is_translated() {
        let vba = vba_notice(&["macros (VBA project) were kept but not executed"]).unwrap().text;
        for language in crate::i18n::Language::ALL.into_iter().filter(|language| *language != crate::i18n::Language::En) {
            for text in [RECOVERED, UNOPENED, NO_COPY, COPY_FAILED, &vba] {
                let translated = language.tr(text);
                assert_ne!(translated, text, "{language:?}");
                for hole in ["{name}", "{why}"] {
                    assert_eq!(translated.contains(hole), text.contains(hole), "{language:?}: {translated}");
                }
            }
        }
    }

    /// A workbook with macros comes back saying both things, and Save As offers the type that keeps them.
    #[test]
    fn a_copy_with_macros_says_so_and_is_saved_with_them() {
        let folder = std::env::temp_dir().join(format!("localsheets-unsaved-vba-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("book.xlsm");
        let file = file.to_str().unwrap();
        let mut app = app();
        app.run("cell.set", json!({"cell": "A1", "input": "12"})).unwrap();
        let vba = Arc::new(b"carried and never read".to_vec());
        Arc::make_mut(&mut app.session.active_mut().unwrap().wb).vba_project = Some(vba.clone());
        let work = app.unsaved().remove(0);
        assert_eq!(work.file_name(), "book.xlsm");
        std::fs::write(file, work.bytes(file).unwrap()).unwrap();
        for (title, suggests) in [("Budget.xlsm", "Budget.xlsm"), ("Book1", "Book1.xlsm"), ("Q1 v1.2", "Q1 v1.2.xlsm"), ("Old.xlsx", "Old.xlsm")] {
            let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let (asks, target) = (asked.clone(), folder.join("Kept"));
            let target = target.to_string_lossy().into_owned();
            let pick = move |suggested: &str| {
                asks.borrow_mut().push(suggested.to_owned());
                // A name typed without its type.
                Some(target.clone())
            };
            let mut next = SheetApp::new(Session::new(), Services { pick_save: Some(Box::new(pick)), ..Default::default() });
            next.open_recovered(file, title, None).unwrap();
            let notice = next.notice.clone().unwrap();
            assert!(notice.text.contains(RECOVERED) && notice.text.contains("VBA"), "{}", notice.text);
            assert!(notice.kind == NoticeKind::Warning && notice.action.is_some());
            next.run_or_alert("file.save", json!({}));
            next.after_engine();
            assert_eq!(*asked.borrow(), [suggests]);
            let kept = folder.join("Kept.xlsm");
            let back = io::open_bytes("Kept.xlsm", &std::fs::read(&kept).unwrap()).unwrap().0;
            assert_eq!(back.vba_project.as_ref(), Some(&vba), "{title}");
            std::fs::remove_file(&kept).unwrap();
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
