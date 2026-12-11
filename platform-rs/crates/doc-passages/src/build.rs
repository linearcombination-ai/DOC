//! The passage builder (`passages/domain/document_generator.py:67-237`, `passages/domain/parser.py:13-127`): the resource type decision, the verse
//! text of every reference, the localized reference line and the pairing of the two languages.
//!
//! **What differs from DOC's Python, on purpose (captain's calls):** the two languages' passages are paired **by the identity of the reference**, never by
//! position (Python's `zip` after an equal-length `assert`), so lists of unequal length or in another order cannot drop or misalign a passage; and a verse
//! a resource writes inside a bridge (`19-20`) is shown, with a note, under every member verse (Python prints nothing for it). Everything Python is silent
//! about (a reference no resource has, a verse without text, a reference of neither language) is a [`Finding`] in both modes.

use std::collections::BTreeSet;

use doc_lookup::tables_gen::USFM_RESOURCE_TYPES;
use doc_verse::{BookVerses, ChapterVerses, VerseText};

use crate::compat::Compat;
use crate::model::{BibleReference, BibleReferenceWithAvailability, Finding, PassagesRequest, Severity};
use crate::pytext::{py_int, py_strip};
use crate::refs::PyError;

/// The text of a bridged verse as it is shown under one of its members: a note names the bridge ("Text of the bridge 3-4.", the wording of the STET note; Passages has no localised strings, its footer is English only as built).
pub fn bridge_note(first: u32, last: u32) -> String {
    format!(" {}", doc_l10n::fmt("common_bridge_note", &[("label", format!("{first}-{last}").as_str().into())]))
}

/// [`bridge_note`] in the language of the cell it goes in: the wording of that language's label set (English for an English set, byte for byte [`bridge_note`]).
pub fn bridge_note_with(labels: &doc_l10n::LabelSet, first: u32, last: u32) -> String {
    format!(" {}", labels.fmt("common_bridge_note", &[("label", format!("{first}-{last}").as_str().into())]))
}

/// One verse of a passage: the marker as the reference asked for it, the verse's paragraphs, and, when the text is a bridge's, the bridge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageVerse {
    pub marker: String,
    pub paragraphs: Vec<String>,
    /// `(first, last)` of the bridge whose text this is (the marker is one of its members).
    pub bridge: Option<(u32, u32)>,
}

/// A reference with its verse text for one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub reference: BibleReference,
    pub localized_reference: String,
    pub is_available: bool,
    pub verses: Vec<PassageVerse>,
}

/// What the shell must fetch for one language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LangPlan {
    pub usfm_type: String,
    /// Unique book codes in first-appearance order (`dict.fromkeys`).
    pub books: Vec<String>,
    pub findings: Vec<Finding>,
}

/// `get_usfm_books_and_usfm_resource_type`, minus the I/O: the book list and the type decision. `types` are the codes `resource_types()` returned, in
/// its order. DOC takes them from a Python `set`, whose order depends on the process's hash seed; here the list order decides and a finding says when
/// DOC's answer would have depended on it (register P7).
pub fn plan_language(lang: &str, refs: &[BibleReferenceWithAvailability], types: &[String]) -> LangPlan {
    let mut books: Vec<String> = Vec::new();
    for r in refs {
        if !books.contains(&r.reference.book_code) {
            books.push(r.reference.book_code.clone());
        }
    }
    let mut unique: Vec<&String> = Vec::new();
    for t in types {
        if !unique.contains(&t) {
            unique.push(t);
        }
    }
    let usfm: Vec<&String> = unique.into_iter().filter(|t| USFM_RESOURCE_TYPES.contains(&t.as_str())).collect();
    let ulb: Vec<&&String> = usfm.iter().filter(|t| t.contains("ulb")).collect();
    let mut findings = Vec::new();
    let preferred = doc_lookup::preferred_resource(lang).filter(|p| usfm.iter().any(|t| t.as_str() == *p));
    let usfm_type = if let Some(p) = preferred {
        p.to_string()
    } else if let Some(u) = ulb.first() {
        if ulb.len() > 1 {
            findings.push(Finding::new("resource_type_order_dependent", Severity::Warning, format!("{lang} offers {} ULB-like types; DOC picks one by the order of a Python set (here: the first listed, {u})", ulb.len())).for_lang(lang));
        }
        (**u).clone()
    } else if let Some(t) = usfm.first() {
        if usfm.len() > 1 {
            findings.push(Finding::new("resource_type_order_dependent", Severity::Warning, format!("{lang} offers {} USFM types and none is a ULB; DOC picks one by the order of a Python set (here: the first listed, {t})", usfm.len())).for_lang(lang));
        }
        (*t).clone()
    } else {
        String::new()
    };
    LangPlan { usfm_type, books, findings }
}

