//! The STET job as a Word document (stage 6): the mapping from [`StetDocJob`] to `doc_wordtable::stet::StetDocument`, the shell side of the writer as for Passages.
//! The writer makes no content decision and reads no clock; everything the document says is in the job. What this module decides is what **DOC's Python**
//! (`stet/domain/document_generator.py: generate_docx`, `stet/utils/docx_utils.py`) decides in the layout, reproduced to the letter (the captain's call, round 8:
//! STET exactly as DOC traditionally makes it, the python-docx look, not DOC's):
//!
//! * per word a `Heading 1`, the definition (paragraphs and `List Bullet` items), a `Table Grid` table of 4387 + 4387 + 975 twips (45/45/10 % of 6.77 inches),
//!   a header row that repeats (`tblHeader`), per passage a reference row (bold, the badge bold italic) and a text row (`cantSplit`) with the source text, the target
//!   text and a vertically centred `☐`; the text paragraphs double spaced when asked;
//! * the **source** column bolds the keywords (`\b(k1|k2)\b`, case-insensitive: the bolded phrases of the fourth column, else the words) and keeps the white space
//!   `html4docx` leaves: a verse of several paragraphs (poetry) has a space after the first and a space before and after each of the others, so two spaces between
//!   lines; a marked-up reference (`<b>`) is copied as its runs, each with an explicit bold or not-bold;
//! * the **target** column is stripped, each paragraph's text its own run, with nothing between them (as built);
//! * `reduce_spacing_around_tables`: the paragraph before a table has no space after, the paragraph after one no space before;
//! * the header (the phrase and `LANG0/LANG1`, grey), the footer (page number, grey date) with the tab stops Python writes in EMU where twips belong (`3095307`
//!   and `6189895`, as built), then a section break and a closing page of 29 tab lines with a right leader stop at 9746 twips for note taking.
//!
//! **The one difference from Python on the page is its size**: both sections are A4 exactly (11906 x 16838 twips); python-docx's `Inches(8.27) x Inches(11.69)` is
//! 11909 x 16834. The other numbers (the columns, the header's and the footer's tab stops) are the ones Python computed from its page, kept as built.

use doc_stet::job::JobEntry;
use doc_stet::markdown::{Block, Inline as Md};
use doc_stet::pytext::{is_py_word, py_strip};
use doc_stet::{PassageEntry, StetDocJob};
use doc_wordtable::stet::{self as w, Align, Leader, LineRule, Section, Spacing, StetDocument, Tab};
use doc_wordtable::{Page, TabKind, WordTableError};
use regex::{Regex, RegexBuilder};

/// The three columns, in twips: 45 %, 45 % and 10 % of the printable width python-docx computed (`Inches(8.27) - 2 * Inches(0.75)`).
pub const COLUMN_WIDTHS: [u32; 3] = [4387, 4387, 975];
/// A4, exactly.
const A4: (u32, u32) = (11906, 16838);
const GREY: &str = "A9A9A9";
/// The header's right tab stop: `left_margin + usable_width * 0.75` on python-docx's page, in twips.
const HEADER_TAB: u32 = 8212;
/// The footer's two stops: python-docx's `add_footer` writes `usable_width / 2` and `usable_width - 720` in EMU (`Length`) where `w:pos` wants twips. The width is
/// python-docx's page (11909 twips) less its 1080-twip margins at the time of the call, times 635 EMU a twip: 6190615.
const FOOTER_USABLE_EMU: u32 = (11909 - 2 * 1080) * 635;
const FOOTER_TABS: (u32, u32) = (FOOTER_USABLE_EMU / 2, FOOTER_USABLE_EMU - 720);
/// The closing page: A4 with 54 pt margins, 24 pt lines.
const LINED_MARGIN: u32 = 1080;
const LINE_TWIPS: u32 = 480;

fn page(margin: u32) -> Page {
    Page { width: A4.0, height: A4.1, top: margin, right: margin, bottom: margin, left: margin, header: 720, footer: 720 }
}

fn props(bold: Option<bool>, italic: bool) -> w::RunProps {
    w::RunProps { bold, italic, ..w::RunProps::default() }
}

fn run(text: &str, p: w::RunProps) -> w::Inline {
    w::Inline::Text(text.to_string(), p)
}

fn para(inlines: Vec<w::Inline>) -> w::Paragraph {
    w::Paragraph { inlines, ..w::Paragraph::default() }
}

// --- the definition -------------------------------------------------------------------------------------------------------------------------

