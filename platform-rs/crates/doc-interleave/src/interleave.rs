//! C12 interleave: typed books + validated request -> document parts + findings.
//!
//! A line-by-line port of DOC's `assemble_by_book.py`, `assemble_by_chapter.py` and
//! `assembly_strategy_utils.py` (commit 50de21cd). Every place where the as-built code
//! is defective is guarded by a [`BugCompat`] flag: `BugCompat::as_built()` reproduces
//! DOC's output exactly (for equivalence testing); `BugCompat::fixed()` is the
//! deliberately corrected behaviour.

use serde::{Deserialize, Serialize};

use doc_model::model::*;
use doc_request::request::{Layout, Strategy, TwMode, ValidRequest};
use doc_model::text::{demote_headings_by_one, h1, h2_book, verse_span};
use crate::tw;

/// One flag per as-built defect. `true` = reproduce DOC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BugCompat {
    /// D1: notes verse labels are compared as strings with USFM labels ("01" != "1").
    pub verse_key_padding: bool,
    /// D2: `blo` prints Bible Commentary chapter text twice.
    pub duplicate_bc_commentary: bool,
    /// D7a: zero or 3+ USFM books for a (language, book) means no scripture at all.
    pub three_usfm_drops_scripture: bool,
    /// D7b: a secondary USFM book without the chapter raises `KeyError` (blo, lvo, bvo).
    pub secondary_missing_chapter_error: bool,
    /// D7c: a notes book without the chapter raises `KeyError` in the verse strategies.
    pub notes_missing_chapter_error: bool,
    /// D8a: `blo`/`bvo` take the text direction of the first USFM book for every part.
    pub first_book_direction: bool,
    /// D8b: `blo`/`bvo` iterate chapters `1..BOOK_CHAPTERS[book]` only.
    pub static_chapter_table: bool,
    /// D18: `blo` book intros for Bible Commentary are not heading-demoted and lose `is_rtl`.
    pub blo_bc_intro_quirk: bool,
    /// D31 (P3): the Translation Words matcher uses Python's `\b` (splits inside Khmer, Sinhala
    /// and Indic words, and at apostrophes). Off: UAX #29 word segmentation.
    pub tw_python_word_boundary: bool,
    /// Python's Translation Words are made from Bible text: a language with Translation Words and no Bible book in the request prints none (a request of Translation Words only
    /// is an empty document). Off: in link mode that language gets a page with a heading and the link to its Translation Words (`tw::link_out_parts`); in an include mode the definitions block has the Proposed doc format's look (a title that starts a page, an entry a Heading 2, see `tw::definitions_heading` and `look.rs`), with a Bible and without. On only in the Python-parity set.
    pub tw_without_bible_prints_nothing: bool,
}

impl BugCompat {
    pub fn as_built() -> BugCompat {
        BugCompat {
            verse_key_padding: true,
            duplicate_bc_commentary: true,
            three_usfm_drops_scripture: true,
            secondary_missing_chapter_error: true,
            notes_missing_chapter_error: true,
            first_book_direction: true,
            static_chapter_table: true,
            blo_bc_intro_quirk: true,
            tw_python_word_boundary: true,
            tw_without_bible_prints_nothing: true,
        }
    }
    pub fn fixed() -> BugCompat {
        BugCompat {
            verse_key_padding: false,
            duplicate_bc_commentary: false,
            three_usfm_drops_scripture: false,
            secondary_missing_chapter_error: false,
            notes_missing_chapter_error: false,
            first_book_direction: false,
            static_chapter_table: false,
            blo_bc_intro_quirk: false,
            tw_python_word_boundary: false,
            tw_without_bible_prints_nothing: false,
        }
    }
}

impl Default for BugCompat {
    fn default() -> Self {
        BugCompat::fixed()
    }
}

/// The only failures the core has: where DOC raises, `as_built` raises.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoreError {
    /// DOC: `KeyError: <chapter>`.
    KeyError { chapter: u32 },
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::KeyError { chapter } => write!(f, "KeyError: {chapter}"),
        }
    }
}

type Res<T> = Result<T, CoreError>;

struct Ctx<'a> {
    req: &'a ValidRequest,
    books: &'a Books,
    compat: BugCompat,
    findings: Vec<Finding>,
    rule: &'a dyn doc_model::text::WordRule,
    /// The label set of each language of the request (by its tag as requested): the words of that language's sections. A language with no set here has English labels.
    labels: &'a Labels,
    /// Where each Translation Words entry is used in the document, by language and the entry's name in the ids ([`tw::entry_slugs`]: its file stem unless two folders have one) (an include mode with the Proposed look: the ids of the word links
    /// and the "Used in" paragraphs of the definitions).
    uses: tw::Uses,
}

/// The label sets of a request's languages, by the language tag as the request gives it.
pub type Labels = std::collections::BTreeMap<String, doc_l10n::LabelSet>;

// ------------------------------------------------------------------ lookups

/// `order_usfm_resources`, operator precedence preserved: `(A and B) or C or (D and E) or (F and G)`. The resource is told by its code, not by its display name: the
/// name is in the language of the section and the code is not. (`udb` has no display name: an empty name was how the old test found it, and still is one.)
fn order_usfm<'a>(a: &'a UsfmBook, b: &'a UsfmBook) -> (&'a UsfmBook, &'a UsfmBook) {
    let n = a.resource_type.as_str();
    let swap = (a.lang_code == "fr" && n == "ulb") || n == "udb" || a.resource_type_name.is_empty() || (a.lang_code == "id" && n == "ayt") || (a.lang_code == "pt-br" && n == "blv");
    if swap {
        (b, a)
    } else {
        (a, b)
    }
}

