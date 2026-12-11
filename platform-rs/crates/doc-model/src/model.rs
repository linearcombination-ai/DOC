//! The typed-book seam: what DOC's parsers hand to the interleavers, and what the
//! interleavers hand back. All of it is plain data (serde), so the core is JSON in,
//! JSON out.
//!
//! Stage-1 defects made unrepresentable here:
//! * D1 (verse key padding): [`VerseLabel`] is parsed once at the boundary, so "01"
//!   and "1" are the same [`VerseKey`] (the as-built string comparison is kept behind
//!   `BugCompat::verse_key_padding`).
//! * D7 (`KeyError`/unknown book): [`BookCode`] only exists for canon books; an
//!   unknown code fails at the boundary, not three calls later.

use serde::{Deserialize, Serialize};

use crate::tables;

/// A canon book, as an index into [`tables::BOOKS`] (so `Ord` is canonical order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BookCode(u8);

impl BookCode {
    pub fn parse(code: &str) -> Option<BookCode> {
        tables::BOOKS
            .iter()
            .position(|(c, _, _)| *c == code)
            .and_then(|i| u8::try_from(i).ok())
            .map(BookCode)
    }
    pub fn as_str(self) -> &'static str {
        tables::BOOKS[usize::from(self.0)].0
    }
    pub fn english_name(self) -> &'static str {
        tables::BOOKS[usize::from(self.0)].1
    }
    /// The chapter count of the book in kitchen's `ulb` numbering (the English one DOC's books follow), from `doc_books`.
    pub fn chapter_count(self) -> u32 {
        tables::BOOKS[usize::from(self.0)].2
    }
}

impl TryFrom<String> for BookCode {
    type Error = String;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        BookCode::parse(&value).ok_or_else(|| format!("{value} is not a valid book code"))
    }
}
impl Serialize for BookCode {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}
impl<'de> Deserialize<'de> for BookCode {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        BookCode::try_from(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}

impl Direction {
    pub fn is_rtl(self) -> bool {
        self == Direction::Rtl
    }
}

/// A verse label parsed once. `raw` keeps the producer's text for as-built equality.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerseLabel {
    pub raw: String,
    pub key: VerseKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerseKey {
    Single(u32),
    /// A verse bridge such as `16-17`.
    Span(u32, u32),
    Other(String),
}

impl VerseLabel {
    pub fn parse(raw: &str) -> VerseLabel {
        let trimmed = raw.trim();
        let number = |s: &str| -> Option<u32> {
            if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
                s.parse().ok()
            } else {
                None
            }
        };
        let key = if let Some(n) = number(trimmed) {
            VerseKey::Single(n)
        } else if let Some((Some(a), Some(b))) = trimmed.split_once('-').map(|(a, b)| (number(a), number(b))) {
            VerseKey::Span(a, b)
        } else {
            VerseKey::Other(trimmed.to_string())
        };
        VerseLabel { raw: raw.to_string(), key }
    }
    /// Label equality: the as-built string comparison, or the parsed key.
    pub fn matches(&self, other: &VerseLabel, as_built_string_keys: bool) -> bool {
        if as_built_string_keys {
            self.raw == other.raw
        } else {
            self.key == other.key
        }
    }
}

/// One verse: label plus HTML, and the verse's own notes (footnotes and cross references) as HTML when it has any. JSON form `["01", "<p>..."]`, or `["01", "<p>...", "<p>notes"]`
/// for a verse with notes: a verse layout prints them under the verse as a part of their own, so the words found in the verse (Translation Words) are the verse's, not the notes'.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(from = "VerseWire", into = "VerseWire")]
pub struct Verse {
    pub label: VerseLabel,
    pub html: String,
    /// The HTML of the verse's notes; empty for a verse with none (the common case, and the two-element JSON form).
    pub notes: String,
}

