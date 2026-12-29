//! The engine's commands as the interface names them, and the search that finds one by its name.
//!
//! The engine keeps every label in English and the id is what a macro, the CLI and MCP save: only
//! what is drawn goes through the catalog, under the English label. The ribbon looks up the same
//! keys, so a command has one name in the ribbon, the menus, the command search and the macro step
//! editor.

use crate::i18n::Language;

/// The name of command `id` in `language`, or the id when it isn't a command.
pub(crate) fn label(language: Language, id: &str) -> String {
    localsheets_engine::find_command(id).map_or(id, |command| language.tr(command.label)).to_owned()
}

/// Where a command is, in `language`: `Home › Editing › Fill`.
pub(crate) fn menu_path(language: Language, menu: &[&str]) -> String {
    menu.iter().map(|name| language.tr(menu_key(name))).collect::<Vec<_>>().join(" › ")
}

/// The catalog key of a tab or group: its English, but for a word that means something else in the
/// rest of the interface (Outline is also the line around a shape).
fn menu_key(name: &str) -> &str {
    if name == "Outline" { "Data|Outline" } else { name }
}

/// What someone typed to find a command.
pub(crate) struct Query {
    folded: String,
    language: Language,
}

impl Query {
    pub(crate) fn new(text: &str, language: Language) -> Self {
        Self { folded: fold(text.trim()), language }
    }

    /// Whether the text is part of the command's name in the interface language, of its English
    /// name (what tutorials use) or of its id. An empty text finds every command.
    pub(crate) fn finds(&self, id: &str, english: &str) -> bool {
        [self.language.tr(english), english, id].into_iter().any(|name| fold(name).contains(&self.folded))
    }
}

/// `text` in lower case and without the accents of Latin letters: "paineis" is found in "Painéis".
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        // Combining marks, of text whose accents are characters of their own.
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'à'..='å' => 'a',
            'ç' => 'c',
            'è'..='ë' => 'e',
            'ì'..='ï' => 'i',
            'ñ' => 'n',
            'ò'..='ö' => 'o',
            'ù'..='ü' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use localsheets_engine::command_specs;

    /// Commands whose Portuguese name is the English one: words Portuguese took as they are, the
    /// name of the tool (Solver) and a number.
    const SAME_IN_PORTUGUESE: [&str; 7] = ["100%", "Link", "Macros", "Normal", "Solver…", "Subtotal", "Zoom"];

    /// Tabs and groups that read the same in Portuguese, for the same reason.
    const SAME_MENU_IN_PORTUGUESE: [&str; 4] = ["Layout", "Links", "Macros", "Zoom"];

    fn found(text: &str, language: Language) -> Vec<&'static str> {
        let query = Query::new(text, language);
        command_specs().iter().filter(|c| query.finds(c.id, c.label)).map(|c| c.id).collect()
    }

    #[test]
    fn every_command_has_a_portuguese_name_and_place() {
        for command in command_specs() {
            let name = label(Language::PtBr, command.id);
            assert_eq!(name == command.label, SAME_IN_PORTUGUESE.contains(&command.label), "{}: {:?} => {name:?}", command.id, command.label);
            assert!(!name.contains(['\n', '|']), "{}: {name:?} is not a one-line name", command.id);
            for part in command.menu {
                let shown = menu_path(Language::PtBr, &[*part]);
                assert_eq!(shown == *part, SAME_MENU_IN_PORTUGUESE.contains(part), "{}: {part:?} => {shown:?}", command.id);
            }
        }
    }

    #[test]
    fn a_command_is_found_by_its_portuguese_name_with_or_without_accents_and_by_the_english_one() {
        for (text, id) in [
            ("mesclar", "home.mergeCenter"),
            ("merge", "home.mergeCenter"),
            ("congelar paineis", "view.freezePanes"),
            ("Congelar Painéis", "view.freezePanes"),
            ("congelar paine\u{301}is", "view.freezePanes"),
            ("freeze panes", "view.freezePanes"),
            ("view.freezepanes", "view.freezePanes"),
            ("  formatacao condicional ", "home.conditionalFormat"),
        ] {
            assert!(found(text, Language::PtBr).contains(&id), "{text:?} doesn't find {id}");
        }
        assert!(found("mesclar", Language::En).is_empty(), "Portuguese is searched only in the Portuguese interface");
        assert_eq!(found("", Language::PtBr).len(), command_specs().len());
    }

    /// The ribbon breaks a long name in two lines and drops or adds the "…" under keys of their
    /// own: those must not name the command differently. Nor the menus and groups that hold the
    /// commands (What-If Analysis), and the buttons that open a dialog of the app and run no
    /// command (Agent Control), which the catalogs' two-line labels bring.
    #[test]
    fn a_command_has_one_portuguese_name_however_the_ribbon_writes_it() {
        let words = |text: &str| text.replace('\n', " ").replace('…', "").to_lowercase();
        let places = command_specs().iter().flat_map(|command| command.menu.iter().copied().chain([command.label])).map(str::to_owned);
        let buttons: Vec<String> = crate::i18n::two_line_labels().map(|label| label.replace('\n', " ")).collect();
        for button in ["What-If Analysis", "Agent Control"] {
            assert!(buttons.iter().any(|label| label == button), "{button} is no longer looked at");
        }
        for english in places.chain(buttons) {
            // A button whose name is written in two lines alone has nothing to differ from.
            if Language::PtBr.tr(&english) == english {
                continue;
            }
            let name = words(Language::PtBr.tr(&english));
            let bare = english.trim_end_matches('…');
            let broken = bare.match_indices(' ').map(|(at, _)| format!("{}\n{}", &bare[..at], &bare[at + 1..]));
            for form in broken.chain([bare.to_owned()]) {
                for key in [form.clone(), format!("{form}…")] {
                    let shown = Language::PtBr.tr(&key);
                    // "Change…" is the macro step editor's button, not the spelling command, and
                    // "Fill…" the colour inside a shape, not the menu that copies cells.
                    if shown != key && !["Change…", "Fill…"].contains(&key.as_str()) {
                        assert_eq!(words(shown), name, "{key:?} and {english:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn where_a_command_is_reads_in_the_interface_language() {
        assert_eq!(menu_path(Language::PtBr, &["Data", "Outline"]), "Dados › Estrutura de Tópicos");
        assert_eq!(menu_path(Language::En, &["Data", "Outline"]), "Data › Outline");
        assert_eq!(label(Language::PtBr, "no.such"), "no.such");
    }
}
