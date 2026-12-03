//! The chat's answer as cells: a Markdown pipe table, or tab- or comma-separated lines, read into a
//! grid the sheet can take. Pure text work, no engine: [`crate::ai`] writes the grid in one undo
//! step.
//!
//! A cell keeps what it is: a plain number becomes a number, `=...` a formula (the engine validates
//! it before it is entered), anything else stays the text it was. A table's header row and a cell
//! wrapped in `**...**` are bold.

/// One cell of the answer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
    Empty,
    Number(f64),
    Formula(String),
    Text(String),
}

/// A cell and whether it is bold.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PasteCell {
    pub item: Item,
    pub bold: bool,
}

/// The answer as rows of cells. Rows may be ragged; a missing cell is empty.
pub(crate) type Grid = Vec<Vec<PasteCell>>;

/// Reads the answer: its first pipe table, else its tab- or comma-separated lines, else the whole
/// answer as one cell (a sentence or a paragraph stays one piece of text).
pub(crate) fn parse(answer: &str) -> Grid {
    let lines: Vec<&str> = answer.lines().filter(|line| !line.trim_start().starts_with("```")).collect();
    if let Some(grid) = pipe_table(&lines) {
        return grid;
    }
    let rows: Vec<&str> = lines.iter().copied().filter(|line| !line.trim().is_empty()).collect();
    if rows.iter().any(|line| line.contains('\t')) {
        return rows.iter().map(|line| line.split('\t').map(|cell| read_cell(cell, false)).collect()).collect();
    }
    if let Some(grid) = csv(&rows) {
        return grid;
    }
    let text = answer.trim();
    if rows.len() == 1 {
        return vec![vec![read_cell(text, false)]];
    }
    vec![vec![PasteCell { item: Item::Text(text.to_string()), bold: false }]]
}

/// The first block of lines that start with `|`. Rows above the `|---|` line are the header (bold);
/// a block without one is a table only with two rows or more.
fn pipe_table(lines: &[&str]) -> Option<Grid> {
    let first = lines.iter().position(|line| line.trim_start().starts_with('|'))?;
    let block: Vec<&str> = lines[first..].iter().map(|line| line.trim()).take_while(|line| line.starts_with('|')).collect();
    let separator = block.iter().position(|line| is_separator(line));
    if separator.is_none() && block.len() < 2 {
        return None;
    }
    let grid = block
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != separator)
        .map(|(index, line)| {
            let header = separator.is_some_and(|sep| index < sep);
            split_pipes(line).into_iter().map(|cell| read_cell(&cell, header)).collect()
        })
        .collect();
    Some(grid)
}

/// `|---|:--:|` and friends.
fn is_separator(line: &str) -> bool {
    let cells = split_pipes(line);
    !cells.is_empty()
        && cells.iter().all(|cell| {
            let cell = cell.trim();
            !cell.is_empty() && cell.contains('-') && cell.chars().all(|c| matches!(c, '-' | ':'))
        })
}

/// The cells of a pipe row, with `\|` kept as a literal bar.
fn split_pipes(line: &str) -> Vec<String> {
    let inner = line.trim().strip_prefix('|').unwrap_or(line.trim());
    let inner = inner.strip_suffix('|').filter(|rest| !rest.ends_with('\\')).unwrap_or(inner);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cell)),
            _ => cell.push(c),
        }
    }
    cells.push(cell);
    cells
}

/// Comma-separated lines: two lines or more, every one with the same number of fields (quotes
/// honoured), so a paragraph with a comma in it is not mistaken for data.
fn csv(rows: &[&str]) -> Option<Grid> {
    if rows.len() < 2 {
        return None;
    }
    let split: Vec<Vec<String>> = rows.iter().map(|line| split_csv(line)).collect();
    let width = split.first()?.len();
    if width < 2 || split.iter().any(|fields| fields.len() != width) {
        return None;
    }
    Some(split.into_iter().map(|fields| fields.iter().map(|cell| read_cell(cell, false)).collect()).collect())
}

fn split_csv(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(std::mem::take(&mut field)),
            _ => field.push(c),
        }
    }
    fields.push(field);
    fields
}