fn unique<T: PartialEq + Clone>(items: impl Iterator<Item = T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

fn collect_lang_codes(
    usfm: &[&UsfmBook],
    tn: &[&NoteBook],
    tnc: &[&NoteBook],
    tq: &[&NoteBook],
    tw: &[&TwBook],
    bc: &[&BcBook],
) -> Vec<String> {
    let all = usfm
        .iter()
        .map(|b| b.lang_code.clone())
        .chain(tn.iter().map(|b| b.lang_code.clone()))
        .chain(tnc.iter().map(|b| b.lang_code.clone()))
        .chain(tq.iter().map(|b| b.lang_code.clone()))
        .chain(tw.iter().map(|b| b.lang_code.clone()))
        .chain(bc.iter().map(|b| b.lang_code.clone()));
    unique(all)
}

impl<'a> Ctx<'a> {
    /// "Chapter N" in the language of the section (its label set when the request has one, else English as it always was).
    fn chapter_label(&self, lang: &str, n: u32) -> String {
        let number = n.to_string();
        match self.labels.get(lang) {
            Some(set) => set.fmt("doc_chapter_label", &[("number", number.as_str().into())]),
            None => doc_l10n::fmt("doc_chapter_label", &[("number", number.as_str().into())]),
        }
    }

    fn all_usfm(&self) -> Vec<&'a UsfmBook> {
        self.books.usfm.iter().collect()
    }
    fn all_tn(&self) -> Vec<&'a NoteBook> {
        self.books.tn.iter().collect()
    }
    fn all_tnc(&self) -> Vec<&'a NoteBook> {
        self.books.tnc.iter().collect()
    }
    fn all_tq(&self) -> Vec<&'a NoteBook> {
        self.books.tq.iter().collect()
    }
    fn all_tw(&self) -> Vec<&'a TwBook> {
        self.books.tw.iter().collect()
    }
    fn all_bc(&self) -> Vec<&'a BcBook> {
        self.books.bc.iter().collect()
    }

    /// `collect_unique_book_codes`: union over USFM, TN, TNC, TQ, BC (not TW), canonical order.
    fn book_codes(&self) -> Vec<BookCode> {
        let mut codes: Vec<BookCode> = Vec::new();
        let push = |codes: &mut Vec<BookCode>, c: BookCode| {
            if !codes.contains(&c) {
                codes.push(c);
            }
        };
        for b in &self.books.usfm {
            push(&mut codes, b.book_code);
        }
        for b in self.books.tn.iter().chain(&self.books.tnc).chain(&self.books.tq) {
            push(&mut codes, b.book_code);
        }
        for b in &self.books.bc {
            push(&mut codes, b.book_code);
        }
        codes.sort();
        codes
    }

    fn lang_codes_all(&self) -> Vec<String> {
        collect_lang_codes(&self.all_usfm(), &self.all_tn(), &self.all_tnc(), &self.all_tq(), &self.all_tw(), &self.all_bc())
    }

    /// The (primary, secondary) USFM pair for a set of candidates, plus an arity finding.
    fn pick_usfm(&mut self, candidates: &[&'a UsfmBook]) -> (Option<&'a UsfmBook>, Option<&'a UsfmBook>) {
        match candidates.len() {
            0 => (None, None),
            1 => (Some(candidates[0]), None),
            2 => {
                let (p, s) = order_usfm(candidates[0], candidates[1]);
                (Some(p), Some(s))
            }
            n => {
                let first = candidates[0];
                self.findings.push(
                    Finding::new(FindingCode::UsfmArityUnsupported, Severity::Warning)
                        .lang(&first.lang_code)
                        .book(first.book_code)
                        .detail(doc_l10n::fmt("finding_usfm_arity_unsupported", &[("count", n.to_string().as_str().into())])),
                );
                if self.compat.three_usfm_drops_scripture {
                    (None, None)
                } else {
                    let (p, s) = order_usfm(candidates[0], candidates[1]);
                    (Some(p), Some(s))
                }
            }
        }
    }

    /// The Translation Words mode the request chose.
    fn tw_mode(&self) -> TwMode {
        self.req.tw_mode
    }

    /// Whether the word links of the lists get ids and the definitions say where the word is used: an include mode with the Proposed look (the Python-parity compat has no
    /// ids, so its documents are what they were, and link mode has no definitions to go back from).
    fn backlinks(&self) -> bool {
        self.req.tw_mode.includes_definitions() && !self.compat.tw_without_bible_prints_nothing
    }

    /// The resource type to put in the ids of `book`'s word links: given only when the document has two Bibles of the language (so the ids of the second differ from the first's).
    fn id_resource_type<'b>(&self, book: &'b UsfmBook) -> Option<&'b str> {
        let two = self.books.usfm.iter().any(|u| u.lang_code == book.lang_code && u.resource_type != book.resource_type);
        two.then_some(book.resource_type.as_str()).filter(|t| !t.is_empty())
    }

    /// The word list of a chapter or verse of `book`, and (with backlinks) the uses it records.
    fn tw_list(&mut self, tw: &TwBook, book: &UsfmBook, chapter: u32, verse: Option<&str>, content: &str) -> Vec<Part> {
        if !self.backlinks() {
            return tw::content_parts(tw, content, self.tw_mode(), self.rule);
        }
        let scope = tw::UseScope { lang: &tw.lang_code, resource_type: self.id_resource_type(book), book: book.book_code, book_name: &book.national_book_name, chapter, verse };
        let (parts, uses) = tw::content_parts_with_uses(tw, content, self.tw_mode(), self.rule, Some(&scope));
        let by_stem = self.uses.entry(tw.lang_code.clone()).or_default();
        for (stem, u) in uses {
            by_stem.entry(stem).or_default().push(u);
        }
        parts
    }

    // -------------------------------------------------- utils (assembly_strategy_utils)

    fn hr_trick(&self) -> Part {
        Part::new("&nbsp;", false)
    }

    fn chapter_commentary(bc: Option<&BcBook>, n: u32) -> String {
        match bc.and_then(|b| b.chapters.get(n)) {
            Some(c) if !c.commentary.is_empty() => c.commentary.clone(),
            _ => String::new(),
        }
    }

    fn tn_chapter_intro(tn: Option<&NoteBook>, n: u32) -> String {
        match tn.and_then(|b| b.chapters.get(n)) {
            Some(c) if !c.intro_html.is_empty() => demote_headings_by_one(&c.intro_html),
            _ => String::new(),
        }
    }

    fn tnc_chapter_intro(&self, tnc: Option<&NoteBook>, n: u32) -> String {
        match tnc.and_then(|b| b.chapters.get(n)) {
            Some(c) if !c.intro_html.is_empty() => {
                demote_headings_by_one(&c.intro_html)
            }
            _ => String::new(),
        }
    }

    /// `tn_chapter_verses` / `tq_chapter_verses` / `tnc_chapter_verses`: all verse
    /// fragments of the chapter in one div; empty string when the chapter is absent.
    fn notes_div(book: Option<&NoteBook>, n: u32) -> String {
        let Some(chapter) = book.and_then(|b| b.chapters.get(n)) else {
            return String::new();
        };
        let joined: String = chapter.verses.iter().map(|v| v.html.as_str()).collect();
        format!("<div>{joined}</div>")
    }

    fn book_intros(
        &self,
        tn: Option<&NoteBook>,
        tnc: Option<&NoteBook>,
        bc: Option<&BcBook>,
        rtl: bool,
        show_tn: bool,
        show_bc: bool,
    ) -> Vec<Part> {
        let mut parts = Vec::new();
        if show_tn {
            for book in [tn, tnc].into_iter().flatten() {
                if !book.book_intro.is_empty() {
                    parts.push(Part::resource_heading(h1(&book.resource_type_name), &book.resource_type, &book.resource_type_name, rtl));
                    parts.push(Part::new(demote_headings_by_one(&book.book_intro), rtl));
                }
            }
        }
        if show_bc {
            if let Some(bc) = bc {
                if !bc.book_intro.is_empty() {
                    parts.push(Part::resource_heading(h1(&bc.resource_type_name), &bc.resource_type, &bc.resource_type_name, rtl));
                    parts.push(Part::new(demote_headings_by_one(&bc.book_intro), rtl));
                }
            }
        }
        parts
    }

    /// `get_book_intros_for_groups` (blo): every language's TN, then TNC, then BC intro.
    fn book_intros_for_groups(
        &self,
        tn: &[&NoteBook],
        tnc: &[&NoteBook],
        bc: &[&BcBook],
        rtl: bool,
        show_tn: bool,
        show_bc: bool,
        h: fn(&str) -> String,
    ) -> Vec<Part> {
        let mut parts = Vec::new();
        if show_tn {
            for b in tn.iter().chain(tnc.iter()) {
                if !b.book_intro.is_empty() {
                    let start = parts.len();
                    parts.push(Part::resource_heading(h(&b.resource_type_name), &b.resource_type, &b.resource_type_name, rtl));
                    parts.push(Part::new(demote_headings_by_one(&b.book_intro), rtl));
                    tag_scope(&mut parts, start, &b.lang_code, b.book_code);
                }
            }
        }
        if show_bc {
            for b in bc {
                if !b.book_intro.is_empty() {
                    let start = parts.len();
                    parts.push(Part::resource_heading(h(&b.resource_type_name), &b.resource_type, &b.resource_type_name, rtl));
                    if self.compat.blo_bc_intro_quirk {
                        // as built: not demoted, and is_rtl is dropped
                        parts.push(Part::new(b.book_intro.clone(), false));
                    } else {
                        parts.push(Part::new(demote_headings_by_one(&b.book_intro), rtl));
                    }
                    tag_scope(&mut parts, start, &b.lang_code, b.book_code);
                }
            }
        }
        parts
    }

    fn chapter_intros(&self, tn: Option<&NoteBook>, tnc: Option<&NoteBook>, n: u32, rtl: bool, show: bool) -> Vec<Part> {
        let mut parts = Vec::new();
        if !show {
            return parts;
        }
        let intro = Self::tn_chapter_intro(tn, n);
        if let (false, Some(tn)) = (intro.is_empty(), tn) {
            parts.push(Part::resource_heading(h1(&tn.resource_type_name), &tn.resource_type, &tn.resource_type_name, rtl));
            parts.push(Part::new(intro, rtl));
        }
        let intro = self.tnc_chapter_intro(tnc, n);
        if let (false, Some(tnc)) = (intro.is_empty(), tnc) {
            parts.push(Part::resource_heading(h1(&tnc.resource_type_name), &tnc.resource_type, &tnc.resource_type_name, rtl));
            parts.push(Part::new(intro, rtl));
        }
        parts
    }

    /// `get_chapter_intros_for_groups` (blo): intros of one language, with BC chapter
    /// commentary always included (no `show_bc_chapter_commentary` in lbo/blo).
    fn chapter_intros_for_groups(
        &self,
        tn: &[&NoteBook],
        tnc: &[&NoteBook],
        bc: &[&BcBook],
        n: u32,
        lang: &str,
        rtl: bool,
    ) -> Vec<Part> {
        let mut parts = Vec::new();
        if self.req.options.show_tn_chapter_intro {
            for b in tn.iter().filter(|b| b.lang_code == lang) {
                let intro = Self::tn_chapter_intro(Some(b), n);
                if !intro.is_empty() {
                    parts.push(Part::resource_heading(h1(&b.resource_type_name), &b.resource_type, &b.resource_type_name, rtl));
                    parts.push(Part::new(intro, rtl));
                }
            }
            for b in tnc.iter().filter(|b| b.lang_code == lang) {
                let intro = self.tnc_chapter_intro(Some(b), n);
                if !intro.is_empty() {
                    parts.push(Part::resource_heading(h1(&b.resource_type_name), &b.resource_type, &b.resource_type_name, rtl));
                    parts.push(Part::new(intro, rtl));
                }
            }
        }
        for b in bc.iter().filter(|b| b.lang_code == lang) {
            let c = Self::chapter_commentary(Some(b), n);
            if !c.is_empty() {
                parts.push(Part::resource_heading(h1(&b.resource_type_name), &b.resource_type, &b.resource_type_name, rtl));
                parts.push(Part::new(c, rtl));
            }
        }
        parts
    }

    fn commentary_parts(&self, bc: Option<&BcBook>, n: u32, rtl: bool) -> Vec<Part> {
        let c = Self::chapter_commentary(bc, n);
        match (c.is_empty(), bc) {
            (false, Some(bc)) => vec![Part::resource_heading(h1(&bc.resource_type_name), &bc.resource_type, &bc.resource_type_name, rtl), Part::new(c, rtl)],
            _ => Vec::new(),
        }
    }

    fn notes_parts(&self, book: Option<&NoteBook>, n: u32, rtl: bool) -> Vec<Part> {
        let div = Self::notes_div(book, n);
        match (div.is_empty(), book) {
            (false, Some(book)) => vec![
                Part::resource_heading(h1(&book.resource_type_name), &book.resource_type, &book.resource_type_name, rtl),
                Part::new(div, rtl),
                self.hr_trick(),
            ],
            _ => Vec::new(),
        }
    }

    fn non_usfm_chapter(
        &self,
        tn: Option<&NoteBook>,
        tnc: Option<&NoteBook>,
        tq: Option<&NoteBook>,
        bc: Option<&BcBook>,
        n: u32,
        rtl: bool,
    ) -> Vec<Part> {
        let mut parts = self.commentary_parts(bc, n, rtl);
        parts.extend(self.notes_parts(tn, n, rtl));
        parts.extend(self.notes_parts(tnc, n, rtl));
        parts.extend(self.notes_parts(tq, n, rtl));
        parts
    }

    /// The section's heading, the chapter's source note when it has one (a part of its own, so the text and the words found in it are untouched), the chapter's text, and the
    /// Translation Words found in the text.
    fn usfm_and_tw(&mut self, book: &UsfmBook, chapter: &UsfmChapter, n: u32, tw: Option<&TwBook>, rtl: bool) -> Vec<Part> {
        let content = chapter.content.as_str();
        let mut parts = vec![Part::resource_heading(h1(&book.resource_type_name), &book.resource_type, &book.resource_type_name, rtl)];
        parts.extend(chapter.note.as_deref().filter(|n| !n.is_empty()).map(|n| Part::new(n, rtl)));
        parts.push(Part::new(content, rtl));
        if let Some(tw) = tw {
            parts.extend(self.tw_list(tw, book, n, None, content));
        }
        parts
    }

    /// `note` is the chapter's source note, given for the first verse of the chapter only: it follows the section's heading and comes before the verse.
    #[allow(clippy::too_many_arguments)]
    fn usfm_and_tw_verse(&mut self, book_name: &str, n: u32, verse_ref: &str, book: &UsfmBook, verse: &Verse, note: Option<&str>, tw: Option<&TwBook>, rtl: bool) -> Vec<Part> {
        let mut parts = vec![Part::new(h1(&format!("{book_name} {n}:{verse_ref}")), rtl), Part::resource_heading(h1(&book.resource_type_name), &book.resource_type, &book.resource_type_name, rtl)];
        parts.extend(note.filter(|n| !n.is_empty()).map(|n| Part::new(n, rtl)));
        parts.push(Part::new(verse_span(&verse.html), rtl));
        // the verse's own footnotes and cross references, under the verse (a part of their own: the Translation Words found in the verse are the verse's)
        if !verse.notes.is_empty() {
            parts.push(Part::new(verse.notes.clone(), rtl));
        }
        let verse = verse.html.as_str();
        if let Some(tw) = tw {
            parts.extend(self.tw_list(tw, book, n, Some(verse_ref), verse));
        }
        parts
    }

    /// `get_non_usfm_resources_verse`: TN, TNC, TQ fragments for one verse label.
    fn non_usfm_verse(
        &mut self,
        tn: Option<&NoteBook>,
        tnc: Option<&NoteBook>,
        tq: Option<&NoteBook>,
        label: &VerseLabel,
        n: u32,
        rtl: bool,
    ) -> Res<Vec<Part>> {
        let mut chapters: Vec<Option<&NoteChapter>> = Vec::new();
        for book in [tn, tnc, tq] {
            match book {
                None => chapters.push(None),
                Some(b) => match b.chapters.get(n) {
                    Some(c) => chapters.push(Some(c)),
                    None if self.compat.notes_missing_chapter_error => return Err(CoreError::KeyError { chapter: n }),
                    None => chapters.push(None),
                },
            }
        }
        let mut parts = Vec::new();
        for (book, chapter) in [tn, tnc, tq].into_iter().zip(chapters) {
            if let (Some(book), Some(chapter)) = (book, chapter) {
                if let Some(v) = chapter.verses.iter().find(|v| v.label.matches(label, self.compat.verse_key_padding)) {
                    parts.push(Part::resource_heading(h1(&book.resource_type_name), &book.resource_type, &book.resource_type_name, rtl));
                    parts.push(Part::new(v.html.clone(), rtl));
                }
            }
        }
        Ok(parts)
    }

    fn note_findings_for_chapter(&mut self, lang: &str, book: BookCode, n: u32, usfm_verses: &[Verse], notes: &[(&str, Option<&NoteBook>)]) {
        for (name, nb) in notes {
            let Some(chapter) = nb.and_then(|b| b.chapters.get(n)) else { continue };
            let unmatched: Vec<&str> = chapter
                .verses
                .iter()
                .filter(|v| !usfm_verses.iter().any(|u| u.label.key == v.label.key))
                .map(|v| v.label.raw.as_str())
                .collect();
            if !unmatched.is_empty() {
                self.findings.push(
                    Finding::new(FindingCode::NotesNeverMatched, Severity::Warning)
                        .lang(lang)
                        .book(book)
                        .chapter(n)
                        .resource(name)
                        .detail(unmatched.join(",")),
                );
            }
        }
    }

    fn usfm_chapter_findings(&mut self, book: &UsfmBook) {
        for (n, c) in book.chapters.iter() {
            if c.content.trim().is_empty() || c.verses.is_none() {
                self.findings.push(
                    Finding::new(FindingCode::UsfmChapterEmpty, Severity::Warning)
                        .lang(&book.lang_code)
                        .book(book.book_code)
                        .chapter(*n)
                        .resource(&book.resource_type_name),
                );
            }
        }
        if book.lang_code != "en" && doc_model::tables::is_english_name_ignore_case(book.book_code.as_str(), book.national_book_name.trim()) {
            self.findings.push(
                Finding::new(FindingCode::BookNameLooksEnglish, Severity::Info)
                    .lang(&book.lang_code)
                    .book(book.book_code)
                    .detail(book.national_book_name.clone()),
            );
        }
    }
}

