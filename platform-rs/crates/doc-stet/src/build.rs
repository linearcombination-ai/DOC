//! Choosing the USFM resource type, the books to fetch, and assembling `WordEntry[]` (`stet/domain/document_generator.py:66-324`). Pure: the shell fetches the books the
//! plan asks for and reads them into [`LoadedBook`]s.
//!
//! As built, and kept: the source text of a reference is the verse looked up in the source book, or, for a marked-up reference, the verse text written in the source
//! file; the target text is the verse looked up in the target book; a reference with several verses prints only the last (register S1: the loop assigns); the badge
//! `(i/n)` counts verses in `n` and references in `i` (S2); a verse inside a bridge prints nothing (S3). Each is a flag of [`Compat`]. Everything Python is silent
//! about is a [`Finding`]: a verse or a book it did not find, a range that lost its first verses.

use std::collections::{BTreeSet, HashMap};

use doc_lookup::pytext::maybe_correct_book_name;
use doc_lookup::tables_gen::USFM_RESOURCE_TYPES;
use doc_verse::BookVerses;

use crate::compat::Compat;
use crate::markdown;
use crate::model::{Finding, PassageEntry, Severity, VerseCell, WordEntry, WordEntryDto};
use crate::pytext::py_strip;
use crate::refs::{extract_chapter_and_beyond, passage_identity};

/// `resolve_resource_type`: the language's preferred type if the language has it, else the first type with `ulb` in its code, else the first USFM type, else `""`.
/// `types` are the codes `resource_types()` returned, in its order.
pub fn resolve_resource_type(lang: &str, types: &[String]) -> String {
    let usfm: Vec<&String> = types.iter().filter(|t| USFM_RESOURCE_TYPES.contains(&t.as_str())).collect();
    if let Some(p) = doc_lookup::preferred_resource(lang) {
        if usfm.iter().any(|t| t.as_str() == p) {
            return p.to_string();
        }
    }
    if let Some(u) = usfm.iter().find(|t| t.contains("ulb")) {
        return (*u).clone();
    }
    usfm.first().map(|t| (*t).clone()).unwrap_or_default()
}

/// What the shell must fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcquisitionPlan {
    pub lang0_type: String,
    pub lang1_type: String,
    /// The book codes to load for **each** language: the books whose names the source file's references resolved to, once each, in code order. (DOC loops over
    /// `(code, name)` pairs, so a book that appears under two names is loaded twice; the second load is identical.)
    pub books: Vec<String>,
    pub findings: Vec<Finding>,
}

/// Decide the resource types and the books. As built, if either language has no USFM type no book is loaded for either (DOC then fails at its first passage:
/// [`BuildError::NoUsfmResource`]).
pub fn plan(lang0: &str, lang1: &str, lang0_types: &[String], lang1_types: &[String], book_pairs: &[(String, String)]) -> AcquisitionPlan {
    let lang0_type = resolve_resource_type(lang0, lang0_types);
    let lang1_type = resolve_resource_type(lang1, lang1_types);
    let mut findings = Vec::new();
    let mut books: Vec<String> = Vec::new();
    if !lang0_type.is_empty() && !lang1_type.is_empty() {
        let unique: BTreeSet<&String> = book_pairs.iter().map(|(c, _)| c).collect();
        books = unique.into_iter().cloned().collect();
    } else {
        for (lang, t) in [(lang0, &lang0_type), (lang1, &lang1_type)] {
            if t.is_empty() {
                findings.push(Finding::new("no_usfm_resource", Severity::Error, format!("{lang} has no USFM resource type in the catalog for these books; DOC fails the document")).for_lang(lang));
            }
        }
    }
    AcquisitionPlan { lang0_type, lang1_type, books, findings }
}

/// One language's book, read: its verses, the name the language gives it (already corrected once, as `usfm_book_content` leaves it) and the resource type's display name.
#[derive(Clone, Debug)]
pub struct LoadedBook {
    pub lang: String,
    pub resource_type_name: String,
    pub national_book_name: String,
    pub verses: BookVerses,
}

