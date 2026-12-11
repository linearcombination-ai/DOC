//! What is wrong with the source text, as findings (captain, 2026-12-08: DOC does NOT repair USFM, in any app; it only surfaces what is actually in the source).
//!
//! The text of a book reaches the parser as the source has it. Three kinds of observation are kept, each with its place (book, chapter, verse, line):
//!
//! * **kitchen's lint** (`usfm_onion::lint`, scripture-kitchen v0.1.29): every observation carries a token index that `Toc::locate` turns into chapter and verse;
//!   `usfm.rs` keeps the located observations of the codes in [`SHIPPED`] in `UsfmModel::lint_hits`, with kitchen's own code name, severity and English sentence
//!   (its template, filled in). Nothing is invented: a code that is not in the list is only counted (`UsfmModel::lint`), and a code that is silent by decision
//!   (the missing-verse and versification checks) is in [`NOT_SHIPPED`] with its reason.
//! * **DOC's own detectors** (`source_detect.rs`), only for what kitchen's lint does not report and a reader of the document sees: a verse number glued to the
//!   first word, bare verse numbers, a chapter with text and no verse markers, HTML tags, merge-conflict lines. Separate codes, kitchen-style names.
//! * nothing else. The text is never changed; there is no repair here, no mode, no setting.
//!
//! [`findings_json`] turns them into the records of the document's findings file (`<key>.findings.json`), **one per (resource, book, code)** with the count, the
//! chapters and up to [`MAX_SAMPLES`] samples (a Bible gives at most one record per code and book, never thousands). Document findings are free-text codes in
//! that file (`docs/L10N.md`, "Findings of the source text"): the contract (`doc-contract`) and the read endpoints' counts (`X-Doc-Findings`, `/findings/...`)
//! are not touched, because those endpoints never read a book's text. A source problem is not a DOC failure: the displayed `severity` is capped at `warning`
//! (kitchen's own is kept in `source_severity`), and `origin` says `source`.

use serde_json::{json, Value};

use crate::usfm::UsfmModel;

/// The tool whose lint produced the kitchen observations (the pin of `scripts/fetch-kitchen.sh`; a test keeps the two equal).
pub const KITCHEN_TOOL: &str = "scripture-kitchen";
pub const KITCHEN_VERSION: &str = "v0.1.29";
/// `producer` of a record made from kitchen's lint, and of one made by DOC's own detectors.
pub const KITCHEN_PRODUCER: &str = "kitchen/onion";
pub const DOC_PRODUCER: &str = "doc/usfm";
/// Samples kept in a record, and chapters named in it.
pub const MAX_SAMPLES: usize = 3;
pub const MAX_CHAPTERS: usize = 12;

/// The kitchen lint codes DOC reports: the ones that point at an effect a reader of the document can see (a verse run into the previous one, a verse
/// without its number, a chapter or verse repeated or out of order, a note that is not closed: the text after it is printed in the note, not in the verse). Everything else is counted, not reported.
pub const SHIPPED: &[&str] = &[
    "unknown-marker",
    "designator-malformed",
    "verse-without-designator",
    "chapter-without-designator",
    "chapter-duplicate",
    "chapter-out-of-order",
    "chapter-gap",
    "verse-duplicate",
    "verse-out-of-order",
    "unclosed-note",
];

