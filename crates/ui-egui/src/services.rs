use std::cell::Cell;
use std::rc::Rc;

use super::printing;

type PickSave = Box<dyn Fn(&str) -> Option<String>>;
type OpenUrl = Box<dyn Fn(&str)>;
type CopyHtml = Box<dyn FnMut(&str, &str) -> Result<(), CopyError>>;
type Download = Box<dyn Fn(&str, &[u8])>;
type PrintPdf = Box<dyn Fn(&[u8])>;

/// Another program has the system clipboard open, so what it holds can't be known now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipboardBusy;

/// Why a copy did not go to the system clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyError {
    /// Another program has it open.
    Busy,
    /// The host can't publish this, and says why: the plain text alone may still go.
    Other(String),
}

/// Reads a text of the system clipboard, the plain one or the HTML: `None` when it holds none.
pub type PasteText = Box<dyn FnMut() -> Result<Option<String>, ClipboardBusy>>;

/// Host services the platform shell provides (file pickers, opening URLs).
#[derive(Default)]
pub struct Services {
    /// Desktop: discover configured printers on a worker.
    pub printers: Option<printing::Discover>,
    /// Desktop: submit the PDF with the chosen settings on a worker.
    pub print_native: Option<printing::Submit>,
    pub pick_open: Option<Box<dyn Fn() -> Option<String>>>,
    pub pick_save: Option<PickSave>,
    /// Native picture picker (PNG/JPEG), separate from workbook opening.
    pub pick_picture: Option<Box<dyn Fn() -> Option<String>>>,
    /// Browser picture picker. Each dialog owns its inbox, so canceled picks cannot
    /// insert into a subsequent dialog or open the image as a workbook.
    pub pick_picture_async: Option<Box<dyn Fn(Inbox)>>,
    pub open_url: Option<OpenUrl>,
    /// Publish HTML and its plain-text alternative together. `Ok` means the host owns the
    /// write (including any asynchronous fallback). While another program has the clipboard open, the host
    /// tries for a moment and then says so: the cells are kept for Local Sheets alone. Another error uses egui's text path.
    pub copy_html: Option<CopyHtml>,
    /// Read the HTML flavour of the system clipboard when the user pastes text, so cells the
    /// source spreadsheet recorded as numbers stay numbers ("Rp10,000.00" → 10000). `None` from
    /// the host pastes the plain text alone. It also tells whether a clipboard that changed still has the
    /// cells copied in Local Sheets, by the mark that went with them.
    pub paste_html: Option<PasteText>,
    /// Read the system clipboard's plain text for the ribbon and menu Paste commands (Cmd/Ctrl+V
    /// gets it from egui's `Event::Paste`), and to tell whether the cells copied in Local Sheets are still
    /// the last thing copied: when the host returns other text, or `None`, they are not pasted in its place.
    /// Without the service (web), Local Sheets's own clipboard is pasted.
    pub paste_text: Option<PasteText>,
    /// How many times the system clipboard changed, whichever program did it, where the system counts that (Windows):
    /// something copied elsewhere can have the same text as the cells copied in Local Sheets. Without a count the text tells.
    pub clipboard_count: Option<Box<dyn Fn() -> Option<u32>>>,
    /// Read the picture on the system clipboard for the ribbon and menu Paste commands when it
    /// holds no text (Cmd/Ctrl+V gets it from egui's `Event::PasteImage`).
    pub paste_image: Option<Box<dyn FnMut() -> Option<image::RgbaImage>>>,
    /// Read the files on the system clipboard (copied in a file manager): the pictures among them are
    /// pasted when it holds neither text nor a picture. Empty when there are none.
    pub paste_files: Option<Box<dyn FnMut() -> Vec<std::path::PathBuf>>>,
    /// Web: deliver a file to the user (name, bytes).
    pub download: Option<Download>,
    /// Web: start an asynchronous file pick; the bytes arrive later in `inbox`.
    pub open_async: Option<Box<dyn Fn()>>,
    /// Files delivered asynchronously (name, bytes), opened on the next frame.
    pub inbox: Option<Inbox>,
    /// Web: hand PDF bytes to the browser's print flow directly (no download,
    /// no intermediate file) — opens the system print dialog on that PDF.
    pub print: Option<PrintPdf>,
}

impl Services {
    /// Wraps the pickers that hold the app until their dialog closes, so that the flag returned is set
    /// after each one: the key that closed it may still be down.
    pub(crate) fn tell_after_dialogs(&mut self) -> Rc<Cell<bool>> {
        let closed = Rc::new(Cell::new(false));
        for picker in [&mut self.pick_open, &mut self.pick_picture] {
            if let Some(pick) = picker.take() {
                let closed = closed.clone();
                *picker = Some(Box::new(move || {
                    let picked = pick();
                    closed.set(true);
                    picked
                }));
            }
        }
        if let Some(pick) = self.pick_save.take() {
            let closed = closed.clone();
            self.pick_save = Some(Box::new(move |suggested: &str| {
                let picked = pick(suggested);
                closed.set(true);
                picked
            }));
        }
        closed
    }
}

/// Shared queue of files read asynchronously (browser file picker, drag and drop).
pub type Inbox = std::sync::Arc<std::sync::Mutex<Vec<(String, Vec<u8>)>>>;

/// Which parts of the app's own window chrome are drawn. Everything is on by default; a host
/// that embeds the sheet in its own window (and owns files itself) can turn off the title bar
/// and the File tab, whose Backstage view then never opens. Not persisted: it describes the
/// host, not a user preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chrome {
    /// The title bar: AutoSave, Home, Save, Undo/Redo, the file name, Comments, Share, Search and
    /// the theme switch.
    pub title_bar: bool,
    /// The ribbon's File tab and the Backstage view it opens (also reached by keyboard and
    /// commands such as `ui.backstage`).
    pub file_tab: bool,
}

impl Default for Chrome {
    fn default() -> Self {
        Chrome { title_bar: true, file_tab: true }
    }
}