/// Marks the parts from `start` on that have no scope yet as made for `lang` and `book` (the docx writer names the book in the running header from it).
fn tag_scope(parts: &mut [Part], start: usize, lang: &str, book: BookCode) {
    for p in parts.iter_mut().skip(start).filter(|p| p.lang.is_none()) {
        p.lang = Some(lang.to_string());
        p.book = Some(book.as_str().to_lowercase());
    }
}

// ================================================================== lbo / lvo

fn per_lang_book<'a>(ctx: &mut Ctx<'a>, lang: &str, book: BookCode) -> LangBook<'a> {
    let candidates: Vec<&UsfmBook> = ctx.books.usfm.iter().filter(|b| b.lang_code == lang && b.book_code == book).collect();
    let (usfm, usfm2) = ctx.pick_usfm(&candidates);
    let first_note = |v: &'a [NoteBook]| v.iter().find(|b| b.lang_code == lang && b.book_code == book);
    LangBook {
        usfm,
        usfm2,
        tn: first_note(&ctx.books.tn),
        tnc: first_note(&ctx.books.tnc),
        tq: first_note(&ctx.books.tq),
        tw: ctx.books.tw.iter().find(|b| b.lang_code == lang),
        bc: ctx.books.bc.iter().find(|b| b.lang_code == lang && b.book_code == book),
    }
}

