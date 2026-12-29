//! Messages with a value in the middle ("There is no macro called 'Tidy'."). A catalog looks a text
//! up whole and can't hold these, so a language keeps them under the engine's own `format!` text,
//! `There is no macro called '{name}'.`, which is matched against the message and filled in again.

use std::cell::Cell;

use super::Language;

type Table = &'static [(&'static str, &'static str)];

/// A language's messages: the English with its placeholders, and the translation that cites them.
#[derive(Clone, Copy)]
pub(super) struct Messages {
    /// Whole messages.
    pub(super) whole: Table,
    /// Pieces of messages, looked up (with the whole ones) for a `{name*}` in a translation.
    pub(super) pieces: Table,
    /// What a macro would write over ("B2:B9 on Sheet1; 2 objects"), for a `{name@}`.
    pub(super) cells: Table,
}

/// How deep messages are looked for inside messages.
const DEPTH: u8 = 6;
/// The longest message looked at: each frame that shows one words it again.
const MAX_LEN: usize = 4096;
/// How many texts are looked up in the tables for one message. What is still to be worded after that stays in
/// English: a long message of nothing but short sentences took a third of a second.
const MAX_LOOKS: u32 = 1000;
/// How many sentences (or commas) in a row are tried as one message.
const MAX_BREAKS: usize = 12;

/// Where a text stands, which decides the tables it is looked up in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Message,
    Piece,
    Cells,
}

impl Place {
    /// What separates two texts here, and how much of it belongs to the first one.
    fn breaks(self) -> &'static [(&'static str, usize)] {
        match self {
            Place::Message => &[(". ", 1), ("? ", 1), ("\n\n", 0)],
            Place::Piece => &[(". ", 1), ("? ", 1), (", ", 0)],
            Place::Cells => &[("; ", 0)],
        }
    }
}

impl Messages {
    /// `message` in `language`, or `None` when nothing in it is known.
    pub(super) fn word(&self, language: Language, message: &str) -> Option<String> {
        if message.len() > MAX_LEN {
            return None;
        }
        Wording { messages: *self, language, looks: Cell::new(0) }.row(message, Place::Message, DEPTH)
    }
}

/// One message being worded.
struct Wording {
    messages: Messages,
    language: Language,
    /// How many texts were looked up in the tables.
    looks: Cell<u32>,
}

impl Wording {
    /// One text, or several in a row ("… can't run. Nothing was changed."): the ones that are known
    /// are worded and the others stay.
    fn row(&self, text: &str, place: Place, depth: u8) -> Option<String> {
        if depth == 0 || self.looks.get() > MAX_LOOKS {
            return None;
        }
        if let Some(worded) = self.one(text, place, depth) {
            return Some(worded);
        }
        let mut breaks: Vec<(usize, usize)> =
            place.breaks().iter().flat_map(|(mark, kept)| text.match_indices(mark).map(move |(at, _)| (at + kept, at + mark.len()))).collect();
        breaks.sort_unstable();
        let first = breaks.iter().take(MAX_BREAKS).find_map(|&(end, next)| Some((self.one(text.get(..end)?, place, depth)?, end, next)));
        if let Some((worded, end, next)) = first {
            let rest = text.get(next..)?;
            let rest = self.row(rest, place, depth).unwrap_or_else(|| rest.to_owned());
            return Some(format!("{worded}{}{rest}", text.get(end..next)?));
        }
        let (_, next) = *breaks.first()?;
        let rest = self.row(text.get(next..)?, place, depth)?;
        Some(format!("{}{rest}", text.get(..next)?))
    }

    fn one(&self, text: &str, place: Place, depth: u8) -> Option<String> {
        let depth = depth.checked_sub(1)?;
        self.looks.set(self.looks.get().saturating_add(1));
        if self.looks.get() > MAX_LOOKS {
            return None;
        }
        let look = |table: Table, apart: &str| {
            table.iter().find_map(|(english, local)| {
                let values = captures(english, text)?;
                // A value that holds what separates two texts is two of them, taken for one.
                let one = |(name, value): &(String, &str)| !cites(local, name) || !(value.contains(apart) || value.contains('\n'));
                if values.iter().all(one) { self.fill(local, &values, depth) } else { None }
            })
        };
        let worded = match place {
            Place::Message => look(self.messages.whole, ". "),
            Place::Piece => look(self.messages.whole, ". ").or_else(|| look(self.messages.pieces, ", ")),
            Place::Cells => look(self.messages.cells, "; "),
        };
        // What a macro writes over names sheets, which the catalog must not translate.
        if worded.is_some() || place == Place::Cells {
            return worded;
        }
        self.language.known(text).map(str::to_owned)
    }

