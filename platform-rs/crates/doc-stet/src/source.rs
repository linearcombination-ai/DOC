//! The source reader's logic: the STET word list as `doc-wordread` read it (cells and paragraph styles) to `WordEntryDto[]` (`stet/domain/parser.py:88-213`).
//!
//! What the Python parser does with a row, reproduced: the word(s) and Strong's number from the first cell (its first two lines), the definition from the paragraphs
//! of the second cell (a `- ` line for a `List Paragraph`, a plain line otherwise, a blank line where the style changes), the references from the third cell **unless
//! the fourth cell is marked up**, and the fourth cell either as the bold list or as `<r>`/`<v>` blocks. The two shapes of the fourth cell never mix in one row, and
//! no state is shared between rows (every row is parsed from its own cells).
//!
//! Anything Python drops without a word is a [`Finding`]: a reference or verse part it cannot parse, a book name that resolves to no book, a marked-up cell with no
//! block or with text outside the blocks (the reader's findings), a row whose cells are not 3 or 4, structure the Word reader did not recognise.

use std::collections::BTreeSet;

use doc_wordread::{Column4, Row, SourceTable};

use crate::compat::Compat;
use crate::model::{Finding, Severity, WordEntryDto};
use crate::pytext::py_strip;
use crate::refs::{parse_ref, RefContext};

/// The style `List Paragraph` is the one Python reads as a bullet. With [`Compat::bullet_styles`] a style whose name contains "Bullet" is too.
pub fn is_bullet_style(style: &str, compat: &Compat) -> bool {
    style == "List Paragraph" || (compat.bullet_styles && style.to_lowercase().contains("bullet"))
}

/// The bullet glyphs an author types at the start of a list line (not hyphens or dashes: those are text as often as markers).
const TYPED_BULLETS: [char; 10] = ['\u{2022}', '\u{00B7}', '\u{25CF}', '\u{25CB}', '\u{25E6}', '\u{25AA}', '\u{25A0}', '\u{2023}', '\u{2219}', '\u{2043}'];

/// A list item's text without the bullets typed at its start (any number, with the white space around them), stripped as Python strips.
pub fn strip_typed_bullet(text: &str) -> &str {
    let mut rest = py_strip(text);
    while let Some(after) = rest.strip_prefix(TYPED_BULLETS) {
        rest = py_strip(after);
    }
    rest
}

/// The definition builder of column 2 (markdown source): `definition += ...` over the cell's paragraphs.
pub fn build_definition(row: &Row, compat: &Compat) -> String {
    let mut definition = String::new();
    let mut previous = String::new();
    for p in &row.definition {
        let style = p.style.clone().unwrap_or_default();
        let bullet = is_bullet_style(&style, compat);
        // with `bullet_styles` on the paragraph is a list item, so a bullet its author typed at the start (the Gujarati file's "•") is dropped: one marker, not two
        let text = if bullet && compat.bullet_styles { strip_typed_bullet(&p.text) } else { py_strip(&p.text) };
        if previous != style && !previous.is_empty() {
            definition.push('\n');
        }
        if !text.is_empty() {
            if bullet {
                definition.push_str(&format!("- {text}\n"));
            } else {
                definition.push_str(&format!("{text}\n"));
            }
        }
        previous = style;
    }
    definition
}

/// The first line and the second line of column 1 (`(.*)(\n)?(.*)?` with `re.match`: `.` stops at a newline).
fn first_two_lines(text: &str) -> (&str, &str) {
    let (first, rest) = match text.split_once('\n') {
        Some((a, b)) => (a, b),
        None => return (text, ""),
    };
    let second = rest.split('\n').next().unwrap_or("");
    (first, second)
}

/// The output of the reader.
pub struct ReadResult {
    pub dtos: Vec<WordEntryDto>,
    /// DOC's `list(set(pairs))`, sorted here so the order is deterministic: the `(code, name)` of every reference whose book name was found.
    pub lang0_book_codes_and_names: Vec<(String, String)>,
    pub findings: Vec<Finding>,
}

/// How many rows of each shape of the fourth cell, for the findings and the report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShapeCounts {
    pub bold_list: usize,
    pub marked: usize,
    pub absent: usize,
}

