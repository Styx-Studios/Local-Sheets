//! The optional parts of a generated sheet that say what the user asked for beyond the data: which
//! currency a money column is in, the colours of the header and of a column, and the dates written
//! as ISO text. Each one is a closed vocabulary checked here, so a model can neither smuggle a
//! format string into the sheet nor fail silently: an unknown value is an error that names it.

use serde_json::Value;

/// The currencies a column may name, by ISO 4217 code, with the symbol the accounting format
/// shows. A symbol from this list is accepted in place of its code.
const CURRENCIES: &[(&str, &str)] = &[
    ("BRL", "R$"),
    ("USD", "$"),
    ("EUR", "€"),
    ("GBP", "£"),
    ("JPY", "¥"),
    ("CNY", "CN¥"),
    ("MXN", "MX$"),
    ("ARS", "AR$"),
    ("CLP", "CLP$"),
    ("COP", "COL$"),
    ("PEN", "S/"),
    ("UYU", "$U"),
    ("CAD", "CA$"),
    ("AUD", "A$"),
    ("CHF", "CHF"),
    ("INR", "₹"),
];

/// The colour names a weak model writes instead of `#RRGGBB`, each as a light shade: a colour asked
/// for a header or a column is a fill, and the text over it has to stay readable.
const COLOURS: &[(&str, &str)] = &[
    ("blue", "#DDEBF7"),
    ("lightblue", "#DDEBF7"),
    ("green", "#E2EFDA"),
    ("lightgreen", "#E2EFDA"),
    ("yellow", "#FFF2CC"),
    ("lightyellow", "#FFF2CC"),
    ("orange", "#FCE4D6"),
    ("red", "#F8CBAD"),
    ("pink", "#FADADD"),
    ("purple", "#E4DFEC"),
    ("gray", "#EDEDED"),
    ("grey", "#EDEDED"),
    ("white", "#FFFFFF"),
];

/// The accounting symbol for a column's `currency` (an ISO code, any case, or a listed symbol).
pub fn currency(value: &Value) -> Result<&'static str, String> {
    let Some(text) = value.as_str() else { return Err(format!("the currency {value} is not text")) };
    let wanted = text.trim();
    CURRENCIES
        .iter()
        .find(|(code, symbol)| code.eq_ignore_ascii_case(wanted) || *symbol == wanted)
        .map(|(_, symbol)| *symbol)
        .ok_or_else(|| format!("the currency \"{wanted}\" is not an ISO code the sheet knows (such as BRL, USD or EUR)"))
}

/// A colour as `#RRGGBB` in capitals, from `#rrggbb` or a basic colour name.
pub fn colour(value: &Value) -> Result<String, String> {
    let Some(text) = value.as_str() else { return Err(format!("the colour {value} is not text")) };
    let wanted = text.trim();
    if let Some(hex) = wanted.strip_prefix('#')
        && hex.len() == 6
        && hex.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Ok(format!("#{}", hex.to_ascii_uppercase()));
    }
    let name: String = wanted.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    COLOURS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, hex)| (*hex).to_string())
        .ok_or_else(|| format!("the colour \"{wanted}\" is not #RRGGBB"))
}

/// A date written as ISO text: `YYYY-MM-DD`, or `YYYY-MM` when `month_only` (the first of the
/// month). `None` for anything else, including a date the calendar does not have.
pub fn iso_date(text: &str, month_only: bool) -> Option<(i32, u32, u32)> {
    let mut parts = text.trim().split('-');
    let year = parts.next().filter(|part| part.len() == 4)?.parse::<i32>().ok()?;
    let month = parts.next().filter(|part| part.len() == 2)?.parse::<u32>().ok()?;
    let day = match parts.next() {
        Some(part) if part.len() == 2 => part.parse::<u32>().ok()?,
        None if month_only => 1,
        _ => return None,
    };
    if parts.next().is_some() || !(1900..=9999).contains(&year) || !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some((year, month, day))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn currencies_are_codes_or_their_symbols() {
        assert_eq!(currency(&json!("BRL")), Ok("R$"));
        assert_eq!(currency(&json!(" usd ")), Ok("$"));
        assert_eq!(currency(&json!("R$")), Ok("R$"));
        assert!(currency(&json!("reais")).is_err());
        assert!(currency(&json!(1)).is_err());
    }

    #[test]
    fn colours_are_hex_or_a_basic_name() {
        assert_eq!(colour(&json!("#a1b2c3")), Ok("#A1B2C3".to_string()));
        assert_eq!(colour(&json!("Light Green")), Ok("#E2EFDA".to_string()));
        assert!(colour(&json!("#abc")).is_err());
        assert!(colour(&json!("#GGGGGG")).is_err());
        assert!(colour(&json!("azul")).is_err());
    }

    #[test]
    fn only_real_iso_dates_are_dates() {
        assert_eq!(iso_date("2024-02-29", false), Some((2024, 2, 29)));
        assert_eq!(iso_date("2025-02-29", false), None, "not a leap year");
        assert_eq!(iso_date("2026-04-31", false), None);
        assert_eq!(iso_date("2026-04", false), None, "a date column needs the day");
        assert_eq!(iso_date("2026-04", true), Some((2026, 4, 1)));
        assert_eq!(iso_date("2026-04-15", true), Some((2026, 4, 15)));
        assert_eq!(iso_date("15/04/2026", false), None);
        assert_eq!(iso_date("2026-4-5", false), None);
        assert_eq!(iso_date("2026-04-15-1", false), None);
    }
}
