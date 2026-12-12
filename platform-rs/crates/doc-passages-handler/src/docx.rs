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

use doc_passages::{JobCell, JobParagraph, JobRow, PassagesDocJob, RtlColumn, RtlLayout, Run};
use doc_wordtable::script::{self, LabelLang};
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

// --- right to left --------------------------------------------------------------------------------------------------------------------------

/// A table column's language: whether it reads right to left (its paragraphs are `w:bidi`) and which of `ar`, `fa`, `ur` it is (its Arabic-script runs name that language).
#[derive(Clone, Copy, Debug, Default)]
struct Col {
    rtl: bool,
    lang: Option<&'static LabelLang>,
}

/// What a job's right-to-left layout means for each kind of paragraph. A job none of whose languages reads right to left has the default layout, which changes nothing:
/// the document is written byte for byte as it always was.
#[derive(Clone, Copy, Debug, Default)]
struct Layout {
    /// The language of the document's own words (header, footer), the first language's label set, when it is `ar`, `fa` or `ur`.
    label: Option<&'static LabelLang>,
    columns: [Col; 2],
}

impl Layout {
    fn of(job: &PassagesDocJob) -> Layout {
        let col = |i: usize| match job.rtl.columns.get(i) {
            Some(c) if c.rtl => Col { rtl: true, lang: script::label_language(&c.lang) },
            _ => Col::default(),
        };
        Layout { label: job.rtl.label.as_deref().and_then(script::label_language), columns: [col(0), col(1)] }
    }

    fn column(&self, i: usize) -> Col {
        self.columns.get(i).copied().unwrap_or_default()
    }

    /// A paragraph of a column's own text (the reference line, the passage, the bridge note, which is in the column's language): right to left when the column is,
    /// whatever its first letter.
    fn content(&self, col: Col, mut p: Paragraph) -> Paragraph {
        p.bidi = col.rtl;
        p.lang = col.lang;
        p
    }

    /// A header or footer paragraph: right to left in a document whose label language is, so that the style's tab stops (centre and the right margin) are read from the
    /// right and the page's two sides are mirrored.
    fn running(&self, mut p: Paragraph) -> Paragraph {
        p.lang = self.label;
        p.bidi = self.label.is_some();
        p
    }
}

/// The right-to-left layout of a document, for the shell to set on the job: `first_label_language` is the language the first language's label set resolved to (`ar`,
/// `fa-IR`, English...), and each column is `(code, rtl by the catalog)`. A language whose own label set is Arabic, Persian or Urdu reads right to left whatever the catalog
/// says. Default (and so absent from the job's JSON) when nothing is right to left.
pub fn rtl_layout(first_label_language: &str, columns: &[(&str, bool)]) -> RtlLayout {
    let label = script::label_language(first_label_language).map(|l| l.code.to_string());
    let columns: Vec<RtlColumn> = columns.iter().map(|(code, api)| RtlColumn { lang: (*code).to_string(), rtl: *api || script::label_language(code).is_some() }).collect();
    let any = label.is_some() || columns.iter().any(|c| c.rtl);
    RtlLayout { label, columns: if any { columns } else { Vec::new() } }
}

fn run_props(f: impl FnOnce(&mut RunProps)) -> RunProps {
    let mut p = RunProps::default();
    f(&mut p);
    p
}