/// Every other kitchen code and why it is not reported (a test makes sure every code of the pinned kitchen is in one list or the other, so a kitchen upgrade that
/// adds a code forces this decision). `silent by decision` = the captain's call: missing-verse and versification checks are silent by default.
pub const NOT_SHIPPED: &[(&str, &str)] = &[
    ("verse-gap", "silent by decision: missing verses are not reported (modern Bibles omit verses on purpose, e.g. Matthew 17:21); the chapter shows the verses it has"),
    ("missing-verse-one", "silent by decision: a chapter that starts at verse 2 is a missing-verse check"),
    ("chapter-ends-early", "silent by decision: versification check (needs a scheme; DOC passes none)"),
    ("verse-beyond-scheme", "silent by decision: versification check (needs a scheme; DOC passes none)"),
    ("unclosed-char", "no effect on the verse text a reader gets (character styles are not printed)"),
    ("unclosed-at-eof", "no effect on the document"),
    ("unterminated-container", "no effect on the document"),
    ("unterminated-milestone", "no effect on the document"),
    ("orphan-closer", "no effect on the document"),
    ("orphan-terminator", "no effect on the document"),
    ("orphan-container-end", "no effect on the document"),
    ("content-outside-sidebar-rule", "no effect on the document"),
    ("nested-spelling-misuse", "no effect on the document"),
    ("missing-paragraph", "noise: Writer chunks have no paragraph marker (196 of 204 listed repositories); the text is printed as it is"),
    ("ca-cp-placement", "no effect on the document"),
    ("va-vp-placement", "no effect on the document"),
    ("marker-out-of-band", "no effect on the document"),
    ("paragraph-before-first-chapter", "no effect on the document"),
    ("verse-before-first-chapter", "rare; the verse is kept in the introduction and the book has no chapter-less verse a reader looks for"),
    ("missing-chapter", "rare; the document has no chapters to print"),
    ("missing-id", "no effect on the document (the book code comes from the request)"),
    ("duplicate-id", "no effect on the document"),
    ("duplicate-usfm", "no effect on the document"),
    ("book-code-unknown", "no effect on the document (the book code comes from the request)"),
    ("book-code-not-uppercase", "no effect on the document"),
    ("caller-shape", "no effect on the document"),
    ("numbering-mix", "no effect on the document"),
    ("marker-not-ws-preceded", "formatter code: layout of the source file only"),
    ("delimiter-shape", "formatter code: layout of the source file only"),
    ("delimiter-surplus", "formatter code: layout of the source file only (70 of 204 listed repositories)"),
    ("empty-paragraph", "formatter code: layout of the source file only"),
    ("attr-trailing-form-deprecated", "attribute and version codes: no effect on the document"),
    ("attr-both-lists", "attribute and version codes: no effect on the document"),
    ("attr-terminator-mismatch", "attribute and version codes: no effect on the document"),
    ("attr-pipe-hint", "attribute and version codes: no effect on the document"),
    ("attr-unknown-name", "attribute and version codes: no effect on the document"),
    ("attr-malformed", "attribute and version codes: no effect on the document"),
    ("attr-required-if", "attribute and version codes: no effect on the document"),
    ("deprecated-marker", "attribute and version codes: no effect on the document"),
    ("deprecated-attribute", "attribute and version codes: no effect on the document"),
    // the formatter's own channel: `lint` never reports these (kitchen's `Severity::Form`)
    ("remove-marker", "formatter channel: never reported by the lint"),
    ("bridge-empty-verses", "formatter channel: never reported by the lint"),
    ("dedupe-verse-number", "formatter channel: never reported by the lint"),
    ("block-marker-own-line", "formatter channel: never reported by the lint"),
    ("char-marker-line-join", "formatter channel: never reported by the lint"),
    ("collapse-blank-lines", "formatter channel: never reported by the lint"),
    ("normalize-newlines", "formatter channel: never reported by the lint"),
    ("trim-text-edges", "formatter channel: never reported by the lint"),
    ("delimiter-single", "formatter channel: never reported by the lint"),
    ("designator-ws-single", "formatter channel: never reported by the lint"),
    ("marker-ws-at-line-start", "formatter channel: never reported by the lint"),
];

/// The codes of DOC's own detectors (`source_detect.rs`), in kitchen's naming style, so that a later merge of any of them into kitchen renames nothing.
pub const DOC_CODES: &[&str] = &["verse-number-glued", "verse-number-bare", "chapter-without-verse-markers", "html-in-text", "merge-conflict-marker"];