pub struct BuildInput<'a> {
    pub lang0: &'a str,
    pub lang1: &'a str,
    pub lang0_type: &'a str,
    pub lang1_type: &'a str,
    pub dtos: &'a [WordEntryDto],
    pub source_books: &'a [LoadedBook],
    pub target_books: &'a [LoadedBook],
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BuildError {
    /// DOC's `KeyError` on `resource_type_codes_and_names[""]`: a language with no USFM resource, in a document that has passages.
    #[error("{lang} has no USFM resource type: DOC fails the document with a KeyError")]
    NoUsfmResource { lang: String },
    #[error("resource type `{0}` has no name in RESOURCE_TYPE_CODES_AND_NAMES")]
    UnknownResourceType(String),
}

pub struct BuildOutput {
    pub entries: Vec<WordEntry>,
    /// The definitions as blocks, one per entry, parallel to `entries` (the job carries them).
    pub definition_blocks: Vec<Vec<markdown::Block>>,
    pub findings: Vec<Finding>,
}

fn type_name(code: &str) -> Result<&'static str, BuildError> {
    if code.is_empty() {
        return Err(BuildError::NoUsfmResource { lang: String::new() });
    }
    doc_l10n::resource_type_name(code).ok_or_else(|| BuildError::UnknownResourceType(code.to_string()))
}

fn select<'a>(books: &'a [LoadedBook], lang: &str, code: &str, type_name: &str) -> Option<&'a LoadedBook> {
    books.iter().find(|b| b.lang == lang && b.verses.book.eq_ignore_ascii_case(code) && b.resource_type_name == type_name)
}

/// The verses a lookup found, as STET prints them: empty when the book has no such verse. Findings say why a text is empty.
type Looked = Vec<VerseCell>;

/// The paragraphs of the cells (flat) and, when the first verse's text is a bridge's, the bridge's label.
fn flat(cells: &[VerseCell]) -> Vec<String> {
    cells.iter().flat_map(|c| c.paragraphs.iter().cloned()).collect()
}

fn lookup(book: &LoadedBook, chapter: i64, verse: &str, compat: &Compat, side: &str, reference: &str, findings: &mut Vec<Finding>) -> Looked {
    let vc = compat.verse();
    let ch = u32::try_from(chapter).ok().and_then(|c| book.verses.chapter(c));
    let Some(ch) = ch else {
        findings.push(Finding::new("chapter_missing", Severity::Warning, format!("{side}: {} has no chapter {chapter}; the text is empty", book.verses.book)).at(reference).for_lang(&book.lang));
        return Vec::new();
    };
    let found = ch.lookup_all(verse, &vc);
    if found.is_empty() {
        let n: Option<u16> = verse.trim().parse().ok();
        let bridge = n.and_then(|n| ch.verses.iter().rev().find(|v| v.first <= n && n <= v.last && v.first != v.last));
        let (code, message) = match bridge {
            Some(b) => ("verse_inside_bridge", format!("{side}: verse {verse} is inside the bridge {} and prints nothing (DOC's lookup is by exact label; flag bridge_aware_lookup finds it)", b.label)),
            None => ("verse_missing", format!("{side}: {} {chapter}:{verse} is not in the book; the text is empty", book.verses.book)),
        };
        findings.push(Finding::new(code, Severity::Warning, message).at(reference).for_lang(&book.lang));
        return Vec::new();
    }
    let mut out = Vec::new();
    for v in found {
        let paragraphs = v.paragraphs(&vc);
        let bridged = v.label != verse && v.first != v.last;
        if bridged {
            findings.push(Finding::new("verse_from_bridge", Severity::Info, format!("{side}: verse {verse} is part of the bridge {}; its text is the bridge's", v.label)).at(reference).for_lang(&book.lang));
        }
        if paragraphs.is_empty() {
            findings.push(Finding::new("verse_text_empty", Severity::Info, format!("{side}: {} {chapter}:{verse} is in the book but has no text", book.verses.book)).at(reference).for_lang(&book.lang));
        }
        let number = doc_look::verse_number::text(v.shown_label(&vc), None);
        if compat.verse_numbers_shown && !paragraphs.is_empty() && !doc_look::verse_number::is_plain(&number) {
            findings.push(Finding::new("verse_label_not_plain", Severity::Info, doc_look::verse_number::not_plain_message(&book.lang, &number)).at(reference).for_lang(&book.lang));
        }
        out.push(VerseCell { number, paragraphs, missing: false, bridge: bridged.then(|| v.shown_label(&vc).to_string()), found: Some((v.label.clone(), v.written.clone())) });
    }
    out
}

