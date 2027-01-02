use std::collections::hash_map::RandomState;
use std::hash::BuildHasher as _;
use std::path::{Path, PathBuf};

use super::{Json, SheetApp, i18n, json};
use crate::{ClipboardBusy, CopyError};

impl SheetApp {
    /// Copy or cut the selected cells to the system clipboard. Engine-only commands keep
    /// their existing internal clipboard behavior and do not write to the host clipboard.
    ///
    /// While another program has that open, the copy is kept for Local Sheets alone, and the person is told.
    pub fn copy_to_clipboard(&mut self, ctx: &egui::Context, command: &str) {
        // Only ask the engine for HTML when the host can publish it.
        let result = match self.run_command(command, json!({"html": self.services.copy_html.is_some()})) {
            Ok(result) => result,
            Err(e) => return self.alert(e),
        };
        let Some(text) = result.get("text").and_then(Json::as_str) else { return };
        let cut = command == "edit.cut";
        self.clipboard_count_at_copy = None;
        self.copy_mark = None;
        self.copy_went = CopyWent::Out;
        self.copy_used = cut;
        self.cut_text = cut.then(|| text.replace("\r\n", "\n"));
        let mut busy = false;
        if let Some(html) = result.get("html").and_then(Json::as_str)
            && let Some(copy_html) = &mut self.services.copy_html
        {
            let mark = new_copy_mark();
            match copy_html(&format!("{mark}{html}"), text) {
                Ok(()) => {
                    self.clipboard_count_at_copy = self.clipboard_count();
                    self.copy_mark = Some(mark);
                    return;
                }
                Err(CopyError::Busy) => busy = true,
                Err(CopyError::Other(error)) => log::warn!("HTML clipboard unavailable; copying plain text: {error}"),
            }
        }
        // egui writes after the frame, and says nothing when it can't: whether the clipboard is busy is asked now, and the
        // count tells later whether anything went.
        let count = self.clipboard_count();
        if busy || self.system_clipboard_text().is_err() {
            self.keep_copy_here();
            // Inserting a row ends the copy, and Esc does: the older text does not come back then.
            self.copy_used = true;
            return self.alert(CLIPBOARD_BUSY.into());
        }
        self.copy_went = CopyWent::ByEgui;
        // The same, when egui could not write it: the count is still that of before.
        self.copy_used = true;
        self.clipboard_count_at_copy = count;
        ctx.copy_text(text.to_string());
    }

    /// Notes that the last copy is not on the system clipboard, and what there is there: it is older than the copy, which
    /// Paste and Enter use until that changes.
    pub(super) fn keep_copy_here(&mut self) {
        self.copy_went = CopyWent::Kept;
        self.copy_used = self.session.clipboard.as_ref().is_some_and(|copy| copy.cut);
        self.copy_mark = None;
        self.cut_text = None;
        self.clipboard_count_at_copy = self.clipboard_count();
        // The count is read without opening the clipboard, and is enough: the text is left unread.
        self.clipboard_text_at_copy = if self.clipboard_count_at_copy.is_some() { Err(ClipboardBusy) } else { self.system_clipboard_text() };
    }

    /// Whether nothing was put on the system clipboard since Local Sheets's last copy, by the count alone: that can be
    /// told while another program has it open. `false` when there is no count.
    fn unchanged_since_copy(&self) -> bool {
        self.clipboard_count_at_copy.is_some() && self.clipboard_count_at_copy == self.clipboard_count()
    }

    /// Whether the system clipboard, which has `text`, still has what was there before a copy that did not go to it.
    fn clipboard_is_older(&mut self, text: Option<&str>) -> bool {
        if self.clipboard_count_at_copy.is_some() {
            return self.copy_went != CopyWent::Out && self.unchanged_since_copy();
        }
        if self.copy_went != CopyWent::Kept || self.services.paste_text.is_none() {
            return false;
        }
        if let Ok(before) = &self.clipboard_text_at_copy {
            return before.as_deref() == text;
        }
        // It could not be read at the copy. The first text seen passes for that one, and another is a newer copy.
        self.clipboard_text_at_copy = Ok(text.map(str::to_string));
        true
    }

