//! The USFM model through kitchen's onion (P3).
//!
//! DOC's USFM parser, as built, sends each chapter's text to a .NET sidecar for HTML, then a
//! BeautifulSoup pass (`clean_chapter_html`, `split_into_verses`) turns the HTML into
//! `USFMChapter.content` and `USFMChapter.verses` (`parsing.py:496-588,1446-1587`). This module
//! produces the same structures from onion's token stream, table of contents and text mask,
//! without a second parser and without HTML as an intermediate: a verse is a byte range, its
//! text is the masked bytes in it, its label is the designator as written.
//!
//! What the stable surface this needs from kitchen is: `lex`, `cst::build`, `toc` (chapter
//! rows, verse anchors, designator label spans), `mask` with `Filter::verse_text`, `lint`
//! (codes and names), `usj` for the structural renderer, and the `\id`/`\h`/`\mt`/`\toc*` text.
//! Only this file names onion types.

use std::collections::BTreeMap;

use crate::kitchen_gaps::{self, Gaps};
use doc_model::model::{Finding, FindingCode, Severity};
use crate::source_findings::{self, Hit, Producer, SourceSeverity};
use usfm_onion::lint::{lint, Severity as LintSeverity, NO_TOKEN};
use usfm_onion::usj::usj;
use usfm_onion::{cst, lex, mask, toc};

/// One verse as the model holds it: the label as written (`1`, `3-4`, `5a`, `1,3`), the hull
/// onion read from the designator, and the plain verse text (notes, headings and markers removed;
/// whitespace collapsed, ends trimmed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerseModel {
    /// The designator as onion reads it (`5a`, `3-4`, `14Ɖeka` for a missing space).
    pub label: String,
    /// The label as DOC's sidecar path produces it: the leading number or `N-M` range; anything
    /// after it (a segment letter, or the first word of a verse written without a space) is
    /// moved into the text. Equal to `label` for ordinary verses.
    pub label_doc: String,
    pub first: u16,
    pub last: u16,
    /// Verse text as onion's mask reads it (notes, headings and markers removed).
    pub text: String,
    /// `text` with the designator's remainder put back in front, as DOC's path has it.
    pub text_doc: String,
    /// The designator carried more than a number or range (a finding is due).
    pub glued: bool,
    /// P3b (captain: "at the object level headings and verses should be kept separate things"):
    /// the section headings that follow this verse in the source, before the next `\v`. They are NOT
    /// part of `text` or `text_doc`. DOC's as-built path puts them inside the verse (defect D34);
    /// [`VerseModel::as_built_text`] reproduces that for the oracle comparison.
    pub headings_after: Vec<String>,
    /// The verse text cut where a paragraph starts inside the verse (`\q`, `\q2`, `\m`, `\p`, ...) or a `\qs` (Selah) begins: one
    /// entry per piece, its paragraph marker (the one in force at the start of the verse for the first piece) and its text as the
    /// mask reads it (whitespace collapsed, notes and markers removed), empty pieces dropped. `text` is these texts run together
    /// with a space between. For `doc-verse`.
    pub segments: Vec<Segment>,
    /// The verse text cut where its notes (footnotes and cross references) stand: empty when the verse has no note, else one entry more than the verse has notes (the text
    /// before the first note, between each two, after the last), each with its whitespace collapsed and its ends trimmed. The pieces run together are `text` (the cut is made
    /// from the chapter blocks and checked against the mask's text; if the two disagree the whole text is the first piece and the notes follow it). `text` and `text_doc` are
    /// not changed by notes: STET and Passages read those. For the DOC and look renderers that print the callers where the notes stood ([`crate::notes`]).
    pub note_pieces: Vec<String>,
}

/// One piece of a verse: see [`VerseModel::segments`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub marker: String,
    pub text: String,
}

/// Markers that start a paragraph of the verse text: the prose, poetry and list paragraph markers (USFM 3), and `qs` (Selah),
/// which the sidecar sets in a `div` of its own. Not `b` (a blank line): the sidecar writes two `<br/>` and the text that follows
/// stays in the paragraph it was in.
pub(crate) fn starts_line(name: &str) -> bool {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
    matches!(base, "p" | "m" | "po" | "pr" | "cls" | "pmo" | "pm" | "pmc" | "pmr" | "pi" | "mi" | "nb" | "pc" | "ph" | "q" | "qr" | "qc" | "qa" | "qm" | "qd" | "lh" | "li" | "lf" | "lim" | "qs")
}