struct LangBook<'a> {
    usfm: Option<&'a UsfmBook>,
    usfm2: Option<&'a UsfmBook>,
    tn: Option<&'a NoteBook>,
    tnc: Option<&'a NoteBook>,
    tq: Option<&'a NoteBook>,
    tw: Option<&'a TwBook>,
    bc: Option<&'a BcBook>,
}

fn by_book(ctx: &mut Ctx, verse: bool) -> Res<Vec<Part>> {
    let mut parts = Vec::new();
    let o = ctx.req.options.clone();
    for lang in ctx.lang_codes_all() {
        for book in ctx.book_codes() {
            let lb = per_lang_book(ctx, &lang, book);
            let start = parts.len();
            if let Some(usfm) = lb.usfm {
                ctx.usfm_chapter_findings(usfm);
                if verse {
                    parts.extend(usfm_by_verse_book(ctx, &lb, usfm)?);
                } else {
                    parts.extend(usfm_by_book(ctx, &lb, usfm)?);
                }
            } else if lb.tn.is_some() || lb.tnc.is_some() {
                parts.extend(tn_by_book(ctx, &lb));
            } else if lb.tq.is_some() {
                parts.extend(tq_by_book(ctx, &lb, o.show_bc_book_intro));
            } else if lb.tw.is_some() || lb.bc.is_some() {
                parts.extend(tw_by_book(ctx, &lb, o.show_bc_book_intro));
            }
            tag_scope(&mut parts, start, &lang, book);
        }
    }
    Ok(parts)
}

fn usfm_by_book(ctx: &mut Ctx, lb: &LangBook, usfm: &UsfmBook) -> Res<Vec<Part>> {
    let o = ctx.req.options.clone();
    let rtl = usfm.lang_direction.is_rtl();
    let mut parts = ctx.book_intros(lb.tn, lb.tnc, lb.bc, rtl, o.show_tn_book_intro, o.show_bc_book_intro);
    if parts.is_empty() {
        parts.push(Part::new(h1(&usfm.national_book_name), rtl));
    }
    for (n, chapter) in usfm.chapters.iter() {
        let n = *n;
        parts.extend(ctx.chapter_intros(lb.tn, lb.tnc, n, rtl, o.show_tn_chapter_intro));
        parts.extend(ctx.usfm_and_tw(usfm, chapter, n, lb.tw, rtl));
        parts.extend(ctx.non_usfm_chapter(lb.tn, lb.tnc, lb.tq, lb.bc, n, rtl));
        if let Some(s) = lb.usfm2 {
            if let Some(c2) = s.chapters.get(n) {
                parts.extend(ctx.usfm_and_tw(s, c2, n, lb.tw, rtl));
            } else {
                ctx.findings.push(
                    Finding::new(FindingCode::SecondaryChapterMissing, Severity::Warning)
                        .lang(&usfm.lang_code)
                        .book(usfm.book_code)
                        .chapter(n)
                        .resource(&s.resource_type_name),
                );
            }
        }
    }
    Ok(parts)
}