/// `format_reference_suffix`.
pub fn reference_suffix(r: &BibleReference) -> String {
    match (r.end_chapter.filter(|c| *c > 0), r.end_chapter_verse_ref.as_deref().filter(|v| !v.is_empty())) {
        (Some(ec), Some(ev)) => format!("{}:{}-{}:{}", r.start_chapter, r.start_chapter_verse_ref, ec, ev),
        _ => format!("{}:{}", r.start_chapter, r.start_chapter_verse_ref),
    }
}

/// What one language's passages are built from.
#[derive(Clone, Copy, Debug)]
pub struct LangInput<'a> {
    /// The resource type code chosen for the language (empty when it has no USFM resource).
    pub usfm_type: &'a str,
    pub books: &'a [BookVerses],
    /// The numbering scheme of the language's Bible (sniffed or declared by `doc-scheme`), which the last verse of a chapter in a cross-chapter range is read from; `None` when none
    /// could be established (the verse counts of `eng` then).
    pub scheme: Option<doc_verse::SchemeId>,
}

/// How a requested verse number was resolved.
enum Resolved<'a> {
    Found(&'a VerseText, Option<(u32, u32)>),
    /// The verse is inside a bridge but the bridge rule is off: Python's empty cell.
    HiddenInBridge(u32, u32),
    Missing,
}

fn resolve<'a>(ch: &'a ChapterVerses, label: &str, compat: &Compat) -> Resolved<'a> {
    let vc = compat.verse();
    if let Some(v) = ch.lookup(label, &vc) {
        let bridged = v.label != label && v.first != v.last;
        return Resolved::Found(v, bridged.then_some((u32::from(v.first), u32::from(v.last))));
    }
    // the bridge rule is off: say that the verse is there, inside a bridge, and prints nothing
    if let Ok(n) = label.trim().parse::<u16>() {
        if let Some(v) = ch.verses.iter().rev().find(|v| v.first <= n && n <= v.last && v.first != v.last) {
            return Resolved::HiddenInBridge(u32::from(v.first), u32::from(v.last));
        }
    }
    Resolved::Missing
}

/// The verse numbers of `chapter` inside `lo..=hi` that can have text: the verses labelled with exactly that number and, with the bridge rule, the members of
/// the bridges. Python tries every number of the range one by one; only these can hit, so a range that is absurdly long costs no more than the chapter does.
fn candidate_numbers(ch: &ChapterVerses, lo: i128, hi: i128, bridges: bool) -> Vec<u32> {
    let mut set = BTreeSet::new();
    let mut take = |n: u32| {
        if lo <= i128::from(n) && i128::from(n) <= hi {
            set.insert(n);
        }
    };
    for v in &ch.verses {
        if let Ok(n) = v.label.parse::<u32>() {
            if n.to_string() == v.label {
                take(n);
            }
        }
        if bridges && v.first != v.last {
            for n in v.first..=v.last {
                take(u32::from(n));
            }
        }
    }
    set.into_iter().collect()
}

struct Collector<'a> {
    book: Option<&'a BookVerses>,
    compat: &'a Compat,
    verses: Vec<PassageVerse>,
    /// verse numbers asked for by number (not by a free label) that have no text, in order
    missing: Vec<String>,
    hidden: Vec<(String, u32, u32)>,
    empty: Vec<String>,
    /// chapters the reference asks for that the book does not have, in order, once each
    missing_chapters: Vec<i64>,
    /// the chapters strictly between the ends of a cross-chapter range (`John 3:35-5:2` has 4); empty for any other reference
    between: Vec<u32>,
}

impl<'a> Collector<'a> {
    fn push(&mut self, marker: &str, found: Resolved<'_>) {
        match found {
            Resolved::Found(v, bridge) => {
                let paragraphs: Vec<String> = v.paragraphs(&self.compat.verse());
                if paragraphs.is_empty() {
                    // `_make_verse_span` returns "" for a verse with no text: it is left out
                    self.empty.push(marker.to_string());
                } else {
                    self.verses.push(PassageVerse { marker: marker.to_string(), paragraphs, bridge });
                }
            }
            Resolved::HiddenInBridge(a, b) => self.hidden.push((marker.to_string(), a, b)),
            Resolved::Missing => self.missing.push(marker.to_string()),
        }
    }