/// White space as `re` `\s` has it (what `html4docx` collapses, the no-break space too): a run of it is one space (what a browser, and `html4docx`, make of the text of a definition).
fn html_white_space(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars() {
        if c.is_whitespace() || matches!(c, '\x1c'..='\x1f') {
            gap = true;
        } else {
            if gap {
                out.push(' ');
                gap = false;
            }
            out.push(c);
        }
    }
    if gap {
        out.push(' ');
    }
    out
}

fn md_inlines(items: &[Md], bold: bool, italic: bool, out: &mut Vec<w::Inline>) {
    for i in items {
        match i {
            Md::Text(t) => out.push(run(&html_white_space(t), props(bold.then_some(true), italic))),
            Md::Em(c) => md_inlines(c, bold, true, out),
            Md::Strong(c) => md_inlines(c, true, italic, out),
            Md::EmStrong(c) => md_inlines(c, true, true, out),
        }
    }
}

/// `html4docx` over `mistune`'s HTML: a paragraph per `<p>` and one `List Bullet` paragraph per item, `<strong>` bold, `<em>` italic. A list at the very start of
/// the definition is preceded by an empty paragraph (html4docx's own, kept as built).
fn definition(blocks: &[Block]) -> Vec<w::Paragraph> {
    let mut out = Vec::new();
    if matches!(blocks.first(), Some(Block::List { .. })) {
        out.push(w::Paragraph::default());
    }
    for b in blocks {
        match b {
            Block::Paragraph { inlines } => {
                let mut v = Vec::new();
                md_inlines(inlines, false, false, &mut v);
                out.push(para(v));
            }
            Block::List { items, .. } => {
                for item in items {
                    let mut v = Vec::new();
                    md_inlines(item, false, false, &mut v);
                    out.push(w::Paragraph { style: Some("ListBullet".into()), inlines: v, ..w::Paragraph::default() });
                }
            }
        }
    }
    out
}

// --- the text of a passage ------------------------------------------------------------------------------------------------------------------

/// The text of each paragraph of a verse as `html4docx` makes it for the source column: the white space it leaves at the edges. One paragraph has none; of several,
/// the first ends with a space and every other begins and ends with one, so two spaces lie between the lines of a poem (4,189 of the 4,266 gaps in the seven real
/// pairs; what is left are `<br/>` breaks and nested `<p>` of the English files, which the verse layer does not carry).
pub fn source_paragraph_texts(paragraphs: &[String]) -> Vec<String> {
    let texts: Vec<&str> = paragraphs.iter().map(|p| py_strip(p)).filter(|p| !p.is_empty()).collect();
    match texts.len() {
        0 => Vec::new(),
        1 => vec![texts[0].to_string()],
        _ => texts.iter().enumerate().map(|(i, t)| if i == 0 { format!("{t} ") } else { format!(" {t} ") }).collect(),
    }
}

/// Python's `\b(k1|k2|...)\b` with `re.IGNORECASE` over one paragraph's text: the keywords in the list's order (the first that matches at a position wins), a match
/// only where Python's `\w` (letters, digits and `_`, not combining marks) has a boundary on both sides. Empty keywords are left out (an empty alternative matches
/// nothing visible). `None` for no keyword.
pub struct Highlighter {
    alternatives: Vec<Regex>,
}

impl Highlighter {
    pub fn new(keywords: &[String]) -> Option<Highlighter> {
        let alternatives: Vec<Regex> = keywords.iter().filter(|k| !k.is_empty()).filter_map(|k| RegexBuilder::new(&format!("^(?:{})", regex::escape(k))).case_insensitive(true).build().ok()).collect();
        if alternatives.is_empty() {
            None
        } else {
            Some(Highlighter { alternatives })
        }
    }

    /// `(text, bold)` segments in order; empty segments are left out.
    pub fn split(&self, text: &str) -> Vec<(String, bool)> {
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let word_at = |i: usize| -> bool { chars.get(i).is_some_and(|(_, c)| is_py_word(*c)) };
        let boundary = |i: usize| -> bool { (i > 0 && word_at(i - 1)) != word_at(i) };
        let byte_to_idx = |b: usize| -> usize { chars.iter().position(|(o, _)| *o == b).unwrap_or(chars.len()) };
        let mut out: Vec<(String, bool)> = Vec::new();
        let mut plain_from = 0usize; // byte offset where the text not yet written starts
        let mut i = 0usize; // char index
        while i < chars.len() {
            let start = chars[i].0;
            let mut hit: Option<usize> = None;
            if boundary(i) {
                for re in &self.alternatives {
                    if let Some(m) = re.find(&text[start..]) {
                        let end = start + m.end();
                        if m.end() > 0 && boundary(byte_to_idx(end)) {
                            hit = Some(end);
                            break;
                        }
                    }
                }
            }
            match hit {
                Some(end) => {
                    if start > plain_from {
                        out.push((text[plain_from..start].to_string(), false));
                    }
                    out.push((text[start..end].to_string(), true));
                    plain_from = end;
                    i = byte_to_idx(end);
                }
                None => i += 1,
            }
        }
        if plain_from < text.len() {
            out.push((text[plain_from..].to_string(), false));
        }
        out.retain(|(t, _)| !t.is_empty());
        out
    }
}