/// Kitchen's `unknown-marker` fires for every marker it does not know, and most of them are harmless: unfoldingWord's chunk marker `\s5` alone is 102,281 hits in
/// 528 of the 660 books of ten clean Bibles. It is reported only for the markers that swallow the start of a verse, which is the effect a reader sees (the verse's
/// text runs on into the previous verse): `\2 text`, `\13.text` (a number where `\v 2` belongs), `\v3` (no space), `\V 2` and `\n 2`. `at..at+len` is the marker's
/// token in `source`.
pub fn unknown_marker_matters(source: &str, at: usize, len: usize) -> bool {
    let Some(token) = source.get(at..at.saturating_add(len)) else { return false };
    let name = token.trim().trim_start_matches('\\');
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    if let Some(rest) = name.strip_prefix('v') {
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            return true;
        }
    }
    if name == "V" {
        return true;
    }
    // `\n 2`: a verse marker typed as `\n` (the real markers `\nb`, `\nd`, ... are other names)
    name == "n" && source.get(at + len..).is_some_and(|rest| rest.trim_start().starts_with(|c: char| c.is_ascii_digit()))
}

pub fn is_shipped(code: &str) -> bool {
    SHIPPED.contains(&code)
}

/// How bad the source says a thing is: kitchen's own severity for its codes (its `hint` counts as `info`), `warning` for DOC's detectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceSeverity {
    Info,
    Warning,
    Error,
}

impl SourceSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceSeverity::Info => "info",
            SourceSeverity::Warning => "warning",
            SourceSeverity::Error => "error",
        }
    }

    /// What the findings file shows: never above `warning` (a problem in the source is not a failure of DOC).
    pub fn displayed(self) -> &'static str {
        match self {
            SourceSeverity::Info => "info",
            SourceSeverity::Warning | SourceSeverity::Error => "warning",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Producer {
    Kitchen,
    Doc,
}

impl Producer {
    pub fn as_str(self) -> &'static str {
        match self {
            Producer::Kitchen => KITCHEN_PRODUCER,
            Producer::Doc => DOC_PRODUCER,
        }
    }
}

/// One observation about the source, placed. `first` and `last` are the verse numbers of the verse it is in (`0`: no verse, the place is the chapter); `line` is a
/// line of the text the parser was given (for a Writer repository that is the stitched text, so chapter and verse are the locator and the line is a hint).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub code: String,
    pub producer: Producer,
    pub source_severity: SourceSeverity,
    pub chapter: u32,
    pub first: u32,
    pub last: u32,
    pub line: u32,
    pub byte: u32,
    /// The sentence: kitchen's English template for its codes, DOC's own for the others. Names the place's marker, never a tool.
    pub message: String,
}

/// Every observation about `source` that is worth reporting: kitchen's (from the model) and DOC's own detectors', in the order of the text.
pub fn hits(source: &str, model: &UsfmModel) -> Vec<Hit> {
    let mut all: Vec<Hit> = model.lint_hits.clone();
    all.extend(crate::source_detect::detect(source, model));
    all.sort_by_key(|h| h.byte);
    all
}

/// The hits of one code in one book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub code: String,
    pub producer: Producer,
    /// The highest severity among the hits.
    pub source_severity: SourceSeverity,
    pub hits: Vec<Hit>,
}

/// The hits grouped by code, in the order the codes first appear in the text.
pub fn groups(all: Vec<Hit>) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for h in all {
        match out.iter_mut().find(|g| g.code == h.code) {
            Some(g) => {
                g.source_severity = g.source_severity.max(h.source_severity);
                g.hits.push(h);
            }
            None => out.push(Group { code: h.code.clone(), producer: h.producer, source_severity: h.source_severity, hits: vec![h] }),
        }
    }
    out
}

