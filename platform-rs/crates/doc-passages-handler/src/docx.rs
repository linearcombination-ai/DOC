//! The Passages document: a [`PassagesDocJob`] mapped to a `doc_wordtable::Document` and written. Pure: no I/O, no clock (the footer text is in the job).
//!
//! **Look: DOC's** (`doc_wordtable::Look::Doc`, the styles table and page of `doc-look` that DOC's own writer reads; the captain's call after the stage 3
//! Word check): body font and size, the heading, header, footer and `VerseNumber` styles, the page (A4, 1 inch margins) and the document defaults come from
//! it. What stays Passages' own, as before: a borderless fixed-layout table (the columns share the page's usable width in the proportions of the planner's
//! widths), one empty paragraph at the top of every cell, then the reference line (character style `AvailableReference`, or `UnavailableReference`: italic,
//! light grey) and the passage's paragraphs, each with `keepLines` and all but the last with `keepNext`; a row the planner says may not split gets `cantSplit`,
//! one it says must start a page gets `pageBreakBefore` on the first paragraph of every cell; the header is a `Passages: lang0/lang1` line under a blank
//! one, the footer a centred page number and, at the right tab stop, the "Generated on" time (10 pt); header and footer carry no colour of their own (DOC's text
//! colour, as DOC's own header and footer: no grey chrome). DOC's own paragraph rules (its styles for body
//! paragraphs, its interleaving) are not applied to the table (captain's Q7): cell paragraphs are `Normal`.

use doc_passages::{JobCell, JobParagraph, JobRow, PassagesDocJob, Run};
use doc_wordtable::{CharStyle, Cell, Document, Inline, Look, Paragraph, Row, RunProps, Table, WordTableError};

const UNAVAILABLE_GREY: &str = "C8C8C8";
/// DOC's verse-number character style (`doc-look`): superscript.
const VERSE_NUMBER: &str = "VerseNumber";

pub const AVAILABLE: &str = "AvailableReference";
pub const UNAVAILABLE: &str = "UnavailableReference";

/// The column widths in twips: the planner's proportions (50/50 for two languages, the whole width for one) over the page's usable width; the last column takes
/// the rounding, so the grid is exactly as wide as the text area.
fn column_widths(job_widths: &[i64], usable: u32) -> Vec<u32> {
    let total: i64 = job_widths.iter().sum();
    let n = job_widths.len();
    if n == 0 {
        return Vec::new();
    }
    let mut out: Vec<u32> = Vec::with_capacity(n);
    let mut used = 0u32;
    for (i, &w) in job_widths.iter().enumerate() {
        let width = if i + 1 == n {
            usable.saturating_sub(used)
        } else if total > 0 {
            (((w as f64) * f64::from(usable) / (total as f64)).round_ties_even() as u32).min(usable.saturating_sub(used))
        } else {
            usable / n as u32
        };
        used += width;
        out.push(width);
    }
    out
}

fn run_props(f: impl FnOnce(&mut RunProps)) -> RunProps {
    let mut p = RunProps::default();
    f(&mut p);
    p
}

/// The runs of one cell paragraph. A verse number is a run of DOC's `VerseNumber` character style (superscript; Python's `html4docx` wrote a direct superscript); the text before a marker ends in a space so
/// the number does not stick to the word before it, as the spaces in DOC's HTML make it; the bridge note is quiet (grey, 9 pt, upright).
fn inlines(p: &JobParagraph) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    for r in &p.runs {
        match r {
            Run::Marker(t) => {
                if let Some(Inline::Text(prev, _)) = out.last_mut() {
                    if !prev.ends_with(char::is_whitespace) {
                        prev.push(' ');
                    }
                }
                out.push(Inline::Text(t.clone(), run_props(|p| p.style = Some(VERSE_NUMBER.to_string()))));
            }
            Run::Text(t) => out.push(Inline::Text(t.clone(), RunProps::default())),
            Run::Note(t) => out.push(Inline::Text(t.clone(), run_props(|p| {
                p.color = Some(doc_wordtable::BRIDGE_NOTE_COLOR.to_string());
                p.size_half_points = Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS);
            }))),
        }
    }
    out
}