    /// What a paste gives while nothing was copied after the cells: the cells, or "Nothing to paste." once that copy has
    /// been used. Whether it gave either: without them, the paste takes what the system clipboard has.
    fn paste_the_last_copy(&mut self) -> bool {
        let last = self.session.clipboard.is_some() || self.copy_used;
        if last {
            self.run_or_alert("edit.paste", json!({}));
        }
        last
    }

    /// Paste text that came from the system clipboard (Cmd/Ctrl+V, or the ribbon and menu Paste),
    /// with the clipboard's HTML flavour when the host can read it.
    ///
    /// Excel pastes a cut once: after Local Sheets's cut has been pasted, the system clipboard text
    /// that came with it is not pasted again over the moved block; Local Sheets's own (empty)
    /// clipboard is pasted instead, which reports "Nothing to paste.". Other text means the
    /// clipboard has moved on, so the cut's text is forgotten and pastes normally later. The same text
    /// copied in another program is other text too, where the system's count tells.
    ///
    /// The text that was there before a copy that could not go to the clipboard is not pasted in its place.
    pub fn paste_external(&mut self, text: String) {
        if self.clipboard_is_older(Some(&text.replace("\r\n", "\n"))) && self.paste_the_last_copy() {
            return;
        }
        let Ok(changed) = self.clipboard_changed_since_copy() else { return self.alert(CLIPBOARD_BUSY.into()) };
        if changed == Some(true) {
            self.cut_text = None;
            // The engine takes the text of its own copy for that copy, and would move the cells that were cut.
            self.session.clipboard.take_if(|copy| Self::same_clipboard_text(Some(&text), Some(&copy.text)));
        }
        if Self::same_clipboard_text(Some(&text), self.cut_text.as_deref()) {
            if self.session.clipboard.is_none() {
                return self.run_or_alert("edit.paste", json!({}));
            }
        } else {
            self.cut_text = None;
        }
        let html = self.services.paste_html.as_mut().and_then(|read| read().ok().flatten());
        let params = match html {
            Some(html) => json!({"text": text, "html": html}),
            None => json!({"text": text}),
        };
        self.run_or_alert("edit.paste", params);
    }

    /// Ribbon and menu Paste, and Cmd/Ctrl+V when nothing on the clipboard came as an event: paste the
    /// text on the system clipboard, else the picture there, else the picture files copied there.
    ///
    /// The cells copied in Local Sheets are pasted only while that copy is the last one made ([`Self::copy_is_current`]).
    pub fn paste_from_clipboard(&mut self) {
        if self.unchanged_since_copy() && self.paste_the_last_copy() {
            return;
        }
        let Ok(text) = self.system_clipboard_text() else { return self.alert(CLIPBOARD_BUSY.into()) };
        let Ok(current) = self.copy_is_current(text.as_deref()) else { return self.alert(CLIPBOARD_BUSY.into()) };
        match text {
            Some(text) if !current => return self.paste_external(text),
            Some(_) => return self.run_or_alert("edit.paste", json!({})),
            None => {}
        }
        if let Some(image) = self.services.paste_image.as_mut().and_then(|read| read()) {
            return self.paste_picture(image);
        }
        let files = self.services.paste_files.as_mut().map(|read| read()).unwrap_or_default();
        if !files.is_empty() {
            self.paste_files(&files);
        } else if current {
            self.run_or_alert("edit.paste", json!({}));
        } else {
            self.alert(NOTHING_TO_PASTE.into());
        }
    }

    /// Before a paste that only the cells copied in Local Sheets can give, with its `params`: an error when something
    /// else was copied after them. Paste Values alone has an answer then, which is that other text: whether it was
    /// pasted here. Without any cells copied, the command itself says so.
    pub(super) fn pastes_another_copy(&mut self, params: &Json) -> Result<bool, String> {
        if self.session.clipboard.is_some() && self.unchanged_since_copy() {
            return Ok(false);
        }
        let text = self.system_clipboard_text().map_err(|ClipboardBusy| CLIPBOARD_BUSY)?;
        if self.copy_is_current(text.as_deref()).map_err(|ClipboardBusy| CLIPBOARD_BUSY)? {
            return Ok(false);
        }
        if let Some(text) = text.filter(|_| only_values(params)) {
            self.paste_external(text);
            return Ok(true);
        }
        if self.session.clipboard.is_some() { Err(COPIED_SINCE.into()) } else { Ok(false) }
    }