/// Where a record is about: the request's language, the resource type, the book and, when known, the repository.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub lang: &'a str,
    pub resource: &'a str,
    pub repo: Option<&'a str>,
    pub book: &'a str,
}

/// The source line the byte is in, trimmed and cut to 60 characters (a sample of what the source has there).
pub fn line_text(source: &str, byte: u32) -> String {
    let at = (byte as usize).min(source.len());
    let at = (0..=at).rev().find(|i| source.is_char_boundary(*i)).unwrap_or(0);
    let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = source[at..].find('\n').map_or(source.len(), |i| at + i);
    let line = source[start..end].trim();
    // U+E000 is the gap the verse layer puts before and after a note (`doc_verse::source::NOTE_GAP`); it is not in the source
    line.chars().filter(|c| *c != '\u{e000}').take(60).collect()
}

fn place(chapter: u32, first: u32, last: u32) -> String {
    match (chapter, first, last) {
        (0, 0, _) => String::new(),
        (c, 0, _) => c.to_string(),
        (c, f, l) if l > f => format!("{c}:{f}-{l}"),
        (c, f, _) => format!("{c}:{f}"),
    }
}

fn sample(source: &str, h: &Hit) -> Value {
    let mut v = json!({"chapter": h.chapter, "line": h.line, "message": h.message, "text": line_text(source, h.byte)});
    if h.first > 0 {
        v["verse"] = json!(h.first);
        if h.last > h.first {
            v["verse_last"] = json!(h.last);
        }
    }
    v
}

/// One record of the findings file for one group (see the module's text).
pub fn record(source: &str, g: &Group, ctx: &Context<'_>) -> Value {
    let first = &g.hits[0];
    let count = g.hits.len();
    let mut chapters: Vec<u32> = Vec::new();
    for h in &g.hits {
        if h.chapter > 0 && !chapters.contains(&h.chapter) {
            chapters.push(h.chapter);
        }
    }
    let chapters_total = chapters.len();
    chapters.truncate(MAX_CHAPTERS);
    let at = place(first.chapter, first.first, first.last);
    let mut text = format!("{} \u{b7} {}{} \u{b7} {}", g.code, ctx.book.to_uppercase(), if at.is_empty() { String::new() } else { format!(" {at}") }, first.message);
    if count > 1 {
        text.push_str(&format!(" \u{b7} {count} in this book"));
    }
    let (tool, version) = match g.producer {
        Producer::Kitchen => (KITCHEN_TOOL, KITCHEN_VERSION.to_string()),
        Producer::Doc => ("doc-usfm", env!("CARGO_PKG_VERSION").to_string()),
    };
    let mut v = json!({
        "code": g.code,
        "producer": g.producer.as_str(),
        "severity": g.source_severity.displayed(),
        "source_severity": g.source_severity.as_str(),
        "origin": "source",
        "lang": ctx.lang,
        "resource": ctx.resource,
        "book": ctx.book,
        "chapter": first.chapter,
        "line": first.line,
        "count": count,
        "chapters": chapters,
        "samples": g.hits.iter().take(MAX_SAMPLES).map(|h| sample(source, h)).collect::<Vec<_>>(),
        "message": text,
        "detail": text,
        "tool": {"name": tool, "version": version},
    });
    if let Some(repo) = ctx.repo {
        v["repo"] = json!(repo);
    }
    if first.first > 0 {
        v["verse"] = json!(first.first);
        if first.last > first.first {
            v["verse_last"] = json!(first.last);
        }
    }
    if chapters_total > MAX_CHAPTERS {
        v["chapters_total"] = json!(chapters_total);
    }
    v
}

/// The findings file's records about one book's source text: one per code. `source` is the text exactly as the parser was given it, `model` what the parser made of it.
pub fn findings_json(source: &str, model: &UsfmModel, ctx: &Context<'_>) -> Vec<Value> {
    groups(hits(source, model)).iter().map(|g| record(source, g, ctx)).collect()
}