impl VerseModel {
    /// The verse text as DOC's sidecar path leaves it: `text_doc` with the following section
    /// heading(s) glued on (defect D34). Only the as_built oracle comparisons use this.
    pub fn as_built_text(&self) -> String {
        let mut t = self.text_doc.clone();
        for h in &self.headings_after {
            if !t.is_empty() {
                t.push(' ');
            }
            t.push_str(h);
        }
        t
    }
}

/// One run of a paragraph: a verse number, text, or a note (a footnote or cross reference, kept apart from the prose).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    Verse(String),
    Text(String),
    Note(Note),
}

/// A footnote or cross reference as the source wrote it: the marker that opened it, its caller and its parts (one per character marker inside it).
/// STET and Passages never see a note (the verse text has none); DOC prints it ([`crate::notes`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// `f`, `fe`, `ef` (footnotes), `x` or `ex` (cross references).
    pub marker: String,
    /// The caller as written: `+` (numbered by DOC), `-` (none) or any other character.
    pub caller: String,
    pub parts: Vec<NotePart>,
}

/// A piece of a note: the character marker it sits in (`fr` the reference, `ft` the text, `fq` and `fqa` a quotation or alternate translation, `xo`, `xt`, ...; empty for
/// text outside any character marker) and its text as the source has it (whitespace not collapsed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotePart {
    pub marker: String,
    pub text: String,
}

impl Note {
    /// A cross reference (`\x`, `\ex`); the others are footnotes.
    pub fn is_cross_reference(&self) -> bool {
        matches!(self.marker.as_str(), "x" | "ex")
    }
}

/// The markers that open a note.
pub(crate) fn is_note_marker(m: &str) -> bool {
    matches!(m, "f" | "fe" | "ef" | "x" | "ex")
}

/// A structural block of a chapter in source order. Headings are their own objects (P3b).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A paragraph or poetry line (`p`, `m`, `q`, `q1`, `q2`, `b`, `li`, ...), its marker and runs.
    Para { marker: String, runs: Vec<Run> },
    /// A section heading or related line (`s`, `s1`..`s5`, `ms`, `mr`, `r`, `sp`, `d`), its marker and text.
    Heading { marker: String, text: String },
}