    /// `local` with each placeholder replaced by what the message has there.
    fn fill(&self, local: &str, values: &[(String, &str)], depth: u8) -> Option<String> {
        let mut out = String::new();
        let mut rest = local;
        while let Some((before, after)) = rest.split_once('{') {
            let (cited, next) = after.split_once('}')?;
            let name = cited.trim_end_matches(['*', '@']);
            let (_, value) = values.iter().find(|(known, _)| known == name)?;
            out.push_str(before);
            let place = match cited.chars().next_back() {
                Some('*') => Some(Place::Piece),
                Some('@') => Some(Place::Cells),
                _ => None,
            };
            let worded = place.and_then(|place| self.row(value, place, depth));
            out.push_str(worded.as_deref().unwrap_or(value));
            rest = next;
        }
        out.push_str(rest);
        Some(out)
    }
}

/// Whether `local` puts the value `name` as it is, without a mark.
fn cites(local: &str, name: &str) -> bool {
    local.contains(&format!("{{{name}}}"))
}

/// What `text` has in the place of each placeholder of `english`, or `None` when it isn't that
/// message. A placeholder without a name goes by its number among those.
fn captures<'t>(english: &str, text: &'t str) -> Option<Vec<(String, &'t str)>> {
    let Some((start, mut pattern)) = english.split_once('{') else { return (english == text).then(Vec::new) };
    let mut rest = text.strip_prefix(start)?;
    let mut values = Vec::new();
    let mut unnamed = 0;
    loop {
        let (name, after) = pattern.split_once('}')?;
        let (literal, next) = after.split_once('{').map_or((after, None), |(literal, next)| (literal, Some(next)));
        let at = if next.is_some() { rest.find(literal)? } else { rest.strip_suffix(literal)?.len() };
        let name = if name.is_empty() {
            unnamed += 1;
            (unnamed - 1).to_string()
        } else {
            name.to_owned()
        };
        values.push((name, rest.get(..at)?));
        let Some(next) = next else { return Some(values) };
        rest = rest.get(at + literal.len()..)?;
        pattern = next;
    }
}

#[cfg(test)]
mod tests {
    use localsheets_engine::Session;
    use serde_json::json;

    use super::*;

    fn portuguese(message: &str) -> String {
        Language::PtBr.tr_error(message)
    }