    /// Enter with copied cells marked on the sheet: pastes them, and either way ends the copy. Whether it did:
    /// cells that something copied since has replaced are not pasted, and that Enter is a plain one. While the
    /// clipboard is busy that can't be known: Enter says so and the copy stays, for another Enter.
    pub(crate) fn enter_pastes_the_copy(&mut self) -> bool {
        if self.session.clipboard.is_none() {
            return false;
        }
        let current =
            if self.unchanged_since_copy() { Ok(true) } else { self.system_clipboard_text().and_then(|text| self.copy_is_current(text.as_deref())) };
        let Ok(current) = current else {
            self.alert(CLIPBOARD_BUSY.into());
            return true;
        };
        if current {
            self.run_or_alert("edit.paste", json!({}));
            self.grid.ensure_visible = true;
            self.copy_used |= self.copy_went != CopyWent::Out;
        } else {
            self.cut_text = None;
        }
        self.session.clipboard = None;
        current
    }

    /// The copy there is, by its number.
    pub(super) fn copy_made(&self) -> Option<u64> {
        self.session.clipboard.as_ref().map(|copy| copy.serial)
    }

    /// Whether cells were copied after `before`, which [`Self::copy_made`] gave.
    pub(super) fn copied_since(&self, before: Option<u64>) -> bool {
        self.copy_made().is_some_and(|now| before != Some(now))
    }

    pub(super) fn clipboard_count(&self) -> Option<u32> {
        self.services.clipboard_count.as_ref().and_then(|count| count())
    }

    /// Whether something else was put on the system clipboard after Local Sheets's last copy. `None` when no count
    /// tells. A new count with the copy's mark still there is the same copy, written again by another program.
    fn clipboard_changed_since_copy(&mut self) -> Result<Option<bool>, ClipboardBusy> {
        if self.copy_went == CopyWent::ByEgui {
            return Ok(None);
        }
        let (Some(at_copy), Some(now)) = (self.clipboard_count_at_copy, self.clipboard_count()) else { return Ok(None) };
        if at_copy == now {
            return Ok(Some(false));
        }
        let (Some(mark), Some(read)) = (&self.copy_mark, &mut self.services.paste_html) else { return Ok(Some(true)) };
        let ours = read()?.is_some_and(|html| html.contains(mark.as_str()));
        if ours {
            self.clipboard_count_at_copy = Some(now);
        }
        Ok(Some(!ours))
    }

    /// Whether the cells copied in Local Sheets are still what was copied last, now that the system clipboard has
    /// `text`. The system's count of its changes tells, where there is one. Else the text does: a copy that went
    /// there is the last while its text is there, and one that didn't (a script's) while what was there before it is.
    /// Without a clipboard to read (the web) there is nothing else to paste.
    fn copy_is_current(&mut self, text: Option<&str>) -> Result<bool, ClipboardBusy> {
        if self.session.clipboard.is_none() || self.services.paste_text.is_none() {
            return Ok(self.session.clipboard.is_some());
        }
        if self.clipboard_is_older(text) {
            return Ok(true);
        }
        if let Some(changed) = self.clipboard_changed_since_copy()? {
            return Ok(!changed);
        }
        if self.copy_went == CopyWent::Kept {
            return Ok(false);
        }
        Ok(Self::same_clipboard_text(text, self.session.clipboard.as_ref().map(|copy| copy.text.as_str())))
    }