/// The JSON forms of a [`Verse`]: a pair, or a triple when the verse has notes.
#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum VerseWire {
    Plain(String, String),
    WithNotes(String, String, String),
}
impl From<Verse> for VerseWire {
    fn from(v: Verse) -> Self {
        if v.notes.is_empty() {
            VerseWire::Plain(v.label.raw, v.html)
        } else {
            VerseWire::WithNotes(v.label.raw, v.html, v.notes)
        }
    }
}
impl From<VerseWire> for Verse {
    fn from(w: VerseWire) -> Self {
        match w {
            VerseWire::Plain(raw, html) => Verse { label: VerseLabel::parse(&raw), html, notes: String::new() },
            VerseWire::WithNotes(raw, html, notes) => Verse { label: VerseLabel::parse(&raw), html, notes },
        }
    }
}
impl From<(String, String)> for Verse {
    fn from((raw, html): (String, String)) -> Self {
        Verse { label: VerseLabel::parse(&raw), html, notes: String::new() }
    }
}

/// Chapters in the producer's insertion order (DOC's `dict[int, ...]`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct Chapters<T>(pub Vec<(u32, T)>);

impl<T> Chapters<T> {
    pub fn get(&self, n: u32) -> Option<&T> {
        self.0.iter().find(|(k, _)| *k == n).map(|(_, v)| v)
    }
    pub fn contains(&self, n: u32) -> bool {
        self.0.iter().any(|(k, _)| *k == n)
    }
    pub fn iter(&self) -> impl Iterator<Item = &(u32, T)> {
        self.0.iter()
    }
    pub fn numbers(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.iter().map(|(k, _)| *k)
    }
}
impl<T> Default for Chapters<T> {
    fn default() -> Self {
        Chapters(Vec::new())
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct UsfmChapter {
    pub content: String,
    /// `None` when USFM conversion failed for the chapter (DOC: `verses=None`).
    pub verses: Option<Vec<Verse>>,
    /// The note about a problem in the source text that a reader of this chapter sees (verses run together, no verse numbers, verses missing, repeated or out of order): the
    /// HTML of one quiet paragraph (`p.verse-notice`), written by the job when the findings setting is on. The interleaver puts it in a part of its own at the start of the
    /// chapter, after the section's heading and before the chapter's text, so the text itself (and what Translation Words are found in it) is untouched. Absent: no note.
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct UsfmBook {
    pub lang_code: String,
    #[serde(default)]
    pub lang_name: String,
    #[serde(default)]
    pub localized_lang_name: String,
    pub book_code: BookCode,
    pub national_book_name: String,
    pub resource_type_name: String,
    /// The resource type's code (`tn`, `ulb`): what a section heading is classified by (the name is words, and will be in the document's language). Empty when the
    /// producer of the book did not say; [`Part::resource_heading`] then finds the code from the English name. Written out with the book: the books reach the core as
    /// JSON the pipeline makes by serialising them, and a code left out there is found again only for the English names (a heading in another language then
    /// classifies nothing, and its Translation Words list or notes are left without the look).
    #[serde(default)]
    pub resource_type: String,
    #[serde(default)]
    pub lang_direction: Direction,
    pub chapters: Chapters<UsfmChapter>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, Default)]
pub struct NoteChapter {
    #[serde(default)]
    pub intro_html: String,
    #[serde(default)]
    pub verses: Vec<Verse>,
}

/// Translation Notes, Condensed Translation Notes and Translation Questions share a
/// shape (TQ has no intros).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct NoteBook {
    pub lang_code: String,
    #[serde(default)]
    pub lang_name: String,
    pub book_code: BookCode,
    pub resource_type_name: String,
    /// The resource type's code (`tn`, `ulb`): what a section heading is classified by (the name is words, and will be in the document's language). Empty when the
    /// producer of the book did not say; [`Part::resource_heading`] then finds the code from the English name. Written out with the book: the books reach the core as
    /// JSON the pipeline makes by serialising them, and a code left out there is found again only for the English names (a heading in another language then
    /// classifies nothing, and its Translation Words list or notes are left without the look).
    #[serde(default)]
    pub resource_type: String,
    #[serde(default)]
    pub lang_direction: Direction,
    #[serde(default)]
    pub book_intro: String,
    pub chapters: Chapters<NoteChapter>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct TwEntry {
    pub localized_word: String,
    pub path: String,
    pub content: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct TwBook {
    pub lang_code: String,
    #[serde(default)]
    pub lang_name: String,
    pub resource_type_name: String,
    /// The resource type's code (`tn`, `ulb`): what a section heading is classified by (the name is words, and will be in the document's language). Empty when the
    /// producer of the book did not say; [`Part::resource_heading`] then finds the code from the English name. Written out with the book: the books reach the core as
    /// JSON the pipeline makes by serialising them, and a code left out there is found again only for the English names (a heading in another language then
    /// classifies nothing, and its Translation Words list or notes are left without the look).
    #[serde(default)]
    pub resource_type: String,
    #[serde(default)]
    pub lang_direction: Direction,
    pub name_content_pairs: Vec<TwEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct BcChapter {
    pub commentary: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct BcBook {
    pub lang_code: String,
    #[serde(default)]
    pub lang_name: String,
    pub book_code: BookCode,
    pub resource_type_name: String,
    /// The resource type's code (`tn`, `ulb`): what a section heading is classified by (the name is words, and will be in the document's language). Empty when the
    /// producer of the book did not say; [`Part::resource_heading`] then finds the code from the English name. Written out with the book: the books reach the core as
    /// JSON the pipeline makes by serialising them, and a code left out there is found again only for the English names (a heading in another language then
    /// classifies nothing, and its Translation Words list or notes are left without the look).
    #[serde(default)]
    pub resource_type: String,
    #[serde(default)]
    pub lang_direction: Direction,
    #[serde(default)]
    pub book_intro: String,
    pub chapters: Chapters<BcChapter>,
}

/// The six lists DOC's `parsing.books` returns (request order preserved).
#[derive(Clone, Debug, Deserialize, Default)]
pub struct Books {
    #[serde(default)]
    pub usfm: Vec<UsfmBook>,
    /// Scripture read only to choose the Translation Words definitions of `include_used` when the request asks for the words and for no scripture of their language (the chosen
    /// books' text, not printed): kept out of every interleaver, the title and the notices that read `usfm`.
    #[serde(default)]
    pub usfm_for_filter: Vec<UsfmBook>,
    #[serde(default)]
    pub tn: Vec<NoteBook>,
    #[serde(default)]
    pub tnc: Vec<NoteBook>,
    #[serde(default)]
    pub tq: Vec<NoteBook>,
    #[serde(default)]
    pub tw: Vec<TwBook>,
    #[serde(default)]
    pub bc: Vec<BcBook>,
}

/// DOC's `DocumentPart`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Part {
    pub content: String,
    pub is_rtl: bool,
    pub add_page_break: bool,
    /// The language and (lower-case) book code the part was made for, set by the interleaver and written only when the caller asks for it
    /// (`tag_scope`): the docx writer names the book of each language in the running header from it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book: Option<String>,
    /// For a resource's section heading (`<h1 class='book-name'>`): the code of the resource type it heads (`tn`, `bc`, `tw`, `ulb`), so the look classifies the
    /// section by id and not by the words of the heading. In-process only: never written out.
    #[serde(skip)]
    pub resource_type: Option<String>,
}

impl Part {
    pub fn new(content: impl Into<String>, is_rtl: bool) -> Part {
        Part {
            content: content.into(),
            is_rtl,
            add_page_break: false,
            lang: None,
            book: None,
            resource_type: None,
        }
    }
    /// The heading of a resource's section: `content` is the heading as written, `resource_type` the code of the type it heads (empty if the book
    /// did not carry it: the code is then found from the English `name`, one place for the old inputs), `name` the heading's words.
    pub fn resource_heading(content: impl Into<String>, resource_type: &str, name: &str, is_rtl: bool) -> Part {
        let code = if resource_type.is_empty() { doc_l10n::resource_type_code(name).unwrap_or_default().to_string() } else { resource_type.to_string() };
        let mut p = Part::new(content, is_rtl);
        p.resource_type = (!code.is_empty()).then_some(code);
        p
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// What a shell may show, log or ignore. The first renderer ignores them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCode {
    /// A requested (language, type, book) had no repository (reported by the shell).
    UnresolvedRequest,
    /// A requested resource produced no book object although the lookup succeeded.
    RequestedResourceAbsent,
    UsfmChapterEmpty,
    /// Secondary USFM lacks a chapter the primary has (DOC: `KeyError` in blo/bvo).
    SecondaryChapterMissing,
    /// A language has 0 or 3+ USFM books for a book: as built, scripture is dropped.
    UsfmArityUnsupported,
    /// Notes verse labels that match no USFM verse label (D1, bridges, versification).
    NotesNeverMatched,
    /// Notes (TN/TNC/TQ) have a chapter that USFM lacks, in a verse strategy.
    NotesChapterWithoutScripture,
    /// A source chapter number beyond the book's chapter count (`BookCode::chapter_count`).
    ChapterBeyondTable,
    /// `national_book_name` equals the English name for a non-English language.
    BookNameLooksEnglish,
    /// `include_used` was chosen but no text of the chosen books could be read (none is part of the request and no repository or file of one was found): all definitions kept.
    TwUsedWordsWithoutScripture,
    /// A TN cross-reference could not become a working link: the note's resource was not
    /// requested, or the note file does not exist. It is printed as plain text.
    XrefTargetMissing,
    /// A cross-reference link (a Translation Notes reference to another note, a Translation Words link in a note) points at a target the finished
    /// document does not have (the note or the word is not in the document, or was dropped by the interleave strategy); it is printed as plain text.
    /// One finding per language and resource type of the target (`tn`, `tw`) with `count` and a few `samples`.
    XrefDeadInOutput,
    /// The USFM parser (onion) reported a defect class in the book (detail: kitchen's lint code and count).
    UsfmLint,
    /// A `\c` designator is malformed (`\c 12b`): the chapter has no usable number.
    UsfmChapterNumberMalformed,
    /// The book has no `\id` (DOC's Writer assembly never writes one).
    UsfmBookIdMissing,
    /// A verse number is written glued to the verse text (`\v 14Ɖeka`): the designator and the first
    /// word cannot be told apart by a parser. (P3b adapter lint, see `doc-canon::kitchen_gaps`.)
    UsfmVerseNumberGlued,
    /// D36 repair: a verse was inferred from a bare number in a chapter that has no `\v` (detail: chapter:verse).
    UsfmVerseInferred,
    /// D36: a chapter without `\v` has numbers that might be verse numbers but the pattern is ambiguous; the text is kept as written.
    UsfmVersesAmbiguous,
    /// The Translation Words rule in force cannot segment this script (Thai, Khmer, Lao, Myanmar write
    /// no spaces between words); matches may be missing or spurious. P3b: attached whenever kitchen's
    /// `words/1` (the default rule) is applied to such a language.
    TwWordRuleNoSpaceScript,
}

/// The class of a resource title that starts a page (`<h1 class="resource-title page-break-before">`, the Translation Words definitions block of the Proposed look): the Word
/// writer gives its paragraph `w:pageBreakBefore`, the PDF's stylesheet `break-before: page`. The two writers carry the value once more (they depend on no stage); a test pins them equal.
pub const PAGE_BREAK_CLASS: &str = "page-break-before";
/// CSS class carried by every working cross-reference link (one selector switches them all).
pub const XREF_CLASS: &str = "doc-xref";
/// The print rule for cross-reference links (captain, 2026-11-25: printed links carry no
/// underline and no color; toner). It is in DOC's own HTML and in the PDF's look; in the docx the
/// writer does not give these links the hyperlink character style.
pub const XREF_PRINT_CSS: &str = "a.doc-xref, a.doc-xref:visited { color: inherit; text-decoration: none; }";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub code: FindingCode,
    pub severity: Severity,
    pub lang: Option<String>,
    pub book: Option<String>,
    pub chapter: Option<u32>,
    pub resource: Option<String>,
    pub detail: Option<String>,
    /// How many things the finding stands for (written only by a finding that counts: one finding per language and resource type, not one per item).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// A few of them, as they read in the document (written only when there are some).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<String>,
}

impl Finding {
    pub fn new(code: FindingCode, severity: Severity) -> Finding {
        Finding { code, severity, lang: None, book: None, chapter: None, resource: None, detail: None, count: None, samples: Vec::new() }
    }
    pub fn counted(mut self, count: u32, samples: Vec<String>) -> Finding {
        self.count = Some(count);
        self.samples = samples;
        self
    }
    pub fn lang(mut self, v: &str) -> Finding {
        self.lang = Some(v.to_string());
        self
    }
    pub fn book(mut self, v: BookCode) -> Finding {
        self.book = Some(v.as_str().to_string());
        self
    }
    pub fn chapter(mut self, v: u32) -> Finding {
        self.chapter = Some(v);
        self
    }
    pub fn resource(mut self, v: &str) -> Finding {
        self.resource = Some(v.to_string());
        self
    }
    pub fn detail(mut self, v: impl Into<String>) -> Finding {
        self.detail = Some(v.into());
        self
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Output {
    pub parts: Vec<Part>,
    pub findings: Vec<Finding>,
}

#[cfg(test)]
mod part_tests {
    use super::*;

    #[test]
    fn a_resource_heading_carries_the_code_it_was_given_or_finds_it_from_the_english_name() {
        assert_eq!(Part::resource_heading("<h1>x</h1>", "tn", "Anything", false).resource_type.as_deref(), Some("tn"));
        assert_eq!(Part::resource_heading("<h1>x</h1>", "", "Translation Notes", false).resource_type.as_deref(), Some("tn"));
        assert_eq!(Part::resource_heading("<h1>x</h1>", "", "Condensed Translation Notes", false).resource_type.as_deref(), Some("tn-condensed"));
        assert_eq!(Part::resource_heading("<h1>x</h1>", "", "Notas de traducci\u{f3}n", false).resource_type, None);
        assert_eq!(Part::new("x", false).resource_type, None);
    }

    /// The code is in-process only: a part is written out exactly as before.
    #[test]
    fn the_code_is_never_serialized() {
        let p = Part::resource_heading("<h1>x</h1>", "tn", "Translation Notes", false);
        let v = serde_json::to_value(&p).unwrap_or_default();
        assert_eq!(v, serde_json::json!({"content": "<h1>x</h1>", "is_rtl": false, "add_page_break": false}));
    }

    /// The books go to the core as the JSON the pipeline makes by serialising them: the code must be in it, or a section whose heading is not in English
    /// (Mots de traduction) is classified as nothing and its word list is dropped (regression of the l10n stage 2 change; fr and id Matthew, 2026-12-04).
    #[test]
    fn a_book_is_written_out_with_the_code_of_its_resource_type() {
        let tw = TwBook { lang_code: "fr".into(), lang_name: String::new(), resource_type_name: "Mots de traduction".into(), resource_type: "tw".into(), lang_direction: Direction::default(), name_content_pairs: vec![] };
        assert_eq!(serde_json::to_value(&tw).unwrap_or_default()["resource_type"], "tw");
        let back: TwBook = serde_json::from_value(serde_json::to_value(&tw).unwrap_or_default()).unwrap_or_else(|_| tw.clone());
        assert_eq!(back, tw);
        let note = NoteBook { lang_code: "fr".into(), lang_name: String::new(), book_code: BookCode::parse("mat").unwrap(), resource_type_name: "Notes de traduction".into(), resource_type: "tn".into(), lang_direction: Direction::default(), book_intro: String::new(), chapters: Chapters::default() };
        assert_eq!(serde_json::to_value(&note).unwrap_or_default()["resource_type"], "tn");
        let bc = BcBook { lang_code: "fr".into(), lang_name: String::new(), book_code: BookCode::parse("mat").unwrap(), resource_type_name: "Commentaire biblique".into(), resource_type: "bc".into(), lang_direction: Direction::default(), book_intro: String::new(), chapters: Chapters::default() };
        assert_eq!(serde_json::to_value(&bc).unwrap_or_default()["resource_type"], "bc");
    }
}