    /// The chapter of the book; a chapter the book does not have is remembered (the finding `chapter_not_found` names it).
    fn chapter(&mut self, chapter: i64) -> Option<&'a ChapterVerses> {
        let found = u32::try_from(chapter).ok().and_then(|c| self.book.and_then(|b| b.chapter(c)));
        if found.is_none() && !self.missing_chapters.contains(&chapter) {
            self.missing_chapters.push(chapter);
        }
        found
    }

    /// `_verses_in_range`: every number of `lo..=hi` in the chapter.
    fn range(&mut self, chapter: i64, lo: i128, hi: i128) {
        let Some(ch) = self.chapter(chapter) else {
            // no such chapter in the book: every number of the range is missing (listed only when the range is short)
            if hi >= lo && hi - lo < 200 {
                for n in lo..=hi {
                    self.missing.push(n.to_string());
                }
            }
            return;
        };
        let found = candidate_numbers(ch, lo, hi, self.compat.bridge_text_under_each_member);
        for n in &found {
            let label = n.to_string();
            self.push(&label, resolve(ch, &label, self.compat));
        }
        // a hidden member of a bridge (rule off) shows up in no candidate list: look the numbers up when the range is short
        if hi >= lo && hi - lo < 5000 {
            for n in lo..=hi {
                let Ok(n32) = u32::try_from(n) else { continue };
                if !found.contains(&n32) {
                    let label = n32.to_string();
                    match resolve(ch, &label, self.compat) {
                        Resolved::Missing => self.missing.push(label),
                        other => self.push(&label, other),
                    }
                }
            }
        }
    }

    /// `_verses_for_ref`: `"5"`, `"3-7"`, `"1,3-5,8"` for one chapter.
    fn list(&mut self, chapter: i64, verse_ref: &str) -> Result<(), PyError> {
        for part in py_strip(verse_ref).split(',') {
            let part = py_strip(part);
            if let Some((lo, hi)) = part.split_once('-') {
                let lo = py_int(lo).ok_or(PyError("ValueError"))?;
                let hi = py_int(hi).ok_or(PyError("ValueError"))?;
                self.range(chapter, lo, hi);
            } else {
                match self.chapter(chapter) {
                    Some(ch) => self.push(part, resolve(ch, part, self.compat)),
                    None => self.missing.push(part.to_string()),
                }
            }
        }
        Ok(())
    }
}

/// `verse_text_html(bible_reference, usfm_book)`: the verses a reference covers, in order.
fn verses_of<'a>(r: &BibleReference, book: Option<&'a BookVerses>, compat: &'a Compat, scheme: Option<doc_verse::SchemeId>) -> Result<Collector<'a>, PyError> {
    let mut c = Collector { book, compat, verses: Vec::new(), missing: Vec::new(), hidden: Vec::new(), empty: Vec::new(), missing_chapters: Vec::new(), between: Vec::new() };
    let end_verse = r.end_chapter_verse_ref.as_deref().filter(|v| !v.is_empty());
    match (r.end_chapter.filter(|e| *e > 0), end_verse) {
        (Some(end_chapter), Some(end_verse)) => {
            // cross-chapter: the tail of the start chapter, the head of the end chapter, and (`middle_chapters`) the chapters between
            let start_chapter = u32::try_from(r.start_chapter).map_err(|_| PyError("KeyError"))?;
            doc_verse::last_verse(&r.book_code, start_chapter, &compat.verse(), scheme).map_err(|_| PyError("KeyError"))?;
            let lo = py_int(&r.start_chapter_verse_ref).ok_or(PyError("ValueError"))?;
            let hi = py_int(end_verse).ok_or(PyError("ValueError"))?;
            let end_chapter_u = u32::try_from(end_chapter).map_err(|_| PyError("KeyError"))?;
            // (a hostile end chapter must not build a huge list: the finding names at most 150)
            c.between = (start_chapter.saturating_add(1)..end_chapter_u).take(150).collect();
            let keys = doc_verse::cross_chapter_keys(&r.book_code, start_chapter, &lo.max(0).to_string(), end_chapter_u, &hi.max(0).to_string(), &compat.verse(), scheme).map_err(|e| match e {
                doc_verse::RangeError::NotANumber(_) => PyError("ValueError"),
                _ => PyError("KeyError"),
            })?;
            for (ch, n) in keys {
                let label = n.to_string();
                match c.chapter(i64::from(ch)) {
                    Some(chapter) => c.push(&label, resolve(chapter, &label, compat)),
                    None => c.missing.push(label),
                }
            }
        }
        _ => c.list(r.start_chapter, &r.start_chapter_verse_ref)?,
    }
    Ok(c)
}