    /// Paste files copied in a file manager: the pictures among them, as floating pictures. The first goes
    /// to the active cell and each of the others one cell further down and right, or it would hide the one
    /// before. All of them are read before the first goes in, so one that can't be pasted leaves the sheet as it was.
    fn paste_files(&mut self, files: &[PathBuf]) {
        let named: Vec<&PathBuf> = files.iter().filter(|path| is_picture_file(path)).collect();
        if named.is_empty() {
            return self.alert(NOTHING_TO_PASTE.into());
        }
        let language = self.ui.language;
        let pictures: Vec<PictureFile> = match named.iter().take(MAX_PICTURE_FILES).map(|path| picture_file(path, language)).collect() {
            Ok(pictures) => pictures,
            Err(e) => return self.alert(e),
        };
        let first = self.session.active().map(|d| d.selection.active).unwrap_or_default();
        for (step, PictureFile { name, mime, data }) in (0i64..).zip(pictures) {
            let at = first.offset_clamped(step, step).a1();
            let base64 = localsheets_engine::io::base64_encode(&data);
            let inserted = self.run("insert.picture", json!({"base64": base64, "mime": mime, "alt": name, "at": at}));
            if !self.told(inserted) {
                return;
            }
        }
        let others = files.len().saturating_sub(named.len());
        let over = named.len().saturating_sub(MAX_PICTURE_FILES);
        let mut left_out = Vec::new();
        if others > 0 {
            left_out.push(language.tr("Files left out because they are not PNG or JPEG pictures: {count}.").replace("{count}", &others.to_string()));
        }
        if over > 0 {
            let text = language.tr("Pictures left out because one paste takes at most {most}: {count}.");
            left_out.push(text.replace("{most}", &MAX_PICTURE_FILES.to_string()).replace("{count}", &over.to_string()));
        }
        if !left_out.is_empty() {
            self.alert(left_out.join("\n"));
        }
    }

    /// Paste a picture from the system clipboard (a screenshot, an image copied in a browser) as
    /// a floating picture whose top-left corner is the active cell, as Excel does.
    pub fn paste_picture(&mut self, image: image::RgbaImage) {
        match encode_png(&image) {
            Ok(png) => self.run_or_alert("insert.picture", json!({"base64": localsheets_engine::io::base64_encode(&png), "mime": "image/png"})),
            Err(e) => self.alert(e),
        }
    }

    /// Cmd/Ctrl+V with a picture and no text on the clipboard (egui's `Event::PasteImage`).
    pub fn paste_color_image(&mut self, image: &egui::ColorImage) {
        if self.unchanged_since_copy() && self.paste_the_last_copy() {
            return;
        }
        let [w, h] = image.size;
        // A side too large for u32 is too large to paste; check before copying the pixels.
        let (w, h) = (u32::try_from(w).unwrap_or(u32::MAX), u32::try_from(h).unwrap_or(u32::MAX));
        if let Err(e) = check_picture_size(w, h) {
            return self.alert(e);
        }
        let rgba = image.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
        match image::RgbaImage::from_raw(w, h, rgba) {
            Some(image) => self.paste_picture(image),
            None => self.alert("The picture on the clipboard can't be read.".into()),
        }
    }

    /// The system clipboard's plain text, with the line endings of egui's `Event::Paste` text.
    /// `None` when it holds no text or the host can't read it.
    pub(super) fn system_clipboard_text(&mut self) -> Result<Option<String>, ClipboardBusy> {
        let Some(read) = &mut self.services.paste_text else { return Ok(None) };
        Ok(read()?.filter(|t| !t.is_empty()).map(|t| t.replace("\r\n", "\n")))
    }

    /// Whether two clipboard texts are the same copy: trailing line breaks don't count, as in the
    /// engine's `edit.paste`, and CRLF matches LF (egui's `Event::Paste` text may keep the host's).
    fn same_clipboard_text(a: Option<&str>, b: Option<&str>) -> bool {
        fn chars(t: &str) -> impl Iterator<Item = char> + '_ {
            t.trim_end_matches(['\r', '\n']).chars().filter(|c| *c != '\r')
        }
        match (a, b) {
            (Some(a), Some(b)) => chars(a).eq(chars(b)),
            _ => false,
        }
    }
}