/// D2: a verse found once and asked for by several of its members (a bridge asked as `5` and `6`, a list `8,9` asked as `8` and `9`) stays at the first place, once. Its note goes when every
/// member was asked for.
fn print_bridges_once(cells: &mut Vec<VerseCell>) {
    let same = |a: &VerseCell, b: &VerseCell| !a.missing && a.found.is_some() && a.found == b.found;
    let mut out: Vec<VerseCell> = Vec::with_capacity(cells.len());
    let mut printed: Vec<usize> = Vec::new(); // indexes (in `cells`) of the cells already printed that another asked number found too
    for (i, c) in cells.iter().enumerate() {
        if printed.iter().any(|&k| same(&cells[k], c)) {
            continue;
        }
        let mut kept = c.clone();
        let count = cells.iter().filter(|o| same(c, o)).count();
        if count > 1 {
            printed.push(i);
            let label = cells.iter().filter(|o| same(c, o)).find_map(|o| o.bridge.clone());
            // every member asked for: the cells of this verse, each from one asked number, are as many as the label names (`5-6`, `8,9`); the note then hides nothing and goes
            let all = label.as_deref().and_then(doc_look::verse_number::member_count).is_some_and(|n| count as u32 >= n);
            kept.bridge = if all { None } else { label };
        }
        out.push(kept);
    }
    *cells = out;
}