fn find_book<'a>(books: &'a [BookVerses], code: &str) -> Option<&'a BookVerses> {
    // `{(book_code, resource_type_name): book}`: a later book with the same key wins
    books.iter().rev().find(|b| b.book.eq_ignore_ascii_case(code))
}

/// `get_passages` for one language, with the findings Python's silence is replaced by.
pub fn get_passages(lang: &str, refs: &[BibleReferenceWithAvailability], input: &LangInput<'_>, compat: &Compat, findings: &mut Vec<Finding>) -> Result<Vec<Passage>, PyError> {
    let mut out = Vec::with_capacity(refs.len());
    let mut warned_no_resource = false;
    for r in refs {
        let reference = &r.reference;
        let localized = format!("{} {}", reference.book_name, reference_suffix(reference));
        let book = find_book(input.books, &reference.book_code);
        let verses = if book.is_some() || !input.usfm_type.is_empty() || !r.is_available {
            let c = verses_of(reference, book, compat, input.scheme)?;
            if r.is_available {
                for (marker, a, b) in &c.hidden {
                    findings.push(Finding::new("bridged_verse_empty", Severity::Warning, format!("verse {marker} is part of the bridge {a}-{b} in {lang}'s text and prints nothing (the bridge rule is off)")).for_reference(lang, &localized));
                }
                for (marker, ..) in c.verses.iter().filter_map(|v| v.bridge.map(|b| (&v.marker, b))) {
                    findings.push(Finding::new("bridge_text_under_member", Severity::Info, format!("verse {marker} is part of a bridge in {lang}'s text; the bridge's text is shown under it with a note")).for_reference(lang, &localized));
                }
                if !c.empty.is_empty() {
                    findings.push(Finding::new("verse_without_text", Severity::Info, format!("verse(s) {} have an empty text in {lang}'s text and are left out", c.empty.join(", "))).for_reference(lang, &localized));
                }
                if !c.between.is_empty() {
                    let chapters = c.between.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
                    let (code, severity, message) = if compat.middle_chapters {
                        ("cross_chapter_middle_included", Severity::Info, format!("the range crosses chapters: chapter(s) {chapters} lie between its ends and are shown whole in {lang}'s cell"))
                    } else {
                        ("cross_chapter_middle_skipped", Severity::Warning, format!("the range crosses chapters: chapter(s) {chapters} lie between its ends and are left out of {lang}'s cell, as DOC does (flag middle_chapters shows them)"))
                    };
                    findings.push(Finding::new(code, severity, message).for_reference(lang, &localized));
                }
                if book.is_some() && !c.missing_chapters.is_empty() {
                    let chapters = c.missing_chapters.iter().map(i64::to_string).collect::<Vec<_>>().join(", ");
                    findings.push(Finding::new("chapter_not_found", Severity::Warning, format!("chapter(s) {chapters} are not in {lang}'s text of {}; their verses are missing from the cell", reference.book_code)).for_reference(lang, &localized));
                }
                if book.is_some() && !c.missing.is_empty() {
                    findings.push(Finding::new("verse_not_found", Severity::Warning, format!("verse(s) {} are not in {lang}'s text of {}", c.missing.join(", "), reference.book_code)).for_reference(lang, &localized));
                }
                if book.is_none() {
                    findings.push(Finding::new("book_not_available", Severity::Warning, format!("{lang} has no text for the book {}; the passage is empty", reference.book_code)).for_reference(lang, &localized));
                }
            }
            c.verses
        } else {
            if !warned_no_resource {
                findings.push(Finding::new("no_usfm_resource", Severity::Warning, format!("{lang} has no scripture resource for the requested books; its passages are empty")).for_lang(lang));
                warned_no_resource = true;
            }
            Vec::new()
        };
        out.push(Passage { reference: reference.clone(), localized_reference: localized, is_available: r.is_available, verses });
    }
    Ok(out)
}

/// One table row: the passage of language 0 and that of language 1 (either may be absent when no partner exists).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub lang0: Option<Passage>,
    pub lang1: Option<Passage>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BuildError {
    /// DOC: an exception from verse-text rendering (`ValueError`, `KeyError`).
    #[error("a reference cannot be read: Python raises {0:?}")]
    Passage(PyError),
}

pub struct Built {
    pub rows: Vec<Row>,
    pub has_lang1: bool,
    pub findings: Vec<Finding>,
}

type Identity<'a> = (&'a str, i64, &'a str, Option<i64>, Option<&'a str>);

/// What makes two passages the same passage in two languages: the book, the chapter and the verses asked for (the name and the language differ).
fn identity(r: &BibleReference) -> Identity<'_> {
    (&r.book_code, r.start_chapter, py_strip(&r.start_chapter_verse_ref), r.end_chapter.filter(|c| *c > 0), r.end_chapter_verse_ref.as_deref().filter(|v| !v.is_empty()).map(py_strip))
}