fn decode_entities(s: &str) -> String {
    s.replace("&nbsp;", "\u{a0}").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

/// A marked-up reference (`<b>` around the words to bold, no other markup in the files): the runs `html4docx` makes of it, each with its bold set explicitly.
pub fn marked_up_runs(markup: &str) -> Vec<w::Inline> {
    let mut out = Vec::new();
    let (mut bold, mut rest) = (false, markup);
    while !rest.is_empty() {
        match rest.find('<') {
            None => {
                out.push((rest.to_string(), bold));
                break;
            }
            Some(at) => {
                if at > 0 {
                    out.push((rest[..at].to_string(), bold));
                }
                let tail = &rest[at..];
                match tail.find('>') {
                    None => {
                        out.push((tail.to_string(), bold));
                        break;
                    }
                    Some(close) => {
                        match tail[1..close].trim().to_ascii_lowercase().as_str() {
                            "b" | "strong" => bold = true,
                            "/b" | "/strong" => bold = false,
                            _ => {}
                        }
                        rest = &tail[close + 1..];
                    }
                }
            }
        }
    }
    out.into_iter().filter(|(t, _)| !t.is_empty()).map(|(t, b)| run(&decode_entities(&t), props(Some(b), false))).collect()
}

fn source_runs(entry: &JobEntry, p: &PassageEntry) -> Vec<w::Inline> {
    if let Some(markup) = p.source_text_with_bolding.as_deref().filter(|m| !m.is_empty()) {
        return marked_up_runs(markup);
    }
    let keywords = if entry.entry.bolded_phrases.is_empty() { &entry.entry.words } else { &entry.entry.bolded_phrases };
    let highlighter = Highlighter::new(keywords);
    let mut out = Vec::new();
    for text in source_paragraph_texts(&p.source_paragraphs) {
        match &highlighter {
            Some(h) => out.extend(h.split(&text).into_iter().map(|(t, bold)| run(&t, props(bold.then_some(true), false)))),
            None => out.push(run(&text, w::RunProps::default())),
        }
    }
    out
}

/// The target column: each paragraph stripped, its own run, nothing between them (as built) or a space (the `spaced_flat_text` flag).
fn target_runs(p: &PassageEntry, spaced: bool) -> Vec<w::Inline> {
    let texts: Vec<&str> = p.target_paragraphs.iter().map(|t| py_strip(t)).filter(|t| !t.is_empty()).collect();
    if spaced {
        return if texts.is_empty() { Vec::new() } else { vec![run(&texts.join(" "), w::RunProps::default())] };
    }
    texts.into_iter().map(|t| run(t, w::RunProps::default())).collect()
}

// --- the table ------------------------------------------------------------------------------------------------------------------------------

fn bold_cell(text: &str, width: u32, align: Option<Align>) -> w::Cell {
    w::Cell { width, centered: false, paragraphs: vec![w::Paragraph { align, inlines: vec![run(text, props(Some(true), false))], ..w::Paragraph::default() }] }
}

fn reference_cell(reference: &str, badge: Option<String>, width: u32) -> w::Cell {
    let mut inlines = vec![run(reference, props(Some(true), false))];
    if let Some(b) = badge {
        inlines.push(run(&b, props(Some(true), true)));
    }
    w::Cell { width, centered: false, paragraphs: vec![para(inlines)] }
}

fn text_cell(inlines: Vec<w::Inline>, width: u32, double: bool) -> w::Cell {
    let spacing = if double { Spacing { line: Some((480, LineRule::Auto)), ..Spacing::default() } } else { Spacing::default() };
    w::Cell { width, centered: false, paragraphs: vec![w::Paragraph { spacing, inlines, ..w::Paragraph::default() }] }
}

fn table(job: &StetDocJob, entry: &JobEntry) -> w::Table {
    let [wa, wb, wc] = COLUMN_WIDTHS;
    let spaced = job.compat.iter().any(|f| f == "spaced_flat_text");
    let mut rows = vec![w::Row { cells: vec![bold_cell(&job.column_headers[0], wa, None), bold_cell(&job.column_headers[1], wb, None), bold_cell(&job.column_headers[2], wc, Some(Align::Center))], header: true, cant_split: false }];
    for p in &entry.entry.passage_entries {
        let badge = (p.occurrence_total > 1).then(|| format!(" ({}/{})", p.occurrence_index, p.occurrence_total));
        rows.push(w::Row { cells: vec![reference_cell(&p.source_reference, badge.clone(), wa), reference_cell(&p.target_reference, badge, wb), bold_cell(&job.column_headers[3], wc, Some(Align::Center))], header: false, cant_split: false });
        let checkbox = w::Cell { width: wc, centered: true, paragraphs: vec![w::Paragraph { align: Some(Align::Center), inlines: vec![run("\u{2610}", w::RunProps::default())], ..w::Paragraph::default() }] };
        rows.push(w::Row {
            cells: vec![text_cell(source_runs(entry, p), wa, job.use_increased_line_spacing), text_cell(target_runs(p, spaced), wb, job.use_increased_line_spacing), checkbox],
            header: false,
            cant_split: true,
        });
    }
    w::Table { grid: COLUMN_WIDTHS.to_vec(), rows }
}

/// `reduce_spacing_around_tables`: the paragraph before a table has no space after, the paragraph after a table none before.
fn reduce_spacing_around_tables(body: &mut [w::Block]) {
    let mut previous: Option<usize> = None;
    for i in 0..body.len() {
        let is_table = matches!(body[i], w::Block::Table(_));
        if let Some(j) = previous {
            if is_table {
                if let w::Block::Paragraph(p) = &mut body[j] {
                    p.spacing.after = Some(0);
                }
            } else if matches!(body[j], w::Block::Table(_)) {
                if let w::Block::Paragraph(p) = &mut body[i] {
                    p.spacing.before = Some(0);
                }
            }
        }
        previous = Some(i);
    }
}

/// The ruled page: one paragraph of tab lines (a right stop at the margin with a line leader), `num_lines - 1` tabs with a break between each.
fn lined_paragraph() -> w::Paragraph {
    let usable_width = A4.0 - 2 * LINED_MARGIN;
    let usable_height = A4.1 - 2 * LINED_MARGIN;
    let tabs = usable_height / LINE_TWIPS - 1;
    let mut inlines = Vec::new();
    for i in 0..tabs {
        inlines.push(w::Inline::Tab);
        if i + 1 < tabs {
            inlines.push(w::Inline::Break);
        }
    }
    w::Paragraph {
        tabs: vec![Tab { kind: TabKind::Right, pos: usable_width, leader: Some(Leader::Underscore) }],
        spacing: Spacing { before: Some(0), after: Some(0), line: Some((LINE_TWIPS, LineRule::Exact)) },
        inlines,
        ..w::Paragraph::default()
    }
}

/// The document of a job.
pub fn stet_document(job: &StetDocJob) -> StetDocument {
    let grey = |size: Option<u32>| w::RunProps { color: Some(GREY.into()), size_half_points: size, ..w::RunProps::default() };
    let header = vec![
        w::Paragraph { style: Some("Header".into()), ..w::Paragraph::default() },
        w::Paragraph {
            tabs: vec![Tab { kind: TabKind::Right, pos: HEADER_TAB, leader: None }],
            align: Some(Align::Left),
            inlines: vec![run(&job.header_phrase, grey(Some(24))), w::Inline::Tab, run(&format!("{}/{}", job.lang0_code.to_uppercase(), job.lang1_code.to_uppercase()), grey(None))],
            ..w::Paragraph::default()
        },
    ];
    let footer = vec![w::Paragraph {
        style: Some("Footer".into()),
        tabs: vec![Tab { kind: TabKind::Center, pos: FOOTER_TABS.0, leader: None }, Tab { kind: TabKind::Right, pos: FOOTER_TABS.1, leader: None }],
        inlines: vec![w::Inline::Tab, w::Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: w::RunProps::default() }, w::Inline::Tab, run(&job.footer_text, grey(Some(20)))],
        ..w::Paragraph::default()
    }];
    let mut body: Vec<w::Block> = Vec::new();
    for entry in &job.entries {
        body.push(w::Block::Paragraph(w::Paragraph { style: Some("Heading1".into()), inlines: vec![run(&entry.heading, w::RunProps::default())], ..w::Paragraph::default() }));
        body.extend(definition(&entry.definition_blocks).into_iter().map(w::Block::Paragraph));
        body.push(w::Block::Table(table(job, entry)));
    }
    // the first section ends here (python-docx's `add_section` leaves an empty paragraph carrying the section's properties), then the ruled page
    body.push(w::Block::Paragraph(w::Paragraph { section: Some(Section { page: page(1440), header_footer: true }), ..w::Paragraph::default() }));
    body.push(w::Block::Paragraph(lined_paragraph()));
    reduce_spacing_around_tables(&mut body);
    StetDocument { title: job.header_phrase.clone(), header, footer, body, page: page(LINED_MARGIN) }
}

