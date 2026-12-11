//! Which of the prompt languages a piece of user text is written in.
//!
//! The content a model generates has to come back in the language the user wrote the request in,
//! not in the interface's: a Portuguese topic typed in the English interface is a Portuguese sheet.
//! Small models do not follow "answer in the user's language" reliably when the whole prompt around
//! the topic is in another language, so the app picks the language itself and sends the whole
//! prompt in it.
//!
//! The guess is deliberately conservative: function words and a few spellings that only one of the
//! languages has. A text that gives no clear signal (one word, a name, a tie) is `None`, and the
//! caller falls back to the interface language.
//!
//! Local Mindmap carries the same detector (its `crates/ai/src/lang.rs`); the shared `local-ai`
//! crate is where both copies would go.

/// Function words that are common in one language and rare in the other two. Words shared by two of
/// them (`de`, `para`, `que`, `como`) count for both, which is why a margin is required.
const EN_WORDS: &[&str] = &[
    "the", "of", "and", "to", "a", "an", "in", "for", "on", "with", "about", "is", "are", "how", "what", "my", "your", "this", "that", "from", "by",
    "or", "at", "be", "it", "its", "into", "our", "their", "which", "why", "when", "who", "will", "should", "can", "make", "create",
];
const PT_WORDS: &[&str] = &[
    "de", "da", "do", "das", "dos", "para", "uma", "um", "com", "não", "que", "em", "no", "na", "nos", "nas", "os", "as", "é", "e", "ou", "sobre",
    "como", "por", "mais", "ao", "à", "aos", "seu", "sua", "meu", "minha", "isso", "este", "esta", "são", "também", "quando", "está", "pelo", "pela",
    "você", "faça", "crie", "quero", "minhas", "meus",
];
const ES_WORDS: &[&str] = &[
    "de", "del", "la", "el", "los", "las", "para", "una", "un", "con", "no", "que", "en", "y", "o", "sobre", "como", "por", "más", "al", "es", "su",
    "mi", "este", "esta", "son", "también", "cuando", "está", "pero", "muy", "lo", "se", "usted", "haz", "crea", "quiero", "mis",
];

/// The prompt language (`en`, `pt-br`, `es`, `ja`) `text` is written in, or `None` when the text does
/// not say clearly enough.
pub fn detect(text: &str) -> Option<&'static str> {
    // Kana is only Japanese; Han alone could be Chinese, which has no prompts.
    if text.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}')) {
        return Some("ja");
    }
    let lower = text.to_lowercase();
    let mut scores = [("en", 0u32), ("pt-br", 0), ("es", 0)];
    for word in lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()) {
        for (slot, words) in [(0, EN_WORDS), (1, PT_WORDS), (2, ES_WORDS)] {
            if words.contains(&word) {
                scores[slot].1 += 1;
            }
        }
        // Spellings only one of the languages has weigh more than a function word.
        if word.contains(['ã', 'õ', 'ç']) || word.ends_with("ções") || word.ends_with("ção") {
            scores[1].1 += 2;
        }
        if word.contains('ñ') || word.ends_with("ción") || word.ends_with("ciones") {
            scores[2].1 += 2;
        }
    }
    if lower.contains(['¿', '¡']) {
        scores[2].1 += 2;
    }
    scores.sort_by_key(|&(_, score)| std::cmp::Reverse(score));
    let [(best, top), (_, second), _] = scores;
    (top > 0 && top > second).then_some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portuguese_spanish_and_english_requests_are_told_apart() {
        assert_eq!(detect("Estudar para uma prova de biologia celular: organelas, membrana, divisão celular"), Some("pt-br"));
        assert_eq!(detect("Controle de gastos da casa com data, categoria e valor em reais"), Some("pt-br"));
        assert_eq!(detect("Plan de marketing para una tienda de ropa en la ciudad"), Some("es"));
        assert_eq!(detect("¿Cómo organizar el presupuesto familiar?"), Some("es"));
        assert_eq!(detect("How to prepare for a job interview in the tech industry"), Some("en"));
        assert_eq!(detect("細胞生物学のまとめ"), Some("ja"));
    }

    /// No signal, or a tie, is `None`: the interface language decides, not a coin toss.
    #[test]
    fn a_text_without_a_clear_signal_is_not_guessed() {
        for text in ["", "Sepse", "Marketing digital", "COVID-19", "Plan de estudio", "细胞生物学"] {
            assert_eq!(detect(text), None, "{text}");
        }
    }
}