fn usfm_by_verse_book(ctx: &mut Ctx, lb: &LangBook, usfm: &UsfmBook) -> Res<Vec<Part>> {
    let o = ctx.req.options.clone();
    let rtl = usfm.lang_direction.is_rtl();
    let mut parts = ctx.book_intros(lb.tn, lb.tnc, lb.bc, rtl, o.show_tn_book_intro, o.show_bc_book_intro);
    for (n, chapter) in usfm.chapters.iter() {
        let n = *n;
        parts.extend(ctx.chapter_intros(lb.tn, lb.tnc, n, rtl, o.show_tn_chapter_intro));
        let Some(verses) = chapter.verses.as_ref().filter(|v| !v.is_empty()) else { continue };
        ctx.note_findings_for_chapter(&usfm.lang_code, usfm.book_code, n, verses, &[("tn", lb.tn), ("tnc", lb.tnc), ("tq", lb.tq)]);
        for (at, verse) in verses.iter().enumerate() {
            parts.extend(ctx.usfm_and_tw_verse(&usfm.national_book_name, n, &verse.label.raw, usfm, verse, chapter.note.as_deref().filter(|_| at == 0), lb.tw, rtl));
            parts.extend(ctx.non_usfm_verse(lb.tn, lb.tnc, lb.tq, &verse.label, n, rtl)?);
            if let Some(s) = lb.usfm2 {
                let Some(c2) = s.chapters.get(n) else {
                    if ctx.compat.secondary_missing_chapter_error {
                        return Err(CoreError::KeyError { chapter: n });
                    }
                    ctx.findings.push(
                        Finding::new(FindingCode::SecondaryChapterMissing, Severity::Warning)
                            .lang(&usfm.lang_code)
                            .book(usfm.book_code)
                            .chapter(n)
                            .resource(&s.resource_type_name),
                    );
                    continue;
                };
                if let Some(v2) = c2.verses.as_ref().and_then(|vs| vs.iter().find(|v| v.label.matches(&verse.label, ctx.compat.verse_key_padding))) {
                    parts.extend(ctx.usfm_and_tw_verse(&s.national_book_name, n, &verse.label.raw, s, v2, c2.note.as_deref().filter(|_| at == 0), lb.tw, rtl));
                }
            }
        }
    }
    Ok(parts)
}

fn tn_by_book(ctx: &mut Ctx, lb: &LangBook) -> Vec<Part> {
    let o = ctx.req.options.clone();
    let Some(tn) = lb.tn else { return Vec::new() };
    let rtl = tn.lang_direction.is_rtl();
    let mut parts = ctx.book_intros(Some(tn), lb.tnc, lb.bc, rtl, o.show_tn_book_intro, o.show_bc_book_intro);
    for n in tn.chapters.numbers() {
        parts.extend(ctx.chapter_intros(Some(tn), lb.tnc, n, rtl, o.show_tn_chapter_intro));
        parts.extend(ctx.non_usfm_chapter(Some(tn), lb.tnc, lb.tq, lb.bc, n, rtl));
    }
    parts
}

fn tq_by_book(ctx: &mut Ctx, lb: &LangBook, show_bc: bool) -> Vec<Part> {
    let Some(tq) = lb.tq else { return Vec::new() };
    let rtl = tq.lang_direction.is_rtl();
    let mut parts = ctx.book_intros(lb.tn, lb.tnc, lb.bc, rtl, false, show_bc);
    for n in tq.chapters.numbers() {
        parts.extend(ctx.chapter_intros(lb.tn, lb.tnc, n, rtl, false));
        parts.extend(ctx.non_usfm_chapter(lb.tn, lb.tnc, Some(tq), lb.bc, n, rtl));
    }
    parts
}

fn tw_by_book(ctx: &mut Ctx, lb: &LangBook, show_bc: bool) -> Vec<Part> {
    let rtl = lb.tw.map(|t| t.lang_direction.is_rtl()).unwrap_or(false);
    let mut parts = ctx.book_intros(lb.tn, lb.tnc, lb.bc, rtl, false, show_bc);
    if let Some(bc) = lb.bc {
        for n in bc.chapters.numbers() {
            parts.extend(ctx.chapter_intros(lb.tn, lb.tnc, n, rtl, false));
            parts.extend(ctx.non_usfm_chapter(lb.tn, lb.tnc, lb.tq, lb.bc, n, rtl));
        }
    }
    parts
}

// ================================================================== blo / bvo

/// The per-book selections `filter_books_by_book_code` makes.
struct BookSel<'a> {
    usfm: Vec<&'a UsfmBook>,
    tn: Vec<&'a NoteBook>,
    tnc: Vec<&'a NoteBook>,
    tq: Vec<&'a NoteBook>,
    bc: Vec<&'a BcBook>,
}

fn select_book<'a>(ctx: &Ctx<'a>, book: BookCode) -> BookSel<'a> {
    BookSel {
        usfm: ctx.books.usfm.iter().filter(|b| b.book_code == book).collect(),
        tn: ctx.books.tn.iter().filter(|b| b.book_code == book).collect(),
        tnc: ctx.books.tnc.iter().filter(|b| b.book_code == book).collect(),
        tq: ctx.books.tq.iter().filter(|b| b.book_code == book).collect(),
        bc: ctx.books.bc.iter().filter(|b| b.book_code == book).collect(),
    }
}

fn chapter_range(ctx: &mut Ctx, book: BookCode, sel: &BookSel) -> u32 {
    let table = book.chapter_count();
    let present = sel
        .usfm
        .iter()
        .flat_map(|b| b.chapters.numbers())
        .chain(sel.tn.iter().chain(&sel.tnc).chain(&sel.tq).flat_map(|b| b.chapters.numbers()))
        .chain(sel.bc.iter().flat_map(|b| b.chapters.numbers()))
        .max()
        .unwrap_or(0);
    if present > table {
        ctx.findings.push(
            Finding::new(FindingCode::ChapterBeyondTable, Severity::Warning)
                .book(book)
                .chapter(present)
                .detail(doc_l10n::fmt("finding_chapter_beyond_table", &[("table", table.to_string().as_str().into())])),
        );
    }
    if ctx.compat.static_chapter_table {
        table
    } else {
        table.max(present)
    }
}

fn first_dir(sel: &BookSel) -> bool {
    sel.usfm.first().map(|b| b.lang_direction.is_rtl()).unwrap_or(false)
}

/// Direction a language's parts get: the first USFM book's (as built) or the language's own.
fn lang_rtl(ctx: &Ctx, sel: &BookSel, lang: &str) -> bool {
    if ctx.compat.first_book_direction {
        return first_dir(sel);
    }
    let own = sel
        .usfm
        .iter()
        .find(|b| b.lang_code == lang)
        .map(|b| b.lang_direction)
        .or_else(|| sel.tn.iter().chain(&sel.tnc).chain(&sel.tq).find(|b| b.lang_code == lang).map(|b| b.lang_direction))
        .or_else(|| sel.bc.iter().find(|b| b.lang_code == lang).map(|b| b.lang_direction));
    own.map(Direction::is_rtl).unwrap_or(false)
}