/// The runs of one cell paragraph. A verse number is a run of DOC's `VerseNumber` character style (superscript; Python's `html4docx` wrote a direct superscript); the text before a marker ends in a space so
/// the number does not stick to the word before it, as the spaces in DOC's HTML make it; the bridge note is quiet (grey, 9 pt, upright).
///
/// In a right-to-left column (`rtl`, the condition that sets the paragraph's `w:bidi`) a verse number is also itself right to left (`w:rtl` after the style) and fenced with a
/// right-to-left mark on each side, as the Bible's Word body writes it: Word 2013 on Windows put the number on the wrong side of a Latin word that begins the verse when the run had
/// neither. A left-to-right column's number is written as before.
fn inlines(p: &JobParagraph, rtl: bool) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    for r in &p.runs {
        match r {
            Run::Marker(t) => {
                if let Some(Inline::Text(prev, _)) = out.last_mut() {
                    if !prev.ends_with(char::is_whitespace) {
                        prev.push(' ');
                    }
                }
                // the one fence of the three documents (`doc_look::verse_number`)
                let text = doc_wordtable::verse_number::fenced(t, rtl);
                let rtl = rtl && !t.trim().is_empty();
                out.push(Inline::Text(text, run_props(|p| {
                    p.style = Some(VERSE_NUMBER.to_string());
                    p.rtl = rtl;
                })));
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
fn content_cell(c: &JobCell, width: u32, page_break_before: bool, lay: &Layout, col: Col) -> Cell {
    let style = if c.is_available { AVAILABLE } else { UNAVAILABLE };
    let mut paras = vec![lay.content(col, Paragraph { page_break_before, ..Paragraph::default() })];
    paras.push(lay.content(col, Paragraph { inlines: vec![Inline::Text(c.reference_text.clone(), run_props(|p| p.style = Some(style.to_string())))], ..Paragraph::default() }));
    if let Some(note) = &c.no_text_note {
        paras.push(no_text_paragraph(note, col, lay));
    }
    for p in &c.paragraphs {
        paras.push(lay.content(col, Paragraph { inlines: inlines(p, col.rtl), ..Paragraph::default() }));
    }
    let last = paras.len() - 1;
    for (i, p) in paras.iter_mut().enumerate().skip(1) {
        p.keep_lines = true;
        p.keep_next = i != last;
    }
    Cell { width, paragraphs: paras }
}

/// The line under the reference of a passage with no text: the notice's quiet look (9 pt, grey, italic) in the column's own paragraph. When the words are in Arabic, Persian or
/// Urdu (the column's label set) the paragraph is right to left and upright (Arabic script has no italic, as for the notice above the table).
fn no_text_paragraph(text: &str, col: Col, lay: &Layout) -> Paragraph {
    let rtl_words = col.lang.is_some() && script::starts_rtl(text);
    let p = Paragraph {
        inlines: vec![Inline::Text(text.to_string(), run_props(|p| {
            p.italic = !rtl_words;
            p.color = Some(doc_wordtable::BRIDGE_NOTE_COLOR.to_string());
            p.size_half_points = Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS);
        }))],
        ..Paragraph::default()
    };
    let mut p = lay.content(col, p);
    p.bidi |= rtl_words;
    p
}

fn row(r: &JobRow, widths: &[u32], lay: &Layout) -> Row {
    let cells = widths
        .iter()
        .enumerate()
        .map(|(i, &w)| match r.cells.get(i).and_then(Option::as_ref) {
            Some(c) => content_cell(c, w, r.plan.page_break_before, lay, lay.column(i)),
            // a passage with no counterpart in the other language: an empty cell (one empty paragraph)
            None => Cell { width: w, paragraphs: vec![lay.content(lay.column(i), Paragraph { page_break_before: r.plan.page_break_before, ..Paragraph::default() })] },
        })
        .collect();
    Row { cells, cant_split: r.plan.cant_split }
}

/// The notice above the table for a language with no verse text: the bridge note's quiet look (9 pt, grey) in italic, one paragraph each (as the STET document's). The
/// notice is in the language's own label set: when that is Arabic, Persian or Urdu the paragraph is right to left and upright (Arabic script has no italic: decision of
/// the captain, the plan `doc-rs-rtl-zh-plan`).
fn notice_paragraph(text: &str, code: &str) -> Paragraph {
    let lang = script::label_language(code);
    let rtl = lang.is_some() && script::starts_rtl(text);
    Paragraph {
        bidi: rtl,
        lang,
        inlines: vec![Inline::Text(if rtl { doc_wordtable::fence_ltr_parenthesized(text) } else { text.to_string() }, run_props(|p| {
            p.italic = !rtl;
            p.color = Some(doc_wordtable::BRIDGE_NOTE_COLOR.to_string());
            p.size_half_points = Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS);
        }))],
        ..Paragraph::default()
    }
}

/// The document of a job.
pub fn passages_document(job: &PassagesDocJob) -> Document {
    let lay = Layout::of(job);
    let look = Look::Doc;
    let widths = column_widths(&job.column_widths, look.usable_width());
    let header = vec![
        lay.running(Paragraph { style: Some("Header".into()), ..Paragraph::default() }),
        lay.running(Paragraph { style: Some("Header".into()), inlines: vec![Inline::Text(if lay.label.is_some() { doc_wordtable::fence_ltr_parenthesized(&job.header_text) } else { job.header_text.clone() }, RunProps::default())], ..Paragraph::default() }),
    ];
    // the Footer style's centre and right tab stops are half and all of the usable width (`doc-look`); the paragraph adds none, so the page number lands on the
    // centre stop and the time on the right one (stage 3 added a second pair at python-docx's positions, and the time landed on a centre stop next to the number)
    let footer = vec![lay.running(Paragraph {
        style: Some("Footer".into()),
        inlines: vec![
            Inline::Tab(RunProps::default()),
            Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: RunProps::default() },
            Inline::Tab(RunProps::default()),
            Inline::Text(job.footer_text.clone(), run_props(|p| p.size_half_points = Some(20))),
        ],
        ..Paragraph::default()
    })];
    Document {
        title: job.title_text.clone().unwrap_or_else(|| doc_l10n::text("passages_title").into()),
        look,
        char_styles: vec![
            CharStyle { id: AVAILABLE.into(), italic: false, color: None },
            CharStyle { id: UNAVAILABLE.into(), italic: true, color: Some(UNAVAILABLE_GREY.into()) },
        ],
        label: lay.label,
        header,
        footer,
        notices: job.verse_notices.iter().enumerate().map(|(i, n)| notice_paragraph(n, job.empty_verse_languages.get(i).map_or("", String::as_str))).collect(),
        table: Table { grid: widths.clone(), rows: job.rows.iter().map(|r| row(r, &widths, &lay)).collect(), bidi_visual: lay.column(0).rtl },
    }
}

/// The docx of a job.
pub fn passages_docx(job: &PassagesDocJob) -> Result<Vec<u8>, WordTableError> {
    doc_wordtable::write(&passages_document(job))
}
