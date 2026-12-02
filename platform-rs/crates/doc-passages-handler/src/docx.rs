//! The Passages document: a [`PassagesDocJob`] mapped to a `doc_wordtable::Document` and written. Pure: no I/O, no clock (the footer text is in the job).
//!
//! The look is the one DOC's Python Passages output has today (python-docx's default template, `passages/domain/document_generator.py:generate_docx`): A4 with
//! 54 pt margins, a borderless fixed-layout table, one empty paragraph at the top of every cell, then the reference line (character style
//! `AvailableReference`, or `UnavailableReference`: italic, light grey) and the passage's paragraphs, each with `keepLines` and all but the last with `keepNext`;
//! a row the planner says may not split gets `cantSplit`, one it says must start a page gets `pageBreakBefore` on the first paragraph of every cell; the header
//! is a grey `Passages: lang0/lang1` line under a blank one, the footer a centred page number and the right-aligned "Generated on" time in grey.

use doc_passages::{JobCell, JobParagraph, JobRow, PassagesDocJob, Run};
use doc_wordtable::{
    CharStyle, Cell, Document, Fonts, Inline, Page, Paragraph, Row, RunProps, Table, TabKind, TabStop, WordTableError,
};

const EMU_PER_TWIP: f64 = 635.0;
/// `Pt(54)` margins, `Mm(210)` by `Mm(297)`: python-docx writes them in twips, rounded.
const A4_WIDTH: i64 = 7_560_000;
const A4_HEIGHT: i64 = 10_692_000;
const MARGIN: i64 = 685_800;
const HEADER_FOOTER_DISTANCE: u32 = 720;
const GREY: &str = "A9A9A9";
const UNAVAILABLE_GREY: &str = "C8C8C8";
/// python-docx's default template: the theme's minor font (`minorHAnsi`) is Cambria; the 11 pt body size.
const BODY_FONT: &str = "Cambria";

pub const AVAILABLE: &str = "AvailableReference";
pub const UNAVAILABLE: &str = "UnavailableReference";

/// python-docx's `Length.twips`: EMU to whole twips, rounded half to even.
fn twips(emu: i64) -> u32 {
    u32::try_from(((emu as f64) / EMU_PER_TWIP).round_ties_even() as i64).unwrap_or(0)
}

fn run_props(f: impl FnOnce(&mut RunProps)) -> RunProps {
    let mut p = RunProps::default();
    f(&mut p);
    p
}

fn grey() -> RunProps {
    run_props(|p| p.color = Some(GREY.to_string()))
}

/// The runs of one cell paragraph. A verse number is a superscript run (as `html4docx` writes the verse marker); the text before a marker ends in a space so
/// the number does not stick to the word before it, as the spaces in DOC's HTML make it; the bridge note is italic.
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
                out.push(Inline::Text(t.clone(), run_props(|p| p.superscript = true)));
            }
            Run::Text(t) => out.push(Inline::Text(t.clone(), RunProps::default())),
            Run::Note(t) => out.push(Inline::Text(t.clone(), run_props(|p| p.italic = true))),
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

/// The document of a job.
pub fn passages_document(job: &PassagesDocJob) -> Document {
    let page = Page { width: twips(A4_WIDTH), height: twips(A4_HEIGHT), top: twips(MARGIN), right: twips(MARGIN), bottom: twips(MARGIN), left: twips(MARGIN), header: HEADER_FOOTER_DISTANCE, footer: HEADER_FOOTER_DISTANCE };
    let widths: Vec<u32> = job.column_widths.iter().map(|&w| twips(w)).collect();
    // python-docx: the usable width in twips, the tab stops at half of it and at all of it
    let usable = twips(A4_WIDTH - 2 * MARGIN);
    let header = vec![
        Paragraph { style: Some("Header".into()), ..Paragraph::default() },
        Paragraph { style: Some("Header".into()), inlines: vec![Inline::Text(job.header_text.clone(), grey())], ..Paragraph::default() },
    ];
    let footer = vec![Paragraph {
        style: Some("Footer".into()),
        tabs: vec![TabStop { kind: TabKind::Center, pos: usable / 2 }, TabStop { kind: TabKind::Right, pos: usable }],
        inlines: vec![
            Inline::Tab(RunProps::default()),
            Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: grey() },
            Inline::Tab(RunProps::default()),
            Inline::Text(job.footer_text.clone(), run_props(|p| {
                p.color = Some(GREY.to_string());
                p.size_half_points = Some(20);
            })),
        ],
        ..Paragraph::default()
    }];
    Document {
        title: "Passages".into(),
        page,
        fonts: Fonts { body: BODY_FONT.into(), size_half_points: 22 },
        header_size_half_points: 24,
        char_styles: vec![
            CharStyle { id: AVAILABLE.into(), italic: false, color: None },
            CharStyle { id: UNAVAILABLE.into(), italic: true, color: Some(UNAVAILABLE_GREY.into()) },
        ],
        header,
        footer,
        table: Table { grid: widths.clone(), rows: job.rows.iter().map(|r| row(r, &widths)).collect() },
    }
}

/// The docx of a job.
pub fn passages_docx(job: &PassagesDocJob) -> Result<Vec<u8>, WordTableError> {
    doc_wordtable::write(&passages_document(job))
}