/// S7: a row of which every cell is blank (white space only, as Python strips it) has no word, no definition, no reference and no bold list: nothing in it can be lost.
pub fn row_is_empty(row: &Row) -> bool {
    row.cells.iter().all(|c| py_strip(c).is_empty())
}

/// S7: a probable header row. The rule is narrow: the **first row of a table**, with a first cell that has text, of which **no reference** was read (no reference in the third
/// cell, no marked-up block in the fourth), no bold list, and no digit in the third or fourth cell (a cell with digits may be a reference that could not be read: that row is an
/// entry with a warning of its own, not a header). The real Bulgarian file's first row is `Terms` / `Definition` / `References`.
pub fn is_header_row(row_index: usize, row: &Row, dto: &WordEntryDto) -> bool {
    let first_has_text = row.cells.first().is_some_and(|c| !py_strip(c).is_empty());
    let digits_in_reference_cells = row.cells.iter().skip(2).any(|c| c.chars().any(|ch| ch.is_ascii_digit()));
    row_index == 0 && first_has_text && dto.passage_ref_dtos.is_empty() && dto.bolded_phrases.is_empty() && !digits_in_reference_cells
}

/// `get_word_entry_dtos` over a [`SourceTable`].
pub fn read_source(table: &SourceTable, ctx: &RefContext, compat: &Compat) -> ReadResult {
    let mut dtos = Vec::new();
    let mut findings = Vec::new();
    let mut accumulated: BTreeSet<(String, String)> = BTreeSet::new();
    let mut counts = ShapeCounts::default();
    for (ti, t) in table.tables.iter().enumerate() {
        for (row_index, row) in t.rows.iter().enumerate() {
            let at = format!("table {}, row {}", ti + 1, row_index + 1);
            let mut dto = WordEntryDto::default();
            let cell0 = row.cells.first().map(String::as_str).unwrap_or("");
            let (words, strongs) = first_two_lines(cell0);
            dto.words = words.split(',').map(|w| py_strip(w).to_string()).collect();
            dto.strongs_numbers = py_strip(strongs).to_string();
            dto.definition = build_definition(row, compat);
            // the third cell is ignored for a row whose fourth is marked up (captain, verified in tpi): never both in one row
            if !row.column3_ignored() {
                let col3 = row.cells.get(2).map(String::as_str).unwrap_or("");
                for line in col3.split('\n') {
                    let line = py_strip(line);
                    if line.is_empty() {
                        continue;
                    }
                    if let Some(p) = parse_ref(line, ctx, None, compat, &at, &mut findings) {
                        if let Some(res) = p.resolved {
                            accumulated.insert(res);
                        }
                        dto.passage_ref_dtos.push(p.dto);
                    }
                }
            }
            match row.column4() {
                Column4::Absent => counts.absent += 1,
                Column4::BoldList { phrases } => {
                    counts.bold_list += 1;
                    dto.bolded_phrases = phrases;
                }
                Column4::Marked { blocks } => {
                    counts.marked += 1;
                    for b in blocks {
                        if let Some(p) = parse_ref(&b.reference, ctx, Some(&b.verse_markup), compat, &at, &mut findings) {
                            if let Some(res) = p.resolved {
                                accumulated.insert(res);
                            }
                            dto.passage_ref_dtos.push(p.dto);
                        }
                    }
                }
            }
            if compat.skip_suspect_rows {
                // S7: a completely empty row is not an entry (skipped, said); a probable header row is an entry all the same (kept, a warning names it): nothing is lost without a word
                if row_is_empty(row) {
                    findings.push(Finding::new("source_row_empty", Severity::Info, format!("{at}: the row is completely empty (no word, no definition, no reference): it is skipped, no entry is made of it")).at(at.clone()));
                    continue;
                }
                if is_header_row(row_index, row, &dto) {
                    let first = py_strip(cell0);
                    findings.push(Finding::new("source_header_row", Severity::Warning, format!("{at}: looks like a header row (the first row of a table, a first cell {first:?} and no passage reference in its reference cells): it is kept as an entry, as before; if it is a header, take it out of the source file")).at(at.clone()));
                    dtos.push(dto);
                    continue;
                }
            }
            if dto.words.iter().all(String::is_empty) || (row_index == 0 && dto.passage_ref_dtos.is_empty() && dto.bolded_phrases.is_empty()) {
                findings.push(Finding::new("source_row_suspect", Severity::Info, format!("{at}: {:?} has no reference; DOC makes an entry of it all the same (as built)", dto.words)).at(at.clone()));
            }
            dtos.push(dto);
        }
    }
    findings.push(Finding::new(
        "column4_shapes",
        Severity::Info,
        format!("fourth column: {} rows with a bold list, {} with marked-up passages (their third column is ignored), {} with none", counts.bold_list, counts.marked, counts.absent),
    ));
    ReadResult { dtos, lang0_book_codes_and_names: accumulated.into_iter().collect(), findings }
}