fn by_chapter(ctx: &mut Ctx, verse: bool) -> Res<Vec<Part>> {
    let mut parts = Vec::new();
    if verse {
        if ctx.books.usfm.is_empty() {
            return by_chapter(ctx, false);
        }
        if ctx.req.layout != Layout::OneColumn {
            return Ok(parts);
        }
    }
    for book in ctx.book_codes() {
        let sel = select_book(ctx, book);
        if !sel.usfm.is_empty() {
            if verse {
                parts.extend(usfm_by_verse_chapter(ctx, book, &sel)?);
            } else {
                parts.extend(usfm_by_chapter(ctx, book, &sel)?);
            }
        } else if verse {
            // as built: with USFM present for other books, a USFM-less book emits nothing
        } else if !sel.tn.is_empty() || !sel.tnc.is_empty() {
            parts.extend(tn_by_chapter(ctx, book, &sel));
        } else if !sel.tq.is_empty() {
            parts.extend(tq_by_chapter(ctx, book, &sel));
        } else if !ctx.books.tw.is_empty() || !sel.bc.is_empty() {
            parts.extend(tw_by_chapter(ctx, &sel));
        }
    }
    Ok(parts)
}

/// Per-language USFM pair inside a book (blo/bvo select from the book's USFM list).
fn lang_usfm<'a>(ctx: &mut Ctx<'a>, sel: &BookSel<'a>, lang: &str) -> (Option<&'a UsfmBook>, Option<&'a UsfmBook>) {
    let candidates: Vec<&UsfmBook> = sel.usfm.iter().copied().filter(|b| b.lang_code == lang).collect();
    ctx.pick_usfm(&candidates)
}

fn usfm_by_chapter<'a>(ctx: &mut Ctx<'a>, book: BookCode, sel: &BookSel<'a>) -> Res<Vec<Part>> {
    let o = ctx.req.options.clone();
    let num_chapters = chapter_range(ctx, book, sel);
    for b in &sel.usfm {
        ctx.usfm_chapter_findings(b);
    }
    let all_tw = ctx.all_tw();
    let lang_codes = collect_lang_codes(&sel.usfm, &sel.tn, &sel.tnc, &sel.tq, &all_tw, &sel.bc);
    let group_rtl = first_dir(sel);
    let mut parts = ctx.book_intros_for_groups(&sel.tn, &sel.tnc, &sel.bc, group_rtl, o.show_tn_book_intro, o.show_bc_book_intro, h2_book_resource);
    // lang -> (primary, secondary) is chapter independent; resolve once so findings are not repeated
    let mut picks: Vec<(String, Option<&UsfmBook>, Option<&UsfmBook>, Option<&TwBook>, bool)> = Vec::new();
    for lang in &lang_codes {
        let (p, s) = lang_usfm(ctx, sel, lang);
        let tw = ctx.books.tw.iter().find(|t| t.lang_code == *lang);
        picks.push((lang.clone(), p, s, tw, lang_rtl(ctx, sel, lang)));
    }
    for n in 1..=num_chapters {
        for (lang, usfm, usfm2, tw, rtl) in &picks {
            let rtl = *rtl;
            let start = parts.len();
            if let Some(usfm) = usfm {
                parts.push(Part::new(h2_book(&usfm.national_book_name), rtl));
                if let Some(c) = usfm.chapters.get(n) {
                    parts.extend(ctx.usfm_and_tw(usfm, c, n, *tw, rtl));
                }
            }
            parts.extend(ctx.chapter_intros_for_groups(&sel.tn, &sel.tnc, &sel.bc, n, lang, rtl));
            if ctx.compat.duplicate_bc_commentary {
                for bc in sel.bc.iter().filter(|b| b.lang_code == *lang) {
                    parts.extend(ctx.commentary_parts(Some(bc), n, rtl));
                }
            }
            for tn in sel.tn.iter().filter(|b| b.lang_code == *lang) {
                parts.extend(ctx.notes_parts(Some(tn), n, rtl));
            }
            for tnc in sel.tnc.iter().filter(|b| b.lang_code == *lang) {
                parts.extend(ctx.notes_parts(Some(tnc), n, rtl));
            }
            for tq in sel.tq.iter().filter(|b| b.lang_code == *lang) {
                parts.extend(ctx.notes_parts(Some(tq), n, rtl));
            }
            if let Some(s) = usfm2 {
                match s.chapters.get(n) {
                    Some(c) => parts.extend(ctx.usfm_and_tw(s, c, n, *tw, rtl)),
                    None if ctx.compat.secondary_missing_chapter_error => return Err(CoreError::KeyError { chapter: n }),
                    None => ctx.findings.push(
                        Finding::new(FindingCode::SecondaryChapterMissing, Severity::Warning)
                            .lang(lang)
                            .book(book)
                            .chapter(n)
                            .resource(&s.resource_type_name),
                    ),
                }
            }
            tag_scope(&mut parts, start, lang, book);
        }
    }
    Ok(parts)
}

fn h2_book_resource(name: &str) -> String {
    // blo's group intros use `<h2 class='book-name'>` (BOOK_NAME_FMT_STR) is NOT used for
    // intro headings: DOC passes RESOURCE_TYPE_NAME_FMT_STR (h1) in the group helpers.
    h1(name)
}

fn tn_by_chapter(ctx: &mut Ctx, book: BookCode, sel: &BookSel) -> Vec<Part> {
    let o = ctx.req.options.clone();
    let num_chapters = chapter_range(ctx, book, sel);
    let all_tw = ctx.all_tw();
    let lang_codes = collect_lang_codes(&sel.usfm, &sel.tn, &sel.tnc, &sel.tq, &all_tw, &sel.bc);
    let tn_rtl = sel.tn.first().map(|b| b.lang_direction.is_rtl()).unwrap_or(false);
    let tnc_rtl = sel.tnc.first().map(|b| b.lang_direction.is_rtl()).unwrap_or(false);
    let group_rtl = tn_rtl || tnc_rtl;
    let mut parts = ctx.book_intros_for_groups(&sel.tn, &sel.tnc, &sel.bc, group_rtl, o.show_tn_book_intro, o.show_bc_book_intro, h2_book_resource);
    for n in 1..=num_chapters {
        for lang in &lang_codes {
            let start = parts.len();
            let rtl = if ctx.compat.first_book_direction { group_rtl } else { lang_rtl(ctx, sel, lang) };
            parts.extend(ctx.chapter_intros_for_groups(&sel.tn, &sel.tnc, &sel.bc, n, lang, rtl));
            for tn in sel.tn.iter().filter(|b| b.lang_code == *lang) {
                parts.extend(ctx.notes_parts(Some(tn), n, rtl));
            }
            for tnc in sel.tnc.iter().filter(|b| b.lang_code == *lang) {
                parts.extend(ctx.notes_parts(Some(tnc), n, rtl));
            }
            for tq in sel.tq.iter().filter(|b| b.lang_code == *lang) {
                parts.extend(ctx.notes_parts(Some(tq), n, rtl));
            }
            tag_scope(&mut parts, start, lang, book);
        }
    }
    parts
}