    /// The error of a command of the engine, as the app gets it.
    fn refused(s: &mut Session, id: &str, params: serde_json::Value) -> String {
        match s.execute(id, params) {
            Ok(done) => panic!("{id} ran: {done}"),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn a_message_keeps_its_values() {
        assert_eq!(portuguese("There is no macro called 'Tidy'."), "Não há macro chamada 'Tidy'.");
        assert_eq!(
            portuguese("command `edit.undo` is not available right now: nothing to undo"),
            "O comando não está disponível agora: não há nada para desfazer"
        );
        assert_eq!(portuguese("invalid parameters for `file.printPreview`: there are only 3 pages"), "há só 3 páginas");
        assert_eq!(portuguese("Ctrl+Shift+S is Save As. Choose another letter."), "Ctrl+Shift+S é Salvar como. Escolha outra letra.");
        assert_eq!(
            portuguese("SUMIF has too few arguments. Use SUMIF(range, criteria, [sum_range])"),
            "SUMIF tem argumentos de menos. Use SUMIF(range, criteria, [sum_range])"
        );
    }

    /// The names people give are theirs, even when the catalog has the word or they look like a placeholder.
    #[test]
    fn a_name_is_never_translated_nor_filled_in() {
        for name in ["Table", "Save As", "{name}", "{kept*}"] {
            assert_eq!(portuguese(&format!("There is no macro called '{name}'.")), format!("Não há macro chamada '{name}'."));
        }
        assert_eq!(portuguese("It deleted the cells of Table."), "Ela excluiu as células de Table.");
    }

    #[test]
    fn messages_in_a_row_are_worded_one_by_one() {
        assert_eq!(
            portuguese(
                "Macro 'Put' stopped. Step 2.1 (cell.set): It would write over data (B1 on Sheet1; the sheet Old; 2 objects); \
                 the check before the run stopped at step 1 (file.exportCsv writes a file) and couldn't see this. \
                 The workbook was put back; the file step 1 (file.exportCsv) wrote stays."
            ),
            "A macro 'Put' parou. Etapa 2.1 (cell.set): Ela gravaria sobre dados (B1 em Sheet1; a planilha Old; 2 objetos); \
             a verificação antes da execução parou na etapa 1 (file.exportCsv grava um arquivo) e não viu isso. \
             A pasta de trabalho voltou ao que era; o arquivo gravado na etapa 1 (file.exportCsv) permanece."
        );
        assert_eq!(
            portuguese(
                "Macro 'M' can't run on these inputs. Data needs exactly 2 columns; A1:C9 has 3. Rate must be a single cell; B1:B2 is 2 cells."
            ),
            "A macro 'M' não pode ser executada com estas entradas. Data precisa de exatamente 2 colunas; A1:C9 tem 3. \
             Rate deve ser uma única célula; B1:B2 tem 2 células."
        );
        assert_eq!(
            portuguese("Data column 2 (Price) must hold numbers; B2 holds text, B3 holds an error."),
            "A coluna 2 (Price) de Data deve conter números; B2 contém texto, B3 contém um erro."
        );
        // What the import skipped, one paragraph each.
        assert_eq!(
            portuguese("A.csv: 3 cells outside the 1,048,576 × 16,384 grid were dropped\n\n2 additional import warnings."),
            "A.csv: 3 células fora da grade de 1.048.576 × 16.384 foram descartadas\n\nMais 2 avisos de importação."
        );
        // What no one worded stays, beside what is.
        assert_eq!(portuguese("Something new. Nothing was changed."), "Something new. Nada foi alterado.");
    }

    /// The dearest messages there can be, for the time and the looks they take.
    fn dearest() -> Vec<(&'static str, String)> {
        let cut = |mut text: String| {
            while text.len() > MAX_LEN {
                text.pop();
            }
            text
        };
        vec![
            ("sentences nobody knows", cut("ab. ".repeat(2000))),
            ("one letter each", cut("a. ".repeat(2000))),
            ("pieces of a formula error", cut(format!("There's a problem with this formula: {}", "a, ".repeat(2000)))),
            ("sentences that are known", cut("Macro 'a' stopped. Nothing was changed. ".repeat(200))),
            ("one in the other", cut("Macro 'a' stopped: Step 1 (b): We can't open 'c': ".repeat(200))),
            (
                "one in the other, with pieces",
                cut(format!("{}{}", "Macro 'a' stopped: Step 1 (b): We can't open 'c': ".repeat(3), "a, b? c. ".repeat(600))),
            ),
            ("paragraphs", cut("a\n\n".repeat(2000))),
        ]
    }

    /// One of them may be on the screen, and is worded in the frame that shows it first.
    #[test]
    fn no_message_takes_long_to_word() {
        for (name, message) in dearest() {
            let wording = Wording { messages: Language::PtBr.messages().unwrap(), language: Language::PtBr, looks: Cell::new(0) };
            let shown = wording.row(&message, Place::Message, DEPTH);
            assert!(wording.looks.get() <= MAX_LOOKS + 1 + MAX_BREAKS as u32, "{name}: {} looks", wording.looks.get());
            assert!(shown.is_none_or(|text| !text.is_empty()), "{name}");
        }
        // Far longer than what a macro says, and worded to the end.
        let long = "Something new. Nothing was changed. ".repeat(30);
        assert_eq!(portuguese(long.trim_end()), "Something new. Nada foi alterado. ".repeat(30).trim_end());
    }

    #[test]
    fn an_unknown_message_and_the_other_languages_are_left_alone() {
        for message in ["", "Something new.", "Printer Office: permission denied", "A tray on the printer is open"] {
            assert_eq!(portuguese(message), message);
        }
        for language in Language::ALL.iter().copied().filter(|language| *language != Language::PtBr) {
            let message = "There is no macro called 'Tidy'.";
            assert_eq!(language.tr_error(message), message, "{language:?}");
        }
    }

    /// Errors as the engine writes them today: these fall when their text changes there.
    #[test]
    fn what_the_engine_refuses_is_in_portuguese() {
        let mut s = Session::new();
        s.new_workbook();
        for (id, params, shown) in [
            ("macro.run", json!({"name": "Tidy"}), "Não há macro chamada 'Tidy'."),
            ("edit.undo", json!({}), "O comando não está disponível agora: não há nada para desfazer"),
            ("cell.set", json!({"cell": "A1", "input": "=1+"}), "Há um problema com esta fórmula: não se esperava o fim da fórmula"),
            ("cell.set", json!({"cell": "A1", "input": "=ABS()"}), "ABS tem argumentos de menos. Use ABS("),
        ] {
            let message = refused(&mut s, id, params);
            let worded = portuguese(&message);
            assert!(worded.starts_with(shown), "{id}: {message:?} => {worded:?}");
        }
    }

    /// Every translation cites only what its English has, and every English is found by its own text.
    #[test]
    fn every_message_is_found_and_filled_in() {
        let messages = Language::PtBr.messages().expect("Portuguese has them");
        let cited = |text: &str| -> Vec<String> {
            text.split('{').skip(1).filter_map(|rest| Some(rest.split_once('}')?.0.trim_end_matches(['*', '@']).to_owned())).collect()
        };
        for (english, local) in messages.whole.iter().chain(messages.pieces).chain(messages.cells) {
            let literals = english.split('{').enumerate().map(|(i, part)| if i == 0 { part } else { part.split_once('}').unwrap_or_default().1 });
            let sample = literals.collect::<Vec<_>>().join("7");
            let values = captures(english, &sample).unwrap_or_else(|| panic!("{english:?} doesn't fit {sample:?}"));
            for name in cited(local) {
                assert!(values.iter().any(|(known, _)| *known == name), "{local:?} cites {name:?}, which {english:?} doesn't have");
            }
        }
        for (english, _) in messages.whole {
            assert!(english.contains('{'), "{english:?} has no value: it belongs in the catalog");
        }
    }
}
