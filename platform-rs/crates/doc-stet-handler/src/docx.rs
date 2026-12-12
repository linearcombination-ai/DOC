//! The STET job as a Word document (stage 6, look changed in stage 7): the mapping from [`StetDocJob`] to `doc_wordtable::stet::StetDocument`, the shell side of the
//! writer as for Passages. The writer makes no content decision and reads no clock; everything the document says is in the job. What this module decides is what
//! **DOC's Python** (`stet/domain/document_generator.py: generate_docx`, `stet/utils/docx_utils.py`) decides about the *content* of the layout, reproduced to the letter:
//!
//! * per word a heading, the definition (paragraphs and `List Bullet` items), a `Table Grid` table of three columns (45, 45 and 10 %), a header row that repeats
//!   (`tblHeader`), per passage a reference row (bold, the badge bold italic) and a text row (`cantSplit`) with the source text, the target text and a vertically centred
//!   `☐`; the text paragraphs double spaced when asked;
//! * the **source** column bolds the keywords (`\b(k1|k2)\b`, case-insensitive: the bolded phrases of the fourth column, else the words) and keeps the white space
//!   `html4docx` leaves: a verse of several paragraphs (poetry) has a space after the first and a space before and after each of the others, so two spaces between
//!   lines; a marked-up reference (`<b>`) is copied as its runs, each with an explicit bold or not-bold;
//! * the **target** column is stripped, each paragraph's text its own run, with nothing between them (as built);
//! * a section break and a closing page of tab lines with a right leader stop at the margin for note taking.
//!
//! **The look is DOC's** (the captain's call, round 9: STET adopts the look and feel Passages has; `doc-wordtable`'s `stet` writer takes the styles table, numbering and
//! page of `doc-look`): A4 with 1 inch margins, Noto Sans 12 pt, the word as `Heading 2` (left aligned, bold, black), the same `Header` and `Footer` styles and the same
//! header and footer paragraphs as the Passages document: no colour of their own, the page number centred and the "Generated on" time at the right margin (the
//! style's stops are the margins', so they are right for A4; Python's EMU-in-twips footer stops are gone). Differences from Python that are the look, each listed by
//! name in `ci/stet_docx_compare.py`: the page and margins, the column widths (the same proportions of the narrower page), the heading style, the spacing rules
//! (`reduce_spacing_around_tables` is not applied: the look's paragraph spacing is the gap), the header and footer paragraphs, the styles, a table placed with its cell
//! text on the margin, and the fonts of non-Latin scripts.

use doc_stet::job::JobEntry;
use doc_stet::markdown::{Block, Inline as Md};
use doc_stet::pytext::{is_py_word, py_strip};
use doc_stet::{PassageEntry, RtlColumn, RtlLayout, StetDocJob, VerseCell};
use doc_wordtable::script::{self, LabelLang};
use doc_wordtable::stet::{self as w, Align, Leader, LineRule, Section, Spacing, StetDocument, Tab};
use doc_wordtable::{Look, Page, TabKind, WordTableError};
use regex::{Regex, RegexBuilder};

/// A table cell's left and right margin (Word's default, the `Table Grid` style's): the table's outline is this far outside the text column on each side, so the
/// text of the first and the last cell lines up with the margins like the heading and the definition.
const CELL_MARGIN: u32 = 108;
/// The word's heading: DOC's `Heading 2` (left aligned, bold, black; `Heading 1` is DOC's centred resource title) with the space above a new word needs.
const HEADING_STYLE: &str = "Heading2";
const HEADING_BEFORE: u32 = 360;
/// The closing page: 24 pt lines.
const LINE_TWIPS: u32 = 480;

fn look_page() -> Page {
    Look::Doc.page()
}

/// The text column of DOC's page, in twips (A4 less two inches: 9026).
fn text_width() -> u32 {
    Look::Doc.usable_width()
}