/// The findings of the Word reader (`doc-wordread`), as STET findings, and the policy findings about the definition styles.
///
/// `definition_style_read_as_plain` is the reader's statement that Python makes a bullet of `List Paragraph` only; with [`Compat::bullet_styles`] the styles
/// containing "Bullet" are bullets, so the core says what it did with each style instead: [`style_findings`].
pub fn reader_findings(table: &SourceTable, reader: &[doc_wordread::Finding], compat: &Compat, lang: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    for f in reader {
        if f.code == "definition_style_read_as_plain" || f.code == "column4_shapes" {
            continue; // the core's own findings below say it per flag value
        }
        let severity = match f.severity {
            doc_wordread::Severity::Info => Severity::Info,
            doc_wordread::Severity::Warning => Severity::Warning,
        };
        let mut g = Finding::new(&f.code, severity, f.message.clone()).for_lang(lang);
        g.location = f.location.clone();
        out.push(g);
    }
    out.extend(style_findings(table, compat, lang));
    out
}

/// How many paragraphs of each definition style are read as list items and how many as plain lines, under the flag value in force. Only styles that are not
/// plain `Normal` text are reported.
pub fn style_findings(table: &SourceTable, compat: &Compat, lang: &str) -> Vec<Finding> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for t in &table.tables {
        for row in &t.rows {
            for p in &row.definition {
                if !py_strip(&p.text).is_empty() {
                    *counts.entry(p.style.clone().unwrap_or_default()).or_insert(0) += 1;
                }
            }
        }
    }
    let mut out = Vec::new();
    for (style, n) in counts {
        let bullet = is_bullet_style(&style, compat);
        let named_bullet = style.to_lowercase().contains("bullet");
        if bullet && style != "List Paragraph" {
            out.push(Finding::new("definition_style_read_as_bullet", Severity::Info, format!("{n} definition paragraphs in the style `{style}` are list items (bullet_styles is on; Python reads them as plain lines)")).for_lang(lang));
        } else if !bullet && named_bullet {
            out.push(Finding::new("definition_style_read_as_plain", Severity::Info, format!("{n} definition paragraphs in the style `{style}` are read as plain lines, as Python does: only `List Paragraph` is a list item (the flag bullet_styles reads them as bullets)")).for_lang(lang));
        } else if !bullet && !matches!(style.as_str(), "Normal" | "") {
            out.push(Finding::new("definition_style_read_as_plain", Severity::Info, format!("{n} definition paragraphs in the style `{style}` are read as plain lines (only `List Paragraph` is a list item)")).for_lang(lang));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_leading_bullet_is_stripped_whatever_it_is_followed_by() {
        assert_eq!(strip_typed_bullet("• ઈસુએ ઈશ્વર"), "ઈસુએ ઈશ્વર");
        assert_eq!(strip_typed_bullet("  •\u{a0}text "), "text");
        assert_eq!(strip_typed_bullet("• • twice"), "twice");
        assert_eq!(strip_typed_bullet("plain"), "plain");
        assert_eq!(strip_typed_bullet("text • inside stays"), "text • inside stays");
        assert_eq!(strip_typed_bullet("- a hyphen is text"), "- a hyphen is text");
        assert_eq!(strip_typed_bullet("•"), "");
    }
}