fn tq_by_chapter(ctx: &mut Ctx, book: BookCode, sel: &BookSel) -> Vec<Part> {
    let num_chapters = chapter_range(ctx, book, sel);
    let all_tw = ctx.all_tw();
    let lang_codes = collect_lang_codes(&sel.usfm, &sel.tn, &sel.tnc, &sel.tq, &all_tw, &sel.bc);
    let group_rtl = sel.tq.first().map(|b| b.lang_direction.is_rtl()).unwrap_or(false);
    let mut parts = Vec::new();
    for n in 1..=num_chapters {
        for lang in &lang_codes {
            let start = parts.len();
            let rtl = if ctx.compat.first_book_direction { group_rtl } else { lang_rtl(ctx, sel, lang) };
            parts.push(Part::new(ctx.chapter_label(lang, n), rtl));
            for bc in sel.bc.iter().filter(|b| b.lang_code == *lang) {
                parts.extend(ctx.commentary_parts(Some(bc), n, rtl));
            }
            for tq in sel.tq.iter().filter(|b| b.lang_code == *lang) {
                parts.extend(ctx.notes_parts(Some(tq), n, rtl));
            }
            tag_scope(&mut parts, start, lang, book);
        }
    }
    parts
}

fn tw_by_chapter(ctx: &mut Ctx, sel: &BookSel) -> Vec<Part> {
    let o = ctx.req.options.clone();
    let rtl = ctx.books.tw.first().map(|t| t.lang_direction.is_rtl()).unwrap_or(false);
    let mut parts = Vec::new();
    for bc in &sel.bc {
        let start = parts.len();
        parts.extend(ctx.book_intros(None, None, Some(bc), rtl, false, o.show_bc_book_intro));
        for n in bc.chapters.numbers() {
            parts.extend(ctx.chapter_intros(None, None, n, rtl, false));
            parts.extend(ctx.non_usfm_chapter(None, None, None, Some(bc), n, rtl));
        }
        tag_scope(&mut parts, start, &bc.lang_code, bc.book_code);
    }
    parts
}

fn usfm_by_verse_chapter<'a>(ctx: &mut Ctx<'a>, book: BookCode, sel: &BookSel<'a>) -> Res<Vec<Part>> {
    let o = ctx.req.options.clone();
    let num_chapters = chapter_range(ctx, book, sel);
    for b in &sel.usfm {
        ctx.usfm_chapter_findings(b);
    }
    let group_rtl = first_dir(sel);
    let mut parts = Vec::new();
    if o.show_tn_book_intro {
        for b in sel.tn.iter().chain(sel.tnc.iter()) {
            if !b.book_intro.is_empty() {
                let start = parts.len();
                parts.push(Part::resource_heading(h1(&b.resource_type_name), &b.resource_type, &b.resource_type_name, group_rtl));
                parts.push(Part::new(demote_headings_by_one(&b.book_intro), group_rtl));
                tag_scope(&mut parts, start, &b.lang_code, b.book_code);
            }
        }
    }
    if o.show_bc_book_intro {
        for b in &sel.bc {
            if !b.book_intro.is_empty() {
                let start = parts.len();
                parts.push(Part::resource_heading(h1(&b.resource_type_name), &b.resource_type, &b.resource_type_name, group_rtl));
                parts.push(Part::new(demote_headings_by_one(&b.book_intro), group_rtl));
                tag_scope(&mut parts, start, &b.lang_code, b.book_code);
            }
        }
    }
    let all_tw = ctx.all_tw();
    let lang_codes = collect_lang_codes(&sel.usfm, &sel.tn, &sel.tnc, &sel.tq, &all_tw, &sel.bc);
    let mut picks: Vec<(String, Option<&UsfmBook>, Option<&UsfmBook>, Option<&TwBook>, bool)> = Vec::new();
    for lang in &lang_codes {
        let (p, s) = lang_usfm(ctx, sel, lang);
        let tw = ctx.books.tw.iter().find(|t| t.lang_code == *lang);
        picks.push((lang.clone(), p, s, tw, lang_rtl(ctx, sel, lang)));
    }
    let mut open: Option<(usize, &str)> = None; // where the language's parts of this chapter start (its body has early `continue`s)
    for n in 1..=num_chapters {
        for (lang, usfm, usfm2, tw, rtl) in &picks {
            if let Some((start, l)) = open.take() {
                tag_scope(&mut parts, start, l, book);
            }
            open = Some((parts.len(), lang.as_str()));
            let rtl = *rtl;
            let tn = sel.tn.iter().find(|b| b.lang_code == *lang).copied();
            let tnc = sel.tnc.iter().find(|b| b.lang_code == *lang).copied();
            let tq = sel.tq.iter().find(|b| b.lang_code == *lang).copied();
            let usfm_chapter = usfm.and_then(|b| b.chapters.get(n));
            let usfm2_chapter = usfm2.and_then(|b| b.chapters.get(n));
            if o.show_bc_chapter_commentary {
                for bc in sel.bc.iter().filter(|b| b.lang_code == *lang) {
                    parts.extend(ctx.commentary_parts(Some(bc), n, rtl));
                }
            }
            if o.show_tn_chapter_intro {
                for b in sel.tn.iter().filter(|b| b.lang_code == *lang) {
                    let intro = Ctx::tn_chapter_intro(Some(b), n);
                    if !intro.is_empty() {
                        parts.push(Part::resource_heading(h1(&b.resource_type_name), &b.resource_type, &b.resource_type_name, rtl));
                        parts.push(Part::new(intro, rtl));
                    }
                }
                for b in sel.tnc.iter().filter(|b| b.lang_code == *lang) {
                    let intro = ctx.tnc_chapter_intro(Some(b), n);
                    if !intro.is_empty() {
                        parts.push(Part::resource_heading(h1(&b.resource_type_name), &b.resource_type, &b.resource_type_name, rtl));
                        parts.push(Part::new(intro, rtl));
                    }
                }
            }
            let (Some(usfm), Some(chapter)) = (usfm, usfm_chapter) else { continue };
            let Some(primary_verses) = chapter.verses.as_ref().filter(|v| !v.is_empty()) else { continue };
            let secondary_verses = usfm2_chapter.and_then(|c| c.verses.as_ref()).filter(|v| !v.is_empty());
            ctx.note_findings_for_chapter(lang, book, n, primary_verses, &[("tn", tn), ("tnc", tnc), ("tq", tq)]);
            for (at, verse) in primary_verses.iter().enumerate() {
                parts.extend(ctx.usfm_and_tw_verse(&usfm.national_book_name, n, &verse.label.raw, usfm, verse, chapter.note.as_deref().filter(|_| at == 0), *tw, rtl));
                for (nb, _) in [(tn, 0), (tnc, 1), (tq, 2)] {
                    let Some(nb) = nb else { continue };
                    let Some(nch) = nb.chapters.get(n) else { continue };
                    if let Some(v) = nch.verses.iter().find(|v| v.label.matches(&verse.label, ctx.compat.verse_key_padding)) {
                        parts.push(Part::resource_heading(h1(&nb.resource_type_name), &nb.resource_type, &nb.resource_type_name, rtl));
                        parts.push(Part::new(v.html.clone(), rtl));
                    }
                }
                if let (Some(s), Some(sv)) = (usfm2, secondary_verses) {
                    if let Some(v2) = sv.iter().find(|v| v.label.matches(&verse.label, ctx.compat.verse_key_padding)) {
                        parts.extend(ctx.usfm_and_tw_verse(&s.national_book_name, n, &verse.label.raw, s, v2, usfm2_chapter.and_then(|c| c.note.as_deref()).filter(|_| at == 0), *tw, rtl));
                    }
                }
            }
        }
    }
    if let Some((start, l)) = open.take() {
        tag_scope(&mut parts, start, l, book);
    }
    Ok(parts)
}