/// Assemble `WordEntry[]`: localized references, per-verse lookup, occurrence badges.
pub fn build_entries(input: &BuildInput, compat: &Compat) -> Result<BuildOutput, BuildError> {
    let mut findings = Vec::new();
    // Count the occurrences of each source reference. As built: the key is the reference as written (its note marker included) and each reference adds its verses;
    // with `badge_counts_references`: the key is the passage alone (`X` and `X (*)` are one passage) and each reference adds one, like the running index.
    let identity = |source_reference: &'_ str| -> String { if compat.badge_counts_references { passage_identity(source_reference).to_string() } else { source_reference.to_string() } };
    let mut counter: HashMap<String, i64> = HashMap::new();
    for e in input.dtos {
        for p in &e.passage_ref_dtos {
            let add = if compat.badge_counts_references { 1 } else { i64::try_from(p.verse_refs.len()).unwrap_or(i64::MAX) };
            *counter.entry(identity(&p.source_reference)).or_insert(0) += add;
        }
    }
    let mut tracker: HashMap<String, i64> = HashMap::new();
    let mut entries = Vec::new();
    let mut definition_blocks = Vec::new();
    let mut not_loaded: BTreeSet<(String, String)> = BTreeSet::new();
    for dto in input.dtos {
        let blocks = match markdown::parse(&dto.definition) {
            Ok(b) => b,
            Err(markdown::Unsupported(why)) => {
                findings.push(
                    Finding::new("definition_markdown_unsupported", Severity::Warning, format!("the definition of `{}` uses markdown STET does not render ({why}); it is shown as plain text", dto.words.join(", "))).for_lang(input.lang0),
                );
                markdown::parse_plain(&dto.definition)
            }
        };
        let mut entry = WordEntry {
            words: dto.words.clone(),
            strongs_numbers: dto.strongs_numbers.clone(),
            definition: markdown::to_html(&blocks),
            passage_entries: Vec::new(),
            bolded_phrases: dto.bolded_phrases.clone(),
        };
        definition_blocks.push(blocks);
        for p in &dto.passage_ref_dtos {
            // DOC looks the type names up for every passage (a KeyError for a language without a USFM type)
            let source_type = type_name(input.lang0_type).map_err(|e| match e {
                BuildError::NoUsfmResource { .. } => BuildError::NoUsfmResource { lang: input.lang0.to_string() },
                other => other,
            })?;
            let target_type = type_name(input.lang1_type).map_err(|e| match e {
                BuildError::NoUsfmResource { .. } => BuildError::NoUsfmResource { lang: input.lang1.to_string() },
                other => other,
            })?;
            let src_book = select(input.source_books, input.lang0, &p.book_code, source_type);
            let tgt_book = select(input.target_books, input.lang1, &p.book_code, target_type);
            if !p.book_code.is_empty() {
                for (lang, b) in [(input.lang0, src_book), (input.lang1, tgt_book)] {
                    if b.is_none() && not_loaded.insert((lang.to_string(), p.book_code.clone())) {
                        findings.push(Finding::new("book_not_loaded", Severity::Warning, format!("{lang} has no {} for book `{}` among the books read; its passages are empty and its reference keeps the source's book name", if lang == input.lang0 { source_type } else { target_type }, p.book_code)).for_lang(lang));
                    }
                }
            }
            // DOC applies `maybe_correct_book_name` to the book's name again here (it already did once when it read the book)
            let src_name = src_book.map(|b| maybe_correct_book_name(input.lang0, &b.national_book_name));
            let tgt_name = tgt_book.map(|b| maybe_correct_book_name(input.lang1, &b.national_book_name));
            let tail_s = extract_chapter_and_beyond(&p.source_reference, compat);
            let tail_t = extract_chapter_and_beyond(&p.target_reference, compat);
            let localized_source = match (&src_name, &tail_s) {
                (Some(n), Some(t)) => format!("{n} {t}"),
                _ => p.source_reference.clone(),
            };
            let localized_target = match (&tgt_name, &tail_t) {
                (Some(n), Some(t)) => format!("{n} {t}"),
                _ => p.target_reference.clone(),
            };
            if src_name.is_some() && tail_s.is_none() {
                findings.push(Finding::new("reference_tail_not_localized", Severity::Info, if compat.localize_any_tail {
                    format!("`{}` has a tail that is not a passage (one verse, a range or a list) with an optional note marker of asterisks in parentheses; the source language's book name is kept", p.source_reference)
                } else {
                    format!("`{}` has a tail DOC does not recognise (only `chapter:verse` with `(*)` or `(**)` is); the source language's book name is kept (flag localize_any_tail)", p.source_reference)
                }).at(p.source_reference.clone()).for_lang(input.lang0));
            }
            // the paragraphs of the text: as built each verse of the reference replaces the last (register S1); accumulating keeps them all
            let (mut source_paragraphs, mut target_paragraphs): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
            let mut source_text = String::new();
            let (mut source_bridges, mut target_bridges): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
            let sep = if compat.spaced_flat_text { " " } else { "" };
            let findings_before = findings.len();
            // the verses of each cell with their numbers (`verse_numbers_shown`); empty for a marked-up source, whose text is the file's own
            let (mut source_verses, mut target_verses): (Vec<VerseCell>, Vec<VerseCell>) = (Vec::new(), Vec::new());
            for verse_ref in &p.verse_refs {
                let v = py_strip(verse_ref);
                let s_found: Looked = if p.source_text_with_bolding.is_some() {
                    Vec::new()
                } else if let Some(b) = src_book {
                    lookup(b, p.chapter_num, v, compat, "source", &localized_source, &mut findings)
                } else {
                    Vec::new()
                };
                let t_found: Looked = match tgt_book {
                    Some(b) => lookup(b, p.chapter_num, v, compat, "target", &localized_target, &mut findings),
                    None => Vec::new(),
                };
                let (s_one, t_one) = (flat(&s_found), flat(&t_found));
                // the bridge is named only when its text is what the cell shows (as built the last verse's text replaces the others')
                if !compat.accumulate_verses {
                    source_bridges.clear();
                    target_bridges.clear();
                }
                for (label, into) in [(s_found.first().and_then(|c| c.bridge.clone()), &mut source_bridges), (t_found.first().and_then(|c| c.bridge.clone()), &mut target_bridges)] {
                    if let Some(l) = label.filter(|l| !into.contains(l)) {
                        into.push(l);
                    }
                }
                if compat.verse_numbers_shown {
                    // a verse the other column has text for and this Bible does not: its number and the note (D4)
                    let (s_has, t_has) = (!s_one.is_empty(), !t_one.is_empty());
                    if !compat.accumulate_verses {
                        source_verses.clear();
                        target_verses.clear();
                    }
                    let source_marked = p.source_text_with_bolding.is_some();
                    for (found, other_has, into, marked) in [(s_found, t_has, &mut source_verses, source_marked), (t_found, s_has, &mut target_verses, false)] {
                        let shown: Vec<VerseCell> = found.into_iter().filter(|c| !c.paragraphs.is_empty()).collect();
                        if shown.is_empty() {
                            if other_has && compat.missing_verse_note && !marked {
                                into.push(VerseCell { number: v.to_string(), missing: true, ..VerseCell::default() });
                            }
                        } else {
                            into.extend(shown);
                        }
                    }
                }
                if compat.accumulate_verses {
                    source_paragraphs.extend(s_one);
                    target_paragraphs.extend(t_one);
                } else {
                    source_paragraphs = s_one;
                    target_paragraphs = t_one;
                }
                // a marked-up reference carries its own text: the last one read wins in every mode (DOC assigns it)
                if let Some(b) = &p.source_text_with_bolding {
                    source_text = b.clone();
                }
            }
            if compat.verse_numbers_shown {
                if compat.bridge_printed_once {
                    print_bridges_once(&mut source_verses);
                    print_bridges_once(&mut target_verses);
                }
                // a cell with nothing but placeholders has no text at all: it keeps the line that says so, and no per-verse notes
                for cells in [&mut source_verses, &mut target_verses] {
                    if cells.iter().all(|c| c.missing) {
                        cells.clear();
                    }
                }
                // the flat text and the bridges named under it are those of the verses the cell prints
                if !source_verses.is_empty() || !target_verses.is_empty() {
                    if !source_verses.is_empty() {
                        source_paragraphs = flat(&source_verses);
                        source_bridges = source_verses.iter().filter_map(|c| c.bridge.clone()).fold(Vec::new(), |mut a, l| {
                            if !a.contains(&l) {
                                a.push(l);
                            }
                            a
                        });
                    }
                    if !target_verses.is_empty() {
                        target_paragraphs = flat(&target_verses);
                        target_bridges = target_verses.iter().filter_map(|c| c.bridge.clone()).fold(Vec::new(), |mut a, l| {
                            if !a.contains(&l) {
                                a.push(l);
                            }
                            a
                        });
                    }
                }
            }
            if p.source_text_with_bolding.is_none() {
                source_text = source_paragraphs.join(sep);
            }
            let target_text = target_paragraphs.join(sep);
            // nothing silent: a range or list whose verses were not all found, and a reference none of whose verse parts could be read
            let lost = findings[findings_before..].iter().filter(|f| matches!(f.code.as_str(), "verse_missing" | "verse_inside_bridge" | "chapter_missing")).count();
            if p.verse_refs.len() > 1 && lost > 0 {
                findings.push(
                    Finding::new("range_verses_not_found", Severity::Warning, format!("`{}` names {} verses; {lost} lookup(s) (source and target together) found no text, so some verses are missing from the cell (see the verse_missing findings of this reference)", p.source_reference, p.verse_refs.len()))
                        .at(p.source_reference.clone())
                        .for_lang(input.lang0),
                );
            }
            if p.verse_refs.is_empty() {
                findings.push(
                    Finding::new("verse_reference_not_understood", Severity::Warning, format!("no verse of `{}` could be read from its verse part (see the verse_part_dropped findings); the cell stays empty", p.source_reference))
                        .at(p.source_reference.clone())
                        .for_lang(input.lang0),
                );
            }
            if !compat.accumulate_verses && p.verse_refs.len() > 1 {
                let last = p.verse_refs.last().map(|v| py_strip(v)).unwrap_or("");
                findings.push(
                    Finding::new("range_text_overwritten", Severity::Warning, format!("`{}` has {} verses; only the last (verse {last}) is printed, as DOC does (flag accumulate_verses prints all)", p.source_reference, p.verse_refs.len()))
                        .at(p.source_reference.clone())
                        .for_lang(input.lang0),
                );
            }
            let key = identity(&p.source_reference);
            let total = counter.get(&key).copied().unwrap_or(0);
            let index = tracker.entry(key).or_insert(0);
            *index += 1;
            entry.passage_entries.push(PassageEntry {
                source_reference: localized_source,
                source_text,
                target_reference: localized_target,
                target_text,
                source_paragraphs,
                target_paragraphs,
                source_text_with_bolding: p.source_text_with_bolding.clone(),
                occurrence_index: *index,
                occurrence_total: total,
                source_bridges,
                target_bridges,
                source_verses,
                target_verses,
            });
        }
        entries.push(entry);
    }
    Ok(BuildOutput { entries, definition_blocks, findings })
}