/// The three columns, in twips, of a table that is the text column and a cell margin on each side (so the cell text fills the column): 45 %, 45 % and 10 % of it, the
/// proportions of Python's table. The third column is wider when a header word of its two cells (the status and the OK) does not fit 10 % (round 10: "Status" broke
/// after "Statu"): it is as wide as the widest of those words needs between its cell margins (`header_fit`), and the other two share the rest.
pub fn column_widths(status_words: &[&str]) -> [u32; 3] {
    let total = text_width() + 2 * CELL_MARGIN;
    let a = (total * 45 + 50) / 100;
    let ten_percent = total - 2 * a;
    let needed = status_words.iter().map(|t| crate::header_fit::widest_word(t)).max().unwrap_or(0) + 2 * CELL_MARGIN;
    let c = ten_percent.max(needed.div_ceil(10) * 10);
    let a = (total - c) / 2;
    [a, a, total - 2 * a]
}

/// The columns of a job: the widths its status header and its OK need.
pub fn job_column_widths(job: &StetDocJob) -> [u32; 3] {
    column_widths(&[job.column_headers[2].as_str(), job.column_headers[3].as_str()])
}

/// The tab stop the `Header` style has at the centre (half the text column, 4513 twips), cleared in the header paragraph so the one tab goes to the right margin.
fn header_center_stop() -> u32 {
    text_width() / 2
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

// --- right to left --------------------------------------------------------------------------------------------------------------------------

/// The right-to-left layout of a job's table columns: whether the column's language reads right to left (its paragraphs are `w:bidi`) and which of `ar`, `fa`, `ur` it is
/// (its Arabic-script runs name that language).
#[derive(Clone, Copy, Debug, Default)]
struct Col {
    rtl: bool,
    lang: Option<&'static LabelLang>,
}

/// What a job's right-to-left layout means for each kind of paragraph. A job none of whose languages reads right to left has the default layout, which changes nothing:
/// the document is written byte for byte as it always was.
#[derive(Clone, Copy, Debug, Default)]
struct Layout {
    /// The language of the document's own words (header, footer, column titles, notices), when it is `ar`, `fa` or `ur`.
    label: Option<&'static LabelLang>,
    /// The source column's language: the heading and the definition of a word are in it too.
    source: Col,
    target: Col,
}

impl Layout {
    fn of(job: &StetDocJob) -> Layout {
        let col = |i: usize| match job.rtl.columns.get(i) {
            Some(c) if c.rtl => Col { rtl: true, lang: script::label_language(&c.lang) },
            _ => Col::default(),
        };
        Layout { label: job.rtl.label.as_deref().and_then(script::label_language), source: col(0), target: col(1) }
    }

    /// A paragraph of the document's own words: right to left when the label language is and the text starts in a right-to-left script (the first strong letter, as
    /// the title page of a DOC document); its Arabic-script runs are the label language's.
    fn label(&self, mut p: w::Paragraph) -> w::Paragraph {
        p.lang = self.label;
        p.bidi = self.label.is_some() && starts_rtl(&p);
        p
    }

    /// A paragraph of a note, in the document's own words as built (`col` is `None`: [`Layout::label`]); when each note is in the language of its column (`col` is the column's layout) a note in
    /// that column's right-to-left language is right to left and in the column's language, and any other note is as built.
    fn note(&self, col: Option<Col>, p: w::Paragraph) -> w::Paragraph {
        match col {
            Some(c) if c.lang.is_some() && starts_rtl(&p) => {
                let mut p = self.content(c, p);
                p.bidi = true;
                p
            }
            _ => self.label(p),
        }
    }

    /// Whether the text of a note is set upright rather than italic (Arabic-script text has no italic): as built, in a right-to-left label language; in the language of its column, also in that
    /// column's right-to-left language.
    fn note_upright(&self, col: Option<Col>, text: &str) -> bool {
        self.upright(text) || col.is_some_and(|c| c.lang.is_some()) && script::starts_rtl(text)
    }

    /// The column a language's text is in: the source column for the source language, else the target's.
    fn column_of(&self, job: &StetDocJob, lang: &str) -> Col {
        if lang == job.lang0_code {
            self.source
        } else {
            self.target
        }
    }

    /// A paragraph of a language's own text (a cell of its column, the word's heading and definition): right to left when the column is, whatever its first letter.
    fn content(&self, col: Col, mut p: w::Paragraph) -> w::Paragraph {
        p.bidi = col.rtl;
        p.lang = col.lang;
        p
    }

    /// A header or footer paragraph: right to left in a document whose label language is, so that the style's tab stops (centre and the right margin) are read from the
    /// right and the page's two sides are mirrored.
    fn running(&self, mut p: w::Paragraph) -> w::Paragraph {
        p.lang = self.label;
        p.bidi = self.label.is_some();
        p
    }

    /// Whether the text of a document's own words is set upright rather than italic: Arabic-script text has no italic (the verse notice is upright in a right-to-left document).
    fn upright(&self, text: &str) -> bool {
        self.label.is_some() && script::starts_rtl(text)
    }
}

fn starts_rtl(p: &w::Paragraph) -> bool {
    let text: String = p.inlines.iter().filter_map(|i| if let w::Inline::Text(t, _) = i { Some(t.as_str()) } else { None }).collect();
    script::starts_rtl(&text)
}

/// The right-to-left layout of a document, for the shell to set on the job: `label_set_language` is the language the label set resolved to (`ar`, `fa-IR`, English...), and
/// each column is `(code, rtl by the catalog)`. A language whose own label set is Arabic, Persian or Urdu reads right to left whatever the catalog says. Default (and so
/// absent from the job's JSON) when nothing is right to left.
pub fn rtl_layout(label_set_language: &str, columns: &[(&str, bool)]) -> RtlLayout {
    let label = script::label_language(label_set_language).map(|l| l.code.to_string());
    let columns: Vec<RtlColumn> = columns.iter().map(|(code, api)| RtlColumn { lang: (*code).to_string(), rtl: *api || script::label_language(code).is_some() }).collect();
    let any = label.is_some() || columns.iter().any(|c| c.rtl);
    RtlLayout { label, columns: if any { columns } else { Vec::new() } }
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
fn definition(blocks: &[Block], lay: &Layout) -> Vec<w::Paragraph> {
    let mut out = Vec::new();
    if matches!(blocks.first(), Some(Block::List { .. })) {
        out.push(w::Paragraph::default());
    }
    for b in blocks {
        match b {
            Block::Paragraph { inlines } => {
                let mut v = Vec::new();
                md_inlines(inlines, false, false, &mut v);
                out.push(lay.content(lay.source, para(v)));
            }
            Block::List { items, .. } => {
                for item in items {
                    let mut v = Vec::new();
                    md_inlines(item, false, false, &mut v);
                    out.push(lay.content(lay.source, w::Paragraph { style: Some("ListBullet".into()), inlines: v, ..w::Paragraph::default() }));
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

// --- the verses of a cell with their numbers (`verse_numbers_shown`) -------------------------------------------------------------------------

/// The number of a verse: a run of DOC's `VerseNumber` character style (superscript), the text the shared function sets (`doc_look::verse_number`): in a right-to-left column its own
/// right-to-left run with a mark on each side, as Passages and DOC set it (D8).
fn number_run(number: &str, rtl: bool) -> w::Inline {
    let mut p = w::RunProps { style: Some("VerseNumber".into()), ..w::RunProps::default() };
    p.rtl = rtl && !number.trim().is_empty();
    run(&doc_wordtable::verse_number::fenced(number, rtl), p)
}

/// A paragraph of a cell that prints its verses: the runs of verses that follow each other, or the note a bridge's text carries (on a line of its own under the verse).
enum Piece {
    Runs(Vec<w::Inline>),
    Note(w::Paragraph),
}

fn ends_with_space(inlines: &[w::Inline]) -> bool {
    matches!(inlines.last(), Some(w::Inline::Text(t, _)) if t.ends_with(char::is_whitespace))
}

/// The quiet look of a note (9 pt, grey, upright, not bold): the bridge's and the missing verse's.
fn quiet() -> w::RunProps {
    w::RunProps { bold: Some(false), color: Some(doc_wordtable::BRIDGE_NOTE_COLOR.to_string()), size_half_points: Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS), ..w::RunProps::default() }
}

/// The pieces of a cell from its verses: each verse is its number and its text (`text_of` makes the runs of the paragraphs); a verse that is a bridge's has the note under it; a verse
/// the Bible does not have is its number and the quiet note on a line of its own.
fn verse_pieces(cells: &[VerseCell], rtl: bool, bridge_note: &str, missing_note: &str, lay: &Layout, note_col: Option<Col>, text_of: &dyn Fn(&[String]) -> Vec<w::Inline>) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut cur: Vec<w::Inline> = Vec::new();
    let flush = |cur: &mut Vec<w::Inline>, pieces: &mut Vec<Piece>| {
        if !cur.is_empty() {
            pieces.push(Piece::Runs(std::mem::take(cur)));
        }
    };
    for c in cells {
        if c.missing {
            flush(&mut cur, &mut pieces);
            pieces.push(Piece::Runs(vec![number_run(&c.number, rtl), run(&format!(" {missing_note}"), quiet())]));
            continue;
        }
        if !cur.is_empty() && !ends_with_space(&cur) {
            cur.push(run(" ", w::RunProps::default()));
        }
        cur.push(number_run(&c.number, rtl));
        cur.extend(text_of(&c.paragraphs));
        if let Some(b) = &c.bridge {
            flush(&mut cur, &mut pieces);
            if let Some(note) = bridge_note_paragraph(bridge_note, std::slice::from_ref(b), lay, note_col) {
                pieces.push(Piece::Note(note));
            }
        }
    }
    flush(&mut cur, &mut pieces);
    pieces
}

/// The runs of a source verse's paragraphs: the white space `html4docx` leaves at their edges, the keywords bold.
fn source_text_runs(entry: &JobEntry, paragraphs: &[String]) -> Vec<w::Inline> {
    let keywords = if entry.entry.bolded_phrases.is_empty() { &entry.entry.words } else { &entry.entry.bolded_phrases };
    let highlighter = Highlighter::new(keywords);
    let mut out = Vec::new();
    for text in source_paragraph_texts(paragraphs) {
        match &highlighter {
            Some(h) => out.extend(h.split(&text).into_iter().map(|(t, bold)| run(&t, props(bold.then_some(true), false)))),
            None => out.push(run(&text, w::RunProps::default())),
        }
    }
    out
}

/// The runs of a target verse's paragraphs: each stripped, its own run, nothing between them (as built) or a space (`spaced_flat_text`).
fn target_text_runs(paragraphs: &[String], spaced: bool) -> Vec<w::Inline> {
    let texts: Vec<&str> = paragraphs.iter().map(|t| py_strip(t)).filter(|t| !t.is_empty()).collect();
    if spaced {
        return if texts.is_empty() { Vec::new() } else { vec![run(&texts.join(" "), w::RunProps::default())] };
    }
    texts.into_iter().map(|t| run(t, w::RunProps::default())).collect()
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

/// A cell of the document's own words in bold (a column title, the OK of a row).
fn bold_cell(text: &str, width: u32, align: Option<Align>, lay: &Layout) -> w::Cell {
    w::Cell { width, centered: false, paragraphs: vec![lay.label(w::Paragraph { align, inlines: vec![run(text, props(Some(true), false))], ..w::Paragraph::default() })] }
}

fn reference_cell(reference: &str, badge: Option<String>, width: u32, lay: &Layout, col: Col) -> w::Cell {
    let mut inlines = vec![run(reference, props(Some(true), false))];
    if let Some(b) = badge {
        // in a right-to-left cell the badge is fenced like a verse number (a right-to-left mark on each side, the run itself `w:rtl`): its leading space is then a real space
        // between the reference and the badge on the reading-order side, and `(1/3)` keeps its digits left to right (a bare run is laid out as left-to-right text by Word,
        // whose space then stands at the far end of the badge, away from the reference: "(1/3)8:15")
        let mut p = props(Some(true), true);
        p.rtl = col.rtl;
        let text = if col.rtl { doc_wordtable::fence_verse_number(&b) } else { b };
        inlines.push(run(&text, p));
    }
    w::Cell { width, centered: false, paragraphs: vec![lay.content(col, para(inlines))] }
}

/// The note a cell carries when its text is a bridge's: "Text of the bridge 19-20." in the source language's words, quiet (9 pt, grey, upright, not bold: round 12), on a paragraph of its
/// own under the text (round 10). Several bridges (a reference of several verses) are named together, separated by commas.
fn bridge_note_paragraph(template: &str, labels: &[String], lay: &Layout, col: Option<Col>) -> Option<w::Paragraph> {
    if labels.is_empty() {
        return None;
    }
    let note = template.replace("{}", &labels.join(", "));
    Some(lay.note(col, para(vec![run(&note, w::RunProps { bold: Some(false), color: Some(doc_wordtable::BRIDGE_NOTE_COLOR.to_string()), size_half_points: Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS), ..w::RunProps::default() })])))
}

fn text_cell(inlines: Vec<w::Inline>, note: Option<w::Paragraph>, width: u32, double: bool, lay: &Layout, col: Col) -> w::Cell {
    let spacing = if double { Spacing { line: Some((480, LineRule::Auto)), ..Spacing::default() } } else { Spacing::default() };
    let mut paragraphs = vec![lay.content(col, w::Paragraph { spacing, inlines, ..w::Paragraph::default() })];
    paragraphs.extend(note);
    w::Cell { width, centered: false, paragraphs }
}

/// A cell that prints its verses with their numbers: one paragraph for the verses that follow each other, a paragraph of its own for the note under a bridge's text and for a verse the
/// Bible does not have; every paragraph with the cell's line spacing.
fn verse_cell(pieces: Vec<Piece>, width: u32, double: bool, lay: &Layout, col: Col) -> w::Cell {
    let spacing = if double { Spacing { line: Some((480, LineRule::Auto)), ..Spacing::default() } } else { Spacing::default() };
    let paragraphs = pieces
        .into_iter()
        .map(|piece| match piece {
            Piece::Runs(inlines) => lay.content(col, w::Paragraph { spacing, inlines, ..w::Paragraph::default() }),
            Piece::Note(p) => p,
        })
        .collect();
    w::Cell { width, centered: false, paragraphs }
}

/// The table of a word. In a document whose source language reads right to left the table is `w:bidiVisual`: the source column stands at the right margin, the target
/// next to it and the status column at the left (the grid and the cells are in the order of the columns, the first is the source).
fn table(job: &StetDocJob, entry: &JobEntry, lay: &Layout) -> w::Table {
    let [wa, wb, wc] = job_column_widths(job);
    let spaced = job.compat.iter().any(|f| f == "spaced_flat_text");
    // the quiet note after the number of a verse the Bible does not have (the job carries it only when the set prints it)
    let missing_note = job.missing_note.as_deref().unwrap_or("");
    // with `note_language_in_context` (the job carries the target column's notes) each column's notes are in its own language and direction; as built every note is in the source language's words
    let target = job.target_notes.as_ref();
    let target_bridge = target.map_or(job.bridge_note.as_str(), |t| t.bridge_note.as_str());
    let target_missing = target.map_or(missing_note, |t| t.missing_note.as_deref().unwrap_or(""));
    let target_no_text = target.map_or(&job.no_text_note, |t| &t.no_text_note);
    let (source_col, target_col) = if target.is_some() { (Some(lay.source), Some(lay.target)) } else { (None, None) };
    let mut rows = vec![w::Row { cells: vec![bold_cell(&job.column_headers[0], wa, None, lay), bold_cell(&job.column_headers[1], wb, None, lay), bold_cell(&job.column_headers[2], wc, Some(Align::Center), lay)], header: true, cant_split: false }];
    for p in &entry.entry.passage_entries {
        let badge = (p.occurrence_total > 1).then(|| format!(" ({}/{})", p.occurrence_index, p.occurrence_total));
        rows.push(w::Row { cells: vec![reference_cell(&p.source_reference, badge.clone(), wa, lay, lay.source), reference_cell(&p.target_reference, badge, wb, lay, lay.target), bold_cell(&job.column_headers[3], wc, Some(Align::Center), lay)], header: false, cant_split: false });
        let checkbox = w::Cell { width: wc, centered: true, paragraphs: vec![w::Paragraph { align: Some(Align::Center), inlines: vec![run("\u{2610}", w::RunProps::default())], ..w::Paragraph::default() }] };
        // a cell with no text holds one quiet line instead of an empty paragraph (only when the job carries the line: a document with text in every cell has none)
        // (the paragraph keeps the cell's line spacing, so the cell is the one Python's empty cell is but for the line's words)
        let no_text = |text: &Option<String>, has: bool, width: u32, col: Option<Col>| -> Option<w::Cell> {
            let spacing = if job.use_increased_line_spacing { Spacing { line: Some((480, LineRule::Auto)), ..Spacing::default() } } else { Spacing::default() };
            text.as_deref().filter(|_| !has).map(|t| w::Cell { width, centered: false, paragraphs: vec![w::Paragraph { spacing, ..verse_notice_paragraph(t, lay, col) }] })
        };
        rows.push(w::Row {
            cells: vec![
                no_text(&job.no_text_note, doc_stet::source_has_text(p), wa, source_col).unwrap_or_else(|| {
                    if p.source_verses.is_empty() {
                        text_cell(source_runs(entry, p), bridge_note_paragraph(&job.bridge_note, &p.source_bridges, lay, source_col), wa, job.use_increased_line_spacing, lay, lay.source)
                    } else {
                        let pieces = verse_pieces(&p.source_verses, lay.source.rtl, &job.bridge_note, missing_note, lay, source_col, &|paragraphs| source_text_runs(entry, paragraphs));
                        verse_cell(pieces, wa, job.use_increased_line_spacing, lay, lay.source)
                    }
                }),
                no_text(target_no_text, doc_stet::target_has_text(p), wb, target_col).unwrap_or_else(|| {
                    if p.target_verses.is_empty() {
                        text_cell(target_runs(p, spaced), bridge_note_paragraph(target_bridge, &p.target_bridges, lay, target_col), wb, job.use_increased_line_spacing, lay, lay.target)
                    } else {
                        let pieces = verse_pieces(&p.target_verses, lay.target.rtl, target_bridge, target_missing, lay, target_col, &|paragraphs| target_text_runs(paragraphs, spaced));
                        verse_cell(pieces, wb, job.use_increased_line_spacing, lay, lay.target)
                    }
                }),
                checkbox,
            ],
            header: false,
            cant_split: true,
        });
    }
    w::Table { indent: -i32::try_from(CELL_MARGIN).unwrap_or(0), grid: [wa, wb, wc].to_vec(), rows, bidi_visual: lay.source.rtl }
}

/// The notice under the header for a language with no verse text: the bridge note's quiet look (9 pt, grey) in italic, one paragraph, before the first word. In a
/// right-to-left label language it is upright (Arabic script has no italic: decision of the captain, the plan `doc-rs-rtl-zh-plan`) and right to left.
fn verse_notice_paragraph(text: &str, lay: &Layout, col: Option<Col>) -> w::Paragraph {
    let italic = !lay.note_upright(col, text);
    let fenced;
    let text = if !italic { fenced = doc_wordtable::fence_ltr_parenthesized(text); fenced.as_str() } else { text };
    lay.note(col, para(vec![run(text, w::RunProps { bold: Some(false), italic, color: Some(doc_wordtable::BRIDGE_NOTE_COLOR.to_string()), size_half_points: Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS), ..w::RunProps::default() })]))
}

/// The ruled page: one paragraph of tab lines (a right stop at the margin with a line leader), `num_lines - 1` tabs with a break between each.
fn lined_paragraph() -> w::Paragraph {
    let p = look_page();
    let usable_width = text_width();
    let usable_height = p.height.saturating_sub(p.top).saturating_sub(p.bottom);
    let tabs = (usable_height / LINE_TWIPS).saturating_sub(1);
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
    let lay = Layout::of(job);
    // the header and the footer are the Passages document's: `Header` and `Footer` styles with no colour of their own; the footer's page number sits on the style's
    // centre stop and the time (10 pt) on its right stop
    let header = vec![
        lay.running(w::Paragraph { style: Some("Header".into()), ..w::Paragraph::default() }),
        lay.running(w::Paragraph {
            style: Some("Header".into()),
            tabs: vec![Tab { kind: TabKind::Clear, pos: header_center_stop(), leader: None }],
            inlines: vec![run(&job.header_phrase, w::RunProps::default()), w::Inline::Tab, run(&format!("{}/{}", job.lang0_code.to_uppercase(), job.lang1_code.to_uppercase()), w::RunProps::default())],
            ..w::Paragraph::default()
        }),
    ];
    let footer = vec![lay.running(w::Paragraph {
        style: Some("Footer".into()),
        inlines: vec![w::Inline::Tab, w::Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: w::RunProps::default() }, w::Inline::Tab, run(&job.footer_text, w::RunProps { size_half_points: Some(20), ..w::RunProps::default() })],
        ..w::Paragraph::default()
    })];
    let mut body: Vec<w::Block> = Vec::new();
    // nothing for a document with verse text in both columns: its body starts at the first word, as it always did
    // (in the language of the column it names when the notes are in the language of their column)
    let in_context = job.target_notes.is_some();
    body.extend(job.verse_notices.iter().enumerate().map(|(i, n)| {
        let col = in_context.then(|| job.empty_verse_languages.get(i).map_or(lay.source, |l| lay.column_of(job, l)));
        w::Block::Paragraph(verse_notice_paragraph(n, &lay, col))
    }));
    for entry in &job.entries {
        body.push(w::Block::Paragraph(lay.content(lay.source, w::Paragraph { style: Some(HEADING_STYLE.into()), spacing: Spacing { before: Some(HEADING_BEFORE), ..Spacing::default() }, inlines: vec![run(&entry.heading, w::RunProps::default())], ..w::Paragraph::default() })));
        body.extend(definition(&entry.definition_blocks, &lay).into_iter().map(w::Block::Paragraph));
        body.push(w::Block::Table(table(job, entry, &lay)));
    }
    // the first section ends here (python-docx's `add_section` leaves an empty paragraph carrying the section's properties), then the ruled page
    body.push(w::Block::Paragraph(w::Paragraph { section: Some(Section { page: look_page(), header_footer: true }), ..w::Paragraph::default() }));
    body.push(w::Block::Paragraph(lined_paragraph()));
    StetDocument { title: job.header_phrase.clone(), label: lay.label, header, footer, body, page: look_page() }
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
    fn the_table_fills_the_text_column_with_its_cell_text_on_the_margin_and_the_ruled_page_has_29_lines() {
        let cols = column_widths(&[]);
        assert_eq!(cols.iter().sum::<u32>(), text_width() + 216, "{cols:?}");
        assert_eq!(cols, [4159, 4159, 924], "45/45/10 when no header word needs more");
        assert_eq!(text_width(), 9026, "A4 less 1 inch margins");
        let l = lined_paragraph();
        assert_eq!(l.inlines.iter().filter(|i| matches!(i, w::Inline::Tab)).count(), 28);
        assert_eq!(l.inlines.iter().filter(|i| matches!(i, w::Inline::Break)).count(), 27);
        assert_eq!(l.tabs[0].pos, 9026);
        assert_eq!(header_center_stop(), 4513);
    }
}