/// Pair the passages **by identity**, in language 0's order: each passage of language 0 meets the first not yet used passage of language 1 with the same
/// identity; a passage with no partner stays in a row of its own (an empty cell on the other side); language 1's unpaired passages follow in their order.
/// Nothing is dropped and no row can hold two different passages. Each unpaired passage is a finding.
pub fn pair(lang0: Vec<Passage>, lang1: Vec<Passage>, lang0_code: &str, lang1_code: &str, findings: &mut Vec<Finding>) -> Vec<Row> {
    let mut remaining: Vec<Option<Passage>> = lang1.into_iter().map(Some).collect();
    let mut rows = Vec::with_capacity(lang0.len());
    for p in lang0 {
        let slot = remaining.iter_mut().find(|s| s.as_ref().is_some_and(|q| identity(&q.reference) == identity(&p.reference)));
        let partner = slot.and_then(Option::take);
        if partner.is_none() {
            findings.push(Finding::new("passage_unpaired", Severity::Warning, format!("{} has no counterpart in {lang1_code}'s list; its row has an empty {lang1_code} cell", p.localized_reference)).for_reference(lang0_code, &p.localized_reference));
        }
        rows.push(Row { lang0: Some(p), lang1: partner });
    }
    for q in remaining.into_iter().flatten() {
        findings.push(Finding::new("passage_unpaired", Severity::Warning, format!("{} has no counterpart in {lang0_code}'s list; its row has an empty {lang0_code} cell", q.localized_reference)).for_reference(lang1_code, &q.localized_reference));
        rows.push(Row { lang0: None, lang1: Some(q) });
    }
    rows
}

/// `generate_docx_document` up to the call of `generate_docx`: the rows of the table.
pub fn build(req: &PassagesRequest, lang0: &LangInput<'_>, lang1: &LangInput<'_>, compat: &Compat) -> Result<Built, BuildError> {
    let mut findings = Vec::new();
    let lang0_refs: Vec<BibleReferenceWithAvailability> = req.bible_references.iter().filter(|b| b.reference.lang_code.as_deref() == Some(req.lang0_code.as_str())).cloned().collect();
    // DOC: `if lang1_code` (truthiness) decides whether the second list exists
    let lang1_code = req.lang1_code.as_deref().filter(|c| !c.is_empty());
    let lang1_refs: Vec<BibleReferenceWithAvailability> = match lang1_code {
        Some(c) => req.bible_references.iter().filter(|b| b.reference.lang_code.as_deref() == Some(c)).cloned().collect(),
        None => Vec::new(),
    };
    let dropped: Vec<&BibleReferenceWithAvailability> = req
        .bible_references
        .iter()
        .filter(|b| b.reference.lang_code.as_deref() != Some(req.lang0_code.as_str()) && b.reference.lang_code.as_deref() != lang1_code)
        .collect();
    if !dropped.is_empty() {
        let shown: Vec<String> = dropped.iter().take(5).map(|b| format!("{} {}", b.reference.book_name, reference_suffix(&b.reference))).collect();
        findings.push(Finding::new("reference_language_dropped", Severity::Warning, format!("{} reference(s) belong to neither language of the request and are left out (e.g. {})", dropped.len(), shown.join(", "))));
    }
    let l0 = get_passages(&req.lang0_code, &lang0_refs, lang0, compat, &mut findings).map_err(BuildError::Passage)?;
    let l1 = match lang1_code {
        Some(c) => get_passages(c, &lang1_refs, lang1, compat, &mut findings).map_err(BuildError::Passage)?,
        None => Vec::new(),
    };
    // DOC's `has_lang1`: `is not None` for both, independent of the truthiness above
    let has_lang1 = req.lang1_code.is_some() && req.lang1_name.is_some();
    if !has_lang1 && !lang1_refs.is_empty() {
        // DOC builds the second language's passages and then writes a one-column table: they are never shown
        findings.push(Finding::new("second_language_unused", Severity::Warning, format!("the request names {} for the second language but no name for it: its {} reference(s) are not in the document (DOC's single-column table)", lang1_code.unwrap_or(""), lang1_refs.len())));
    }
    let rows = if has_lang1 {
        pair(l0, l1, &req.lang0_code, req.lang1_code.as_deref().unwrap_or(""), &mut findings)
    } else {
        l0.into_iter().map(|p| Row { lang0: Some(p), lang1: None }).collect()
    };
    Ok(Built { rows, has_lang1, findings })
}