/// Link mode, a language with Translation Words and no Bible book in the request: the page of its link to the Translation Words (heading and one paragraph), after the last part
/// made for that language (at the end when none was), once for each language. With several languages the heading names the language (`Translation Words (ceb)`).
fn link_out_pages(ctx: &mut Ctx<'_>, parts: &mut Vec<Part>) {
    let mut langs: Vec<&str> = Vec::new();
    for tw_book in &ctx.books.tw {
        if !langs.contains(&tw_book.lang_code.as_str()) {
            langs.push(&tw_book.lang_code);
        }
    }
    let several = langs.len() > 1;
    for tw_book in &ctx.books.tw {
        let lang = tw_book.lang_code.as_str();
        if ctx.books.usfm.iter().any(|u| u.lang_code == lang) || ctx.books.tw.iter().take_while(|b| !std::ptr::eq(*b, tw_book)).any(|b| b.lang_code == lang) {
            continue;
        }
        let label_language = ctx.labels.get(lang).map_or("en", |set| set.language.as_str());
        let suffix = if several { format!(" ({lang})") } else { String::new() };
        let page = tw::link_out_parts(tw_book, label_language, &suffix);
        let at = parts.iter().rposition(|p| p.lang.as_deref() == Some(lang)).map_or(parts.len(), |i| i + 1);
        parts.splice(at..at, page);
    }
}

// ================================================================== entry

/// `assemble_content`: the interleaver for the request's strategy, then (include mode,
/// not print) one Translation Words definitions section per language.
pub fn build(req: &ValidRequest, books: &Books, compat: BugCompat) -> Result<Output, CoreError> {
    let rule = tw::default_rule(compat.tw_python_word_boundary);
    build_with(req, books, compat, rule.as_ref())
}

/// [`build`] with the label sets of the request's languages: each language's sections are written with its own labels ("Chapter N" in that language).
pub fn build_labeled(req: &ValidRequest, books: &Books, compat: BugCompat, labels: &Labels) -> Result<Output, CoreError> {
    let rule = tw::default_rule(compat.tw_python_word_boundary);
    build_with_labels(req, books, compat, rule.as_ref(), labels)
}

/// [`build`] with the Translation Words word rule chosen by the caller (the shell may supply
/// kitchen's `words/1` through `doc-canon`).
pub fn build_with(req: &ValidRequest, books: &Books, compat: BugCompat, rule: &dyn doc_model::text::WordRule) -> Result<Output, CoreError> {
    build_with_labels(req, books, compat, rule, &Labels::new())
}

/// [`build_with`] and [`build_labeled`] together.
pub fn build_with_labels(req: &ValidRequest, books: &Books, compat: BugCompat, rule: &dyn doc_model::text::WordRule, labels: &Labels) -> Result<Output, CoreError> {
    let mut ctx = Ctx { req, books, compat, findings: Vec::new(), rule, labels, uses: tw::Uses::new() };
    let mut parts = match req.strategy {
        Strategy::Lbo => by_book(&mut ctx, false)?,
        Strategy::Lvo => by_book(&mut ctx, true)?,
        Strategy::Blo => by_chapter(&mut ctx, false)?,
        Strategy::Bvo => by_chapter(&mut ctx, true)?,
        Strategy::Stet => Vec::new(),
    };
    if !books.tw.is_empty() && req.tw_mode.includes_definitions() {
        let mut seen: Vec<&str> = Vec::new();
        for tw_book in &books.tw {
            if seen.contains(&tw_book.lang_code.as_str()) {
                continue;
            }
            seen.push(&tw_book.lang_code);
            let section_book = if req.tw_mode == TwMode::IncludeUsed {
                // the text printed in the document, and the text of the chosen books read only for this choice (nothing printed when the request has no scripture)
                let html: Vec<&str> = books
                    .usfm
                    .iter()
                    .chain(books.usfm_for_filter.iter())
                    .filter(|u| u.lang_code == tw_book.lang_code)
                    .flat_map(|u| u.chapters.iter().map(|(_, c)| c.content.as_str()))
                    .collect();
                if html.is_empty() {
                    ctx.findings.push(Finding::new(FindingCode::TwUsedWordsWithoutScripture, Severity::Warning).lang(&tw_book.lang_code));
                    tw_book.clone()
                } else {
                    tw::used_entries(tw_book, &html, ctx.rule)
                }
            } else {
                tw_book.clone()
            };
            let start = parts.len();
            // the Proposed look's section: a Heading 1 that starts a page and the entries after it (the Python-parity compat keeps the Heading 2 and no page)
            let look = !compat.tw_without_bible_prints_nothing;
            if look {
                parts.extend(tw::definitions_heading(&section_book, &req.resources));
            }
            let labels = ctx.labels.get(&tw_book.lang_code);
            // the words of the paragraph of uses: the language's own labels (English when it has none)
            let (heading, separator) = match labels {
                Some(set) => (set.fmt("doc_tw_used_in", &[]), set.fmt("common_list_separator", &[])),
                None => (doc_l10n::fmt("doc_tw_used_in", &[]), doc_l10n::fmt("common_list_separator", &[])),
            };
            let more = |count: usize| match labels {
                Some(set) => set.fmt("doc_tw_used_in_more", &[("count", count.to_string().as_str().into())]),
                None => doc_l10n::fmt("doc_tw_used_in_more", &[("count", count.to_string().as_str().into())]),
            };
            let used_in = ctx.uses.get(&tw_book.lang_code).filter(|_| look && ctx.backlinks()).map(|uses| tw::UsedIn { uses, heading, more: &more, separator, rtl: tw_book.lang_direction.is_rtl() });
            parts.push(Part::new(tw::definitions_section(&section_book, &req.resources, &books.usfm, look, used_in.as_ref(), &tw::entry_slugs(tw_book)), tw_book.lang_direction.is_rtl()));
            parts.push(ctx.hr_trick());
            for p in parts.iter_mut().skip(start) {
                p.lang = Some(tw_book.lang_code.clone());
            }
        }
    }
    if !compat.tw_without_bible_prints_nothing && req.tw_mode == TwMode::Link && req.strategy != Strategy::Stet {
        link_out_pages(&mut ctx, &mut parts);
    }
    if rule.name() != "python_b" {
        // captain 2026-11-25: the kitchen rule is applied to every script; for the scripts without
        // spaces between words it carries a finding (no rule is right there without a dictionary)
        for tw_book in &books.tw {
            if tw::is_no_space_lang(&tw_book.lang_code) {
                ctx.findings.push(
                    Finding::new(FindingCode::TwWordRuleNoSpaceScript, Severity::Warning)
                        .lang(&tw_book.lang_code)
                        .resource(&tw_book.resource_type_name)
                        .detail(doc_l10n::fmt("finding_tw_word_rule_no_space_script", &[("rule", rule.name().to_string().as_str().into())])),
                );
            }
        }
    }
    let mut findings: Vec<Finding> = Vec::new();
    for f in ctx.findings {
        if !findings.contains(&f) {
            findings.push(f);
        }
    }
    Ok(Output { parts, findings })
}