/// The docx of a job.
pub fn stet_docx(job: &StetDocJob) -> Result<Vec<u8>, WordTableError> {
    w::write(&stet_document(job))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(words: &[&str]) -> Highlighter {
        Highlighter::new(&words.iter().map(|w| (*w).to_string()).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn keywords_are_bolded_whole_and_case_insensitively_in_the_order_of_the_list() {
        let got = h(&["abba"]).split("He said, \"Abba, Father\" and abbas");
        assert_eq!(got, vec![("He said, \"".to_string(), false), ("Abba".to_string(), true), (", Father\" and abbas".to_string(), false)]);
        // the first alternative that matches at a position wins, as in a regex alternation
        let got = h(&["love", "love you"]).split("I love you");
        assert_eq!(got, vec![("I ".to_string(), false), ("love".to_string(), true), (" you".to_string(), false)]);
        assert_eq!(h(&["love you", "love"]).split("I love you"), vec![("I ".to_string(), false), ("love you".to_string(), true)]);
        assert!(Highlighter::new(&[String::new()]).is_none() && Highlighter::new(&[]).is_none());
        assert_eq!(h(&["x"]).split("no match"), vec![("no match".to_string(), false)]);
    }

    #[test]
    fn a_combining_mark_is_not_a_word_character_to_python_so_the_boundary_is_python_s() {
        // Python's \w is str.isalnum() or "_": a Gujarati vowel sign (Mc) ends the "word", so the keyword may match in front of one
        let got = h(&["ક"]).split("કા ક");
        assert_eq!(got.iter().filter(|(_, b)| *b).count(), 2, "{got:?}");
    }

    #[test]
    fn the_source_column_keeps_html4docx_s_spaces_and_the_target_has_none() {
        let p = |t: &[&str]| t.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        assert_eq!(source_paragraph_texts(&p(&["One verse."])), vec!["One verse."]);
        assert_eq!(source_paragraph_texts(&p(&["a,", "b,", "c."])), vec!["a, ", " b, ", " c. "]);
        assert_eq!(source_paragraph_texts(&p(&["a", "", "b"])).concat(), "a  b ");
        assert!(source_paragraph_texts(&[]).is_empty());
    }

    #[test]
    fn a_marked_up_reference_is_runs_with_an_explicit_bold_or_not() {
        let runs = marked_up_runs("Jisas i tokim, \"Yu go! Wanem yu <b>bilip</b> long en.\" Na");
        let texts: Vec<(&str, Option<bool>)> = runs.iter().map(|r| match r { w::Inline::Text(t, p) => (t.as_str(), p.bold), _ => ("?", None) }).collect();
        assert_eq!(texts, vec![("Jisas i tokim, \"Yu go! Wanem yu ", Some(false)), ("bilip", Some(true)), (" long en.\" Na", Some(false))]);
    }

    #[test]
    fn spacing_around_tables_is_python_s() {
        let p = || w::Block::Paragraph(w::Paragraph::default());
        let t = || w::Block::Table(w::Table { grid: vec![1], rows: vec![] });
        let mut body = vec![p(), p(), t(), p(), p(), t(), p()];
        reduce_spacing_around_tables(&mut body);
        let sp = |i: usize| match &body[i] { w::Block::Paragraph(p) => (p.spacing.before, p.spacing.after), _ => (None, None) };
        assert_eq!((sp(0), sp(1), sp(3), sp(4), sp(6)), ((None, None), (None, Some(0)), (Some(0), None), (None, Some(0)), (Some(0), None)));
    }

    #[test]
    fn the_footer_stops_are_python_s_emu_values_and_the_closing_page_has_29_tab_lines() {
        assert_eq!(FOOTER_TABS, (3_095_307, 6_189_895));
        let l = lined_paragraph();
        assert_eq!(l.inlines.iter().filter(|i| matches!(i, w::Inline::Tab)).count(), 29);
        assert_eq!(l.inlines.iter().filter(|i| matches!(i, w::Inline::Break)).count(), 28);
        assert_eq!(l.tabs[0].pos, 9746);
    }
}