/// The paragraphs of a cell with content: the cell's leading empty paragraph (python-docx's), the reference line, the passage. Kept together from the
/// reference line on; the leading empty one carries only the page break, when the row needs one.
fn content_cell(c: &JobCell, width: u32, page_break_before: bool) -> Cell {
    let style = if c.is_available { AVAILABLE } else { UNAVAILABLE };
    let mut paras = vec![Paragraph { page_break_before, ..Paragraph::default() }];
    paras.push(Paragraph { inlines: vec![Inline::Text(c.reference_text.clone(), run_props(|p| p.style = Some(style.to_string())))], ..Paragraph::default() });
    for p in &c.paragraphs {
        paras.push(Paragraph { inlines: inlines(p), ..Paragraph::default() });
    }
    let last = paras.len() - 1;
    for (i, p) in paras.iter_mut().enumerate().skip(1) {
        p.keep_lines = true;
        p.keep_next = i != last;
    }
    Cell { width, paragraphs: paras }
}

fn row(r: &JobRow, widths: &[u32]) -> Row {
    let cells = widths
        .iter()
        .enumerate()
        .map(|(i, &w)| match r.cells.get(i).and_then(Option::as_ref) {
            Some(c) => content_cell(c, w, r.plan.page_break_before),
            // a passage with no counterpart in the other language: an empty cell (one empty paragraph)
            None => Cell { width: w, paragraphs: vec![Paragraph { page_break_before: r.plan.page_break_before, ..Paragraph::default() }] },
        })
        .collect();
    Row { cells, cant_split: r.plan.cant_split }
}

/// The notice above the table for a language with no verse text: the bridge note's quiet look (9 pt, grey) in italic, one paragraph each (as the STET document's).
fn notice_paragraph(text: &str) -> Paragraph {
    Paragraph {
        inlines: vec![Inline::Text(text.to_string(), run_props(|p| {
            p.italic = true;
            p.color = Some(doc_wordtable::BRIDGE_NOTE_COLOR.to_string());
            p.size_half_points = Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS);
        }))],
        ..Paragraph::default()
    }
}

/// The document of a job.
pub fn passages_document(job: &PassagesDocJob) -> Document {
    let look = Look::Doc;
    let widths = column_widths(&job.column_widths, look.usable_width());
    let header = vec![
        Paragraph { style: Some("Header".into()), ..Paragraph::default() },
        Paragraph { style: Some("Header".into()), inlines: vec![Inline::Text(job.header_text.clone(), RunProps::default())], ..Paragraph::default() },
    ];
    // the Footer style's centre and right tab stops are half and all of the usable width (`doc-look`); the paragraph adds none, so the page number lands on the
    // centre stop and the time on the right one (stage 3 added a second pair at python-docx's positions, and the time landed on a centre stop next to the number)
    let footer = vec![Paragraph {
        style: Some("Footer".into()),
        inlines: vec![
            Inline::Tab(RunProps::default()),
            Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: RunProps::default() },
            Inline::Tab(RunProps::default()),
            Inline::Text(job.footer_text.clone(), run_props(|p| p.size_half_points = Some(20))),
        ],
        ..Paragraph::default()
    }];
    Document {
        title: job.title_text.clone().unwrap_or_else(|| doc_l10n::text("passages_title").into()),
        look,
        char_styles: vec![
            CharStyle { id: AVAILABLE.into(), italic: false, color: None },
            CharStyle { id: UNAVAILABLE.into(), italic: true, color: Some(UNAVAILABLE_GREY.into()) },
        ],
        header,
        footer,
        notices: job.verse_notices.iter().map(|n| notice_paragraph(n)).collect(),
        table: Table { grid: widths.clone(), rows: job.rows.iter().map(|r| row(r, &widths)).collect() },
    }
}

/// The docx of a job.
pub fn passages_docx(job: &PassagesDocJob) -> Result<Vec<u8>, WordTableError> {
    doc_wordtable::write(&passages_document(job))
}