/// A comment for the HTML of one copy, like that of no other, in this process or another: a remote desktop shares the
/// clipboard of two computers. It is random, and says nothing of the person, the computer or the file.
fn new_copy_mark() -> String {
    let random = || RandomState::new().hash_one(0u8);
    format!("<!--localsheets-copy:{:016x}{:016x}-->", random(), random())
}

/// Whether Paste Special's `params` ask for the values and nothing more, which a text can give too.
fn only_values(params: &Json) -> bool {
    let off = |key: &str| params.get(key).and_then(Json::as_bool) != Some(true);
    let operation = params.get("operation").and_then(Json::as_str).unwrap_or("none");
    params.get("what").and_then(Json::as_str) == Some("values") && operation == "none" && ["skipBlanks", "transpose", "link"].into_iter().all(off)
}

/// Where Local Sheets's last copy is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyWent {
    /// On the system clipboard. When that holds another text, or none, something else was copied since, or it was
    /// emptied: the copy is an old one, and neither Paste nor Enter uses it.
    Out,
    /// Given to egui as plain text, which doesn't say whether it went.
    ByEgui,
    /// Here alone: a script's, or one that found the clipboard busy. What the system clipboard has is older.
    Kept,
}

/// What a paste of copied cells says when they are not the last copy any more.
const COPIED_SINCE: &str = "Something else was copied after the cells. Copy the cells again to paste them this way.";

/// The engine's words for a paste that finds nothing.
const NOTHING_TO_PASTE: &str = "Nothing to paste.";

/// What Paste and Enter say while another program has the clipboard open.
const CLIPBOARD_BUSY: &str = "Another program is using the clipboard. Try again.";

/// Most picture files one paste inserts.
const MAX_PICTURE_FILES: usize = 20;

/// Whether `path` is named as the pictures that Insert › Pictures takes.
fn is_picture_file(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ["png", "jpg", "jpeg"].iter().any(|picture| ext.eq_ignore_ascii_case(picture)))
}

/// Largest picture file pasted, which is what `insert.picture` takes.
const MAX_PICTURE_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// A picture file as it was read.
struct PictureFile {
    name: String,
    /// The type of its bytes: the name can lie.
    mime: &'static str,
    data: Vec<u8>,
}

/// Reads the picture at `path`, after its size. An error names it, in `language`: it can be one of many.
fn picture_file(path: &Path, language: i18n::Language) -> Result<PictureFile, String> {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let refused = |text: &str| language.tr(text).replace("{name}", &name);
    let unreadable = || refused("The picture {name} can't be read. Nothing was pasted.");
    let size = std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file).ok_or_else(unreadable)?.len();
    if size > MAX_PICTURE_FILE_BYTES {
        return Err(refused("The picture {name} is larger than 64 MB. Nothing was pasted."));
    }
    let data = localsheets_engine::io::read_file(&path.to_string_lossy()).map_err(|_| unreadable())?;
    let mime = match image::guess_format(&data) {
        Ok(image::ImageFormat::Png) => "image/png",
        Ok(image::ImageFormat::Jpeg) => "image/jpeg",
        _ => return Err(unreadable()),
    };
    Ok(PictureFile { name, mime, data })
}

/// Largest clipboard picture pasted, per side and in total (an 8K screenshot fits).
const MAX_PICTURE_SIDE: u32 = 16_384;
const MAX_PICTURE_PIXELS: u64 = 64 * 1024 * 1024;

/// Refuse empty clipboard pictures and sizes that would exhaust memory.
fn check_picture_size(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err("The picture on the clipboard is empty.".into());
    }
    if w > MAX_PICTURE_SIDE || h > MAX_PICTURE_SIDE || u64::from(w) * u64::from(h) > MAX_PICTURE_PIXELS {
        return Err("The picture on the clipboard is too large to paste.".into());
    }
    Ok(())
}

/// PNG bytes of a clipboard picture, refusing sizes that would exhaust memory.
fn encode_png(image: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let (w, h) = image.dimensions();
    check_picture_size(w, h)?;
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("The picture on the clipboard can't be pasted: {e}"))?;
    Ok(png)
}