/// One cell's text: Markdown emphasis and code marks come off, and what is left is typed.
fn read_cell(raw: &str, header: bool) -> PasteCell {
    let mut text = raw.trim();
    let mut bold = header;
    for marks in ["**", "__"] {
        if let Some(inner) = text.strip_prefix(marks).and_then(|rest| rest.strip_suffix(marks))
            && !inner.is_empty()
        {
            text = inner.trim();
            bold = true;
        }
    }
    if let Some(inner) = text.strip_prefix('`').and_then(|rest| rest.strip_suffix('`')) {
        text = inner.trim();
    }
    let clean = text.replace("**", "");
    let text = clean.trim();
    let item = if text.is_empty() {
        Item::Empty
    } else if text.starts_with('=') && text.len() > 1 {
        Item::Formula(text.to_string())
    } else if let Some(number) = number(text) {
        Item::Number(number)
    } else {
        Item::Text(text.to_string())
    };
    PasteCell { item, bold }
}

/// A plain number: digits with an optional sign and decimal point, commas as thousands
/// separators only in groups of three, or a percentage. Anything else (a date, a code with leading
/// zeros, a currency) stays text, so nothing the user wrote is reinterpreted.
fn number(text: &str) -> Option<f64> {
    let (body, scale) = match text.strip_suffix('%') {
        Some(body) => (body.trim_end(), 0.01),
        None => (text, 1.0),
    };
    let digits = body.strip_prefix('-').unwrap_or(body);
    let integer = digits.split('.').next().unwrap_or(digits);
    let leading_zero = integer.len() > 1 && integer.starts_with('0');
    if digits.is_empty() || leading_zero || !digits.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') {
        return None;
    }
    if integer.contains(',') {
        let groups: Vec<&str> = integer.split(',').collect();
        let first_ok = groups.first().is_some_and(|g| (1..=3).contains(&g.len()));
        if !first_ok || groups.iter().skip(1).any(|g| g.len() != 3) {
            return None;
        }
    }
    if digits.split('.').count() > 2 || digits.split('.').nth(1).is_some_and(|fraction| fraction.contains(',')) {
        return None;
    }
    body.replace(',', "").parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(grid: &Grid) -> Vec<Vec<Item>> {
        grid.iter().map(|row| row.iter().map(|cell| cell.item.clone()).collect()).collect()
    }

    #[test]
    fn a_pipe_table_with_prose_around_it_becomes_typed_cells() {
        let answer = "Here it is:\n\n| **Item** | Cost |\n|:--|--:|\n| Rent | 1,200 |\n| **Total** | =SUM(B2:B2) |\n\nDone.";
        let grid = parse(answer);
        assert_eq!(
            items(&grid),
            vec![
                vec![Item::Text("Item".into()), Item::Text("Cost".into())],
                vec![Item::Text("Rent".into()), Item::Number(1200.0)],
                vec![Item::Text("Total".into()), Item::Formula("=SUM(B2:B2)".into())],
            ]
        );
        assert!(grid[0].iter().all(|cell| cell.bold), "the header row is bold");
        assert!(grid[2][0].bold && !grid[2][1].bold && !grid[1][0].bold);
    }

    #[test]
    fn tab_and_comma_separated_lines_are_tables_too() {
        assert_eq!(
            items(&parse("a\t1\nb\t2.5")),
            vec![vec![Item::Text("a".into()), Item::Number(1.0)], vec![Item::Text("b".into()), Item::Number(2.5)]]
        );
        assert_eq!(
            items(&parse("name,qty\n\"Lee, A\",3")),
            vec![vec![Item::Text("name".into()), Item::Text("qty".into())], vec![Item::Text("Lee, A".into()), Item::Number(3.0)]]
        );
    }

    #[test]
    fn prose_stays_one_cell_of_text() {
        let answer = "The total is 42.\nIt grew, slowly, over the year.";
        assert_eq!(items(&parse(answer)), vec![vec![Item::Text(answer.into())]]);
        assert_eq!(items(&parse(" 42 ")), vec![vec![Item::Number(42.0)]]);
        assert_eq!(items(&parse("=SUM(A1:A9)")), vec![vec![Item::Formula("=SUM(A1:A9)".into())]]);
    }

    #[test]
    fn only_plain_numbers_are_numbers() {
        for (text, want) in [("12", Some(12.0)), ("-3.5", Some(-3.5)), ("1,234,567.8", Some(1_234_567.8)), ("15%", Some(0.15))] {
            assert_eq!(number(text), want, "{text}");
        }
        for text in ["007", "1,23", "1.200,50", "2026-12-03", "R$ 10", "1.2.3", "abc", "-"] {
            assert_eq!(number(text), None, "{text} stays text");
        }
    }

    #[test]
    fn an_escaped_bar_stays_in_its_cell() {
        assert_eq!(items(&parse("| a \\| b | c |\n|---|---|")), vec![vec![Item::Text("a | b".into()), Item::Text("c".into())]]);
    }
}