/// `\s`, `\s1`..`\s5`, `\ms`, `\mr`, `\r`, `\sr`, `\sp`: DOC's HTML gives these a `div.sectionhead-N`
/// or similar and (as built) nests them in the previous verse's span.
pub fn is_heading_marker(m: &str) -> bool {
    let base = m.trim_end_matches(|c: char| c.is_ascii_digit());
    matches!(base, "s" | "ms" | "mr" | "r" | "sr" | "sp" | "d" | "cd")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterModel {
    /// The chapter number onion read; 0 when the `\c` designator is malformed (`\c 12b`).
    pub number: u32,
    /// The designator as written.
    pub label: String,
    pub verses: Vec<VerseModel>,
    /// Text of a `\d` title (verse 0's slot), when the chapter has one.
    pub title: Option<String>,
    /// the chapter's source has a `\p` paragraph (DOC's HTML then wraps the chapter's verses in one `<p>`)
    pub has_p: bool,
    /// The chapter's paragraphs and headings in source order (P3b), for renderers that keep the
    /// structure; built from onion's USJ.
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Headers {
    pub h: Option<String>,
    pub mt: Option<String>,
    pub toc1: Option<String>,
    pub toc2: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UsfmModel {
    pub book: String,
    pub headers: Headers,
    pub chapters: Vec<ChapterModel>,
    /// onion lint findings: code name to count (kebab-case names as kitchen publishes them), every code.
    pub lint: BTreeMap<String, u32>,
    /// The observations of the lint codes DOC reports (`source_findings::SHIPPED`), each with its place (chapter, verse, line) and kitchen's own English sentence,
    /// in the order of the text. DOC does not repair the source: these say what the source has, and the text is not changed.
    pub lint_hits: Vec<Hit>,
    pub bytes: usize,
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// DOC's `extract_usfm_frontmatter` patterns: the marker's value is the rest of its line, up to
/// a following backslash marker; the marker must be followed by a space or tab.
fn header_value(front: &str, marker: &str) -> Option<String> {
    let needle = format!("\\{marker}");
    let mut from = 0;
    while let Some(i) = front[from..].find(&needle) {
        let at = from + i + needle.len();
        from = at;
        let rest = &front[at..];
        let mut chars = rest.chars();
        match chars.next() {
            Some(' ' | '\t') => {}
            _ => continue,
        }
        let after_ws = rest.trim_start_matches([' ', '\t']);
        let line = after_ws.split('\n').next().unwrap_or("");
        // lazy `(.*?)(?=\s+\\|\n|$)`: stop at whitespace followed by a backslash
        let mut end = line.len();
        let bytes = line.as_bytes();
        let mut j = 0;
        while j < bytes.len() {
            if bytes[j].is_ascii_whitespace() {
                let mut k = j;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b'\\' {
                    end = j;
                    break;
                }
                j = k;
            } else {
                j += 1;
            }
        }
        let v = line[..end].trim();
        return Some(v.to_string());
    }
    None
}

/// DOC's reading of a verse designator: the leading `N` or `N-M`, and the rest.
fn split_designator(label: &str) -> (String, &str) {
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).map(char::len_utf8).sum::<usize>();
    let a = digits(label);
    if a == 0 {
        return (String::new(), label);
    }
    let mut end = a;
    if label[a..].starts_with('-') {
        let b = digits(&label[a + 1..]);
        if b > 0 {
            end = a + 1 + b;
        }
    }
    (label[..end].to_string(), &label[end..])
}

/// Parse one book's USFM text with the kitchen-gap workarounds on.
pub fn parse_book(source: &str) -> UsfmModel {
    parse_book_with(source, &Gaps::default())
}

/// onion's USJ drops a whitespace-only run between two character markers (`\\w a\\w* \\w b\\w*` is `a`, `b`: no space between), so the
/// runs of a verse written with a `\\w` word entry on nearly every word (fr f10) would read `AbrahamengendraIsaac`. A group of two or
/// more text runs in a row is put back as the mask reads the same piece of the verse (the spaces as the source has them: the text
/// DOC's Python leaves after `clean_chapter_html` unwraps the word entries): the group is replaced by the verse segment whose words
/// are exactly the group's, and left alone when there is none. A verse whose text is one run is never touched.
fn respace_runs(blocks: &mut [Block], verses: &[VerseModel]) {
    fn squeeze(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }
    let mut current: Option<&VerseModel> = None;
    for b in blocks {
        let Block::Para { runs, .. } = b else { continue };
        let mut out: Vec<Run> = Vec::with_capacity(runs.len());
        let mut i = 0;
        while i < runs.len() {
            if let Run::Verse(l) = &runs[i] {
                current = verses.iter().find(|v| v.label == *l).or(current);
                out.push(runs[i].clone());
                i += 1;
                continue;
            }
            let mut j = i;
            while j < runs.len() && matches!(runs[j], Run::Text(_)) {
                j += 1;
            }
            if j - i < 2 {
                out.push(runs[i].clone());
                i += 1;
                continue;
            }
            let group: Vec<&str> = runs[i..j].iter().filter_map(|r| if let Run::Text(t) = r { Some(t.as_str()) } else { None }).collect();
            let words = squeeze(&group.concat());
            let found = current.and_then(|v| v.segments.iter().find(|s| squeeze(&s.text) == words));
            match found {
                Some(seg) => {
                    let trailing = group.last().is_some_and(|t| t.ends_with(char::is_whitespace));
                    out.push(Run::Text(if trailing { format!("{} ", seg.text) } else { seg.text.clone() }));
                }
                None => out.extend(runs[i..j].iter().cloned()),
            }
            i = j;
        }
        *runs = out;
    }
}

/// The chapter blocks from onion's USJ, one entry per `\c` in source order.
fn usj_blocks(bytes: &[u8], tokens: &[usfm_onion::Token], tree: &usfm_onion::cst::Cst) -> Vec<Vec<Block>> {
    use serde_json::Value;
    /// The text of a USJ node and everything inside it, in order.
    fn flat(node: &Value, out: &mut String) {
        match node {
            Value::String(t) => out.push_str(t),
            Value::Object(o) => {
                if let Some(Value::Array(c)) = o.get("content") {
                    for n in c {
                        flat(n, out);
                    }
                }
            }
            _ => {}
        }
    }
    /// A note node: its marker, caller and one part per character marker directly inside it (text outside a character marker is a part with no marker).
    fn note_of(o: &serde_json::Map<String, Value>) -> Note {
        let marker = o.get("marker").and_then(Value::as_str).unwrap_or("f").to_string();
        let caller = o.get("caller").and_then(Value::as_str).unwrap_or("").to_string();
        let mut parts: Vec<NotePart> = Vec::new();
        if let Some(Value::Array(c)) = o.get("content") {
            for n in c {
                let (m, mut text) = match n {
                    Value::Object(co) => (co.get("marker").and_then(Value::as_str).unwrap_or("").to_string(), String::new()),
                    _ => (String::new(), String::new()),
                };
                flat(n, &mut text);
                if !text.is_empty() {
                    parts.push(NotePart { marker: m, text });
                }
            }
        }
        Note { marker, caller, parts }
    }
    fn runs(node: &Value, out: &mut Vec<Run>) {
        match node {
            Value::String(t) => {
                if !t.is_empty() {
                    out.push(Run::Text(t.clone()));
                }
            }
            Value::Object(o) => {
                let ty = o.get("type").and_then(Value::as_str).unwrap_or("");
                if ty == "verse" {
                    out.push(Run::Verse(o.get("number").and_then(Value::as_str).unwrap_or("").to_string()));
                    return;
                }
                if ty == "note" || o.get("marker").and_then(Value::as_str).is_some_and(is_note_marker) {
                    out.push(Run::Note(note_of(o)));
                    return;
                }
                if let Some(Value::Array(c)) = o.get("content") {
                    for n in c {
                        runs(n, out);
                    }
                }
            }
            _ => {}
        }
    }
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(&usj(bytes, tokens, tree)) else { return Vec::new() };
    let mut chapters: Vec<Vec<Block>> = Vec::new();
    let mut seen_chapter = false;
    if let Some(Value::Array(content)) = root.get("content") {
        for node in content {
            // onion's USJ floats verses and text that follow an empty heading paragraph (`\s5`) at the
            // top level: they continue the current paragraph (marker ""), no paragraph break
            let floating = match node {
                Value::String(_) => true,
                Value::Object(o) => matches!(o.get("type").and_then(Value::as_str), Some("verse" | "char" | "note")),
                _ => false,
            };
            if floating && seen_chapter {
                let mut rs = Vec::new();
                runs(node, &mut rs);
                if let Some(last) = chapters.last_mut() {
                    match last.last_mut() {
                        Some(Block::Para { marker, runs: r }) if marker.is_empty() => r.extend(rs),
                        _ => last.push(Block::Para { marker: String::new(), runs: rs }),
                    }
                }
                continue;
            }
            let Value::Object(o) = node else { continue };
            match o.get("type").and_then(Value::as_str) {
                Some("chapter") => {
                    chapters.push(Vec::new());
                    seen_chapter = true;
                }
                Some("para") if seen_chapter => {
                    let marker = o.get("marker").and_then(Value::as_str).unwrap_or("").to_string();
                    let mut rs = Vec::new();
                    if let Some(Value::Array(c)) = o.get("content") {
                        for n in c {
                            runs(n, &mut rs);
                        }
                    }
                    let Some(last) = chapters.last_mut() else { continue };
                    if is_heading_marker(&marker) {
                        // onion nests the verses that follow a heading (`\s5` chunk markers especially) in
                        // the heading's own paragraph: the heading text is what comes before the first
                        // verse; what follows is body text, a continuation ("" marker: no paragraph break)
                        let cut = rs.iter().position(|r| matches!(r, Run::Verse(_))).unwrap_or(rs.len());
                        let rest = rs.split_off(cut);
                        let text = rs.iter().filter_map(|r| if let Run::Text(t) = r { Some(t.as_str()) } else { None }).collect::<Vec<_>>().join(" ");
                        last.push(Block::Heading { marker, text: collapse(&text) });
                        if !rest.is_empty() {
                            last.push(Block::Para { marker: String::new(), runs: rest });
                        }
                    } else {
                        last.push(Block::Para { marker, runs: rs });
                    }
                }
                _ => {}
            }
        }
    }
    chapters
}

/// Parse one book's USFM text, with the kitchen-gap workarounds chosen by `gaps`.
pub fn parse_book_with(source: &str, gaps: &Gaps) -> UsfmModel {
    let bytes = source.as_bytes();
    let tokens = lex(source);
    let tree = cst::build(&tokens);
    let table = toc(bytes, &tokens);
    let masked = mask(bytes, &tokens, &tree, &kitchen_gaps::verse_filter(gaps));
    let masked_text = masked.text(bytes);
    let mut blocks_by_chapter = usj_blocks(bytes, &tokens, &tree).into_iter();

    let mut model = UsfmModel { bytes: bytes.len(), ..Default::default() };
    model.book = String::from_utf8_lossy(&table.book).trim_matches('\0').to_string();

    // front matter: chapter row 0
    if let Some(row0) = table.chapters.first() {
        let front = &source[row0.start as usize..row0.end as usize];
        model.headers = Headers {
            h: header_value(front, "h"),
            mt: header_value(front, "mt"),
            toc1: header_value(front, "toc1"),
            toc2: header_value(front, "toc2"),
        };
    }

    let slice = |from: u32, to: u32| -> String { kitchen_gaps::verse_text(&masked, &masked_text, from, to) };
    // every line-starting marker in the book, in source order, with its name
    let line_markers: Vec<(u32, String)> = tokens
        .iter()
        .filter(|t| matches!(t.kind(), usfm_onion::TokenKind::Marker { .. }))
        .filter_map(|t| {
            let raw = source.get(t.start as usize..t.start as usize + usize::from(t.len))?;
            let name = raw.trim().trim_start_matches('\\').trim_start_matches('+').to_string();
            starts_line(&name).then_some((t.start, name))
        })
        .collect();

    for (ci, row) in table.chapters.iter().enumerate().skip(1) {
        let verses_here: Vec<_> = table.verses.iter().filter(|v| usize::from(v.chapter) == usize::from(row.number) && v.at >= row.start && v.at < row.end).collect();
        let mut verses = Vec::with_capacity(verses_here.len());
        for (i, v) in verses_here.iter().enumerate() {
            let end = verses_here.get(i + 1).map_or(row.end, |n| n.at);
            let label = source[v.label_start as usize..v.label_end as usize].trim().to_string();
            let text = slice(v.at, end);
            let (label_doc, rest) = split_designator(&label);
            let text_doc = if rest.is_empty() { text.clone() } else if text.is_empty() { rest.to_string() } else { format!("{rest} {text}") };
            // the pieces: cut at each line-starting marker inside the verse; the first piece takes the paragraph in force at the verse
            let first_marker = line_markers.iter().rev().find(|(at, _)| *at < v.at).map(|(_, n)| n.clone()).unwrap_or_default();
            let mut segments: Vec<Segment> = Vec::new();
            let mut from = v.at;
            let mut marker = first_marker;
            let inside: Vec<&(u32, String)> = line_markers.iter().filter(|(at, _)| *at > v.at && *at < end).collect();
            for (at, name) in inside.iter().map(|m| (m.0, m.1.as_str())).chain(std::iter::once((end, ""))) {
                let piece = slice(from, at);
                if !piece.is_empty() {
                    segments.push(Segment { marker: marker.clone(), text: piece });
                }
                from = at;
                marker = name.to_string();
            }
            verses.push(VerseModel { glued: !rest.is_empty(), label_doc, label, first: v.first, last: v.last, text, text_doc, headings_after: Vec::new(), segments, note_pieces: Vec::new() });
        }
        let title = table.titles.iter().find(|t| t.at >= row.start && t.at < row.end).map(|t| collapse(&source[t.at as usize..t.end as usize]));
        let label = source[row.label_start as usize..row.label_end as usize].trim().to_string();
        let _ = ci;
        let body = &source[row.start as usize..row.end as usize];
        let has_p = body.lines().any(|l| {
            let t = l.trim_start();
            t.starts_with("\\p") && t[2..].chars().next().is_none_or(char::is_whitespace)
        });
        let mut blocks = blocks_by_chapter.next().unwrap_or_default();
        respace_runs(&mut blocks, &verses);
        let cuts = crate::notes::verse_pieces(&blocks, &verses);
        for (v, pieces) in verses.iter_mut().zip(cuts) {
            v.note_pieces = pieces;
        }
        // headings stay separate objects; remember which verse each follows (D34's as-built glue)
        let mut vi: Option<usize> = None;
        // a heading with no verse after it in the chapter (`\s` just before the next `\c`) belongs to the next
        // chapter: DOC does not glue it onto the last verse, and neither does the model
        let last_verse_block = blocks.iter().rposition(|b| matches!(b, Block::Para { runs, .. } if runs.iter().any(|r| matches!(r, Run::Verse(_)))));
        for (bi, b) in blocks.iter().enumerate() {
            match b {
                Block::Para { runs, .. } => {
                    for r in runs {
                        if let Run::Verse(l) = r {
                            vi = verses.iter().position(|v: &VerseModel| v.label == *l).or(vi);
                        }
                    }
                }
                Block::Heading { marker, text } => {
                    // measured against DOC (P3b): the sidecar nests `\s`/`\s1`..`\s5` in the previous verse;
                    // `\d`, `\ms`, `\mr`, `\r`, `\sp` it keeps outside the verse
                    let glued_by_doc = marker.trim_end_matches(|c: char| c.is_ascii_digit()) == "s";
                    if let (Some(i), false, true, true) = (vi, text.is_empty(), glued_by_doc, last_verse_block.is_some_and(|l| bi < l)) {
                        verses[i].headings_after.push(text.clone());
                    }
                }
            }
        }
        model.chapters.push(ChapterModel { number: u32::from(row.number), label, verses, title, has_p, blocks });
    }

    let report = lint(bytes, &tokens, &tree);
    // the line starts, built when the first reportable observation needs one
    let mut line_starts: Option<Vec<usize>> = None;
    for o in &report.observations {
        let row = o.code.row();
        *model.lint.entry(row.name.to_string()).or_default() += 1;
        if !source_findings::is_shipped(row.name) {
            continue;
        }
        // a code gated by the declared `\usfm` version says nothing; the formatter's channel is never reported
        let source_severity = match row.severity_at(report.declared_version) {
            Some(LintSeverity::Error) => SourceSeverity::Error,
            Some(LintSeverity::Warning) => SourceSeverity::Warning,
            Some(LintSeverity::Info | LintSeverity::Hint) => SourceSeverity::Info,
            Some(LintSeverity::Form) | None => continue,
        };
        let Some(anchor) = tokens.get(o.anchor as usize) else { continue };
        if row.name == "unknown-marker" && !source_findings::unknown_marker_matters(source, anchor.start as usize, usize::from(anchor.len)) {
            continue;
        }
        let marker_text = |i: u32| -> String {
            tokens.get(i as usize).and_then(|t| source.get(t.start as usize..t.start as usize + usize::from(t.len))).unwrap_or("").trim().to_string()
        };
        let second = if o.second == NO_TOKEN { String::new() } else { marker_text(o.second) };
        let message = row.template.replace("{anchor}", &marker_text(o.anchor)).replace("{second}", &second).replace("{aux}", &o.aux.to_string());
        let sid = table.locate(anchor.start);
        let starts = line_starts.get_or_insert_with(|| {
            let mut v = vec![0];
            v.extend(source.match_indices('\n').map(|(i, _)| i + 1));
            v
        });
        let line = u32::try_from(starts.partition_point(|s| *s <= anchor.start as usize)).unwrap_or(u32::MAX);
        model.lint_hits.push(Hit {
            code: row.name.to_string(),
            producer: Producer::Kitchen,
            source_severity,
            chapter: u32::from(sid.chapter),
            first: u32::from(sid.first),
            last: u32::from(sid.last),
            line,
            byte: anchor.start,
            message,
        });
    }
    model
}

/// Findings a caller returns with the book (never silent loss): one per lint code with its count,
/// plus the structural facts DOC's sidecar path turns into empty chapters or crashes.
pub fn findings(model: &UsfmModel, lang: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    if model.book.is_empty() {
        out.push(Finding::new(FindingCode::UsfmBookIdMissing, Severity::Info).lang(lang));
    }
    for ch in &model.chapters {
        if ch.number == 0 {
            out.push(Finding::new(FindingCode::UsfmChapterNumberMalformed, Severity::Warning).lang(lang).detail(format!("\\c {}", ch.label)));
        } else if ch.verses.is_empty() {
            out.push(Finding::new(FindingCode::UsfmChapterEmpty, Severity::Warning).lang(lang).chapter(ch.number));
        }
    }
    for (code, n) in &model.lint {
        // the noisy structural codes are reported once per book as counts, never per occurrence
        out.push(Finding::new(FindingCode::UsfmLint, Severity::Info).lang(lang).detail(format!("{code} x{n}")));
    }
    // KITCHEN-GAP[G4]: the lint kitchen does not have
    let glued: BTreeMap<u32, Vec<String>> = model
        .chapters
        .iter()
        .filter_map(|c| {
            let g: Vec<String> = c.verses.iter().filter(|v| v.glued).map(|v| v.label.clone()).collect();
            if g.is_empty() { None } else { Some((c.number, g)) }
        })
        .collect();
    out.extend(kitchen_gaps::glued_designator_findings(&glued, lang));
    out
}

// ---------------------------------------------------------------------------------
// DOC's HTML shape, from the model (what `clean_chapter_html` / `split_into_verses` leave)
// ---------------------------------------------------------------------------------

fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `re.sub(r"\s*-\s*", "-", s)`
fn tighten_hyphens(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        // leftmost match: the run of spaces before a hyphen, the hyphen, the spaces after
        let mut j = i;
        while j < cs.len() && py_space(cs[j]) {
            j += 1;
        }
        if j < cs.len() && cs[j] == '-' {
            let mut k = j + 1;
            while k < cs.len() && py_space(cs[k]) {
                k += 1;
            }
            out.push('-');
            i = k;
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

/// `re.sub(r"\s+([,;.])", r"\1", s)`
fn no_space_before_punct(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        if py_space(cs[i]) {
            let mut j = i;
            while j < cs.len() && py_space(cs[j]) {
                j += 1;
            }
            if j < cs.len() && matches!(cs[j], ',' | ';' | '.') {
                out.push(cs[j]);
                i = j + 1;
                continue;
            }
            out.extend(cs[i..j].iter());
            i = j;
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

/// `re.sub(r"([,;])(?!\d)(?!\s)", r"\1 ", s)`
fn space_after_comma(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    for (i, c) in cs.iter().enumerate() {
        out.push(*c);
        if matches!(c, ',' | ';') {
            // (?!\d)(?!\s): holds at the end of the string as well
            let next = cs.get(i + 1);
            if next.is_none_or(|n| !n.is_ascii_digit() && !py_space(*n)) {
                out.push(' ');
            }
        }
    }
    out
}

/// `re.sub(r"'\s*", "'", s)`
fn tighten_apostrophes(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        out.push(cs[i]);
        if cs[i] == '\'' {
            i += 1;
            while i < cs.len() && py_space(cs[i]) {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

/// DOC's `_normalize_verse_interior` for one caller-free run of text (`parsing.py:1459-1476`).
pub fn doc_interior(text: &str) -> String {
    // `\n+` to space, strip, `  +` to one space (Python `str.strip()` strips whitespace)
    let mut s = String::with_capacity(text.len());
    let mut prev_nl = false;
    for c in text.chars() {
        if c == '\n' {
            if !prev_nl {
                s.push(' ');
            }
            prev_nl = true;
        } else {
            prev_nl = false;
            s.push(c);
        }
    }
    let s = s.trim_matches(py_space).to_string();
    let mut collapsed = String::with_capacity(s.len());
    let mut run = 0;
    for c in s.chars() {
        if c == ' ' {
            run += 1;
            if run <= 1 {
                collapsed.push(c);
            }
        } else {
            run = 0;
            collapsed.push(c);
        }
    }
    let s = tighten_hyphens(&collapsed);
    let s = no_space_before_punct(&s);
    let s = space_after_comma(&s);
    tighten_apostrophes(&s)
}

pub(crate) fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `USFMChapter.verses[label]` for a verse with no markup of its own: `<span class="verse">`,
/// the normalised text on its own line, `</span>` (the versemarker `<sup>` is removed, as
/// `split_into_verses` does).
pub fn verse_html(text: &str) -> String {
    format!("<span class=\"verse\">\n{}\n</span>", escape(&doc_interior(text)))
}

/// `USFMChapter.content` for a chapter of plain prose (no poetry, headings or notes): what the
/// sidecar and `clean_chapter_html` leave. Anything with markup of its own needs the mapping
/// pass from USJ (see the report): this is the part that does not.
pub fn chapter_html_plain(number: u32, verses: &[VerseModel], has_p: bool) -> String {
    let mut out = format!("<div class=\"chapter\">\n<span class=\"chaptermarker\">{number}</span>\n{}", if has_p { "<p>\n" } else { "" });
    for v in verses {
        out.push_str(&format!("<span class=\"verse\">\n<sup class=\"versemarker\">{}</sup>{}\n</span>\n", escape(&v.label_doc), escape(&doc_interior(&v.text_doc))));
    }
    out.push_str(if has_p { "</p>\n</div>\n" } else { "</div>\n" });
    out
}
