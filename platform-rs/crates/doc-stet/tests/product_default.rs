//! The product default of STET (the captain's call: STET never drops, glues together or inserts source text): the six text flags (`accumulate_verses`,
//! `spaced_flat_text`, `headings_apart`, `tight_word_markup`, `tight_notes`, `lenient_verse_grammar`) and, since 2026-12-10, the four reading flags
//! (`badge_counts_references`, `heading_separator`, `localize_any_tail`, `skip_suspect_rows`; `reading_fixes.rs` tests them) are on when nothing is set, and a
//! reference whose verses cannot all be used is a finding. The same inputs under `as_built` (Python's text, reachable only by naming it) show what each flag changes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use doc_stet::{build_entries, BuildInput, Compat, Finding, LoadedBook, PassageEntry, PassageRefDto, WordEntryDto};
use doc_verse::{BookVerses, ChapterVerses, Line, LineKind, VerseText};

fn product() -> Compat {
    Compat::from_values(None, None).unwrap()
}

fn as_built() -> Compat {
    Compat::from_values(Some("as_built"), None).unwrap()
}

fn line(text: &str) -> Line {
    Line { kind: LineKind::Prose, marker: "p".into(), level: 0, text: text.into() }
}

fn verse(n: u16, lines: &[&str], headings: &[&str]) -> VerseText {
    VerseText { label: n.to_string(), written: n.to_string(), first: n, last: n, glued: false, lines: lines.iter().map(|t| line(t)).collect(), bare_lines: None, headings: headings.iter().map(|h| (*h).to_string()).collect() }
}

fn loaded(lang: &str) -> LoadedBook {
    let verses = vec![verse(5, &["alpha", "beta"], &["A heading"]), verse(6, &["six"], &[]), verse(7, &["seven"], &[])];
    LoadedBook { lang: lang.into(), resource_type_name: doc_l10n::resource_type_name("ulb").unwrap().to_string(), national_book_name: "Judas".into(), verses: BookVerses { book: "jud".into(), chapters: vec![ChapterVerses { number: 1, verses }] } }
}

fn dto(verse_refs: &[&str]) -> WordEntryDto {
    WordEntryDto {
        words: vec!["word".into()],
        strongs_numbers: String::new(),
        definition: "A definition.".into(),
        passage_ref_dtos: vec![PassageRefDto {
            lang0_code: "en".into(),
            lang1_code: "es-419".into(),
            book_code: "jud".into(),
            book_name: "Jude".into(),
            chapter_num: 1,
            source_reference: "Jude 1:5-7".into(),
            target_reference: "Jude 1:5-7".into(),
            verse_refs: verse_refs.iter().map(|v| (*v).to_string()).collect(),
            source_text_with_bolding: None,
        }],
        bolded_phrases: Vec::new(),
    }
}

fn entry(refs: &[&str], compat: &Compat) -> (PassageEntry, Vec<Finding>) {
    let (src, tgt) = ([loaded("en")], [loaded("es-419")]);
    let dtos = [dto(refs)];
    let input = BuildInput { lang0: "en", lang1: "es-419", lang0_type: "ulb", lang1_type: "ulb", dtos: &dtos, source_books: &src, target_books: &tgt };
    let out = build_entries(&input, compat).unwrap();
    (out.entries[0].passage_entries[0].clone(), out.findings)
}

fn codes(f: &[Finding]) -> Vec<&str> {
    f.iter().map(|f| f.code.as_str()).collect()
}

#[test]
fn the_six_text_flags_and_the_four_reading_flags_are_on() {
    let c = product();
    assert!(c.accumulate_verses && c.spaced_flat_text && c.headings_apart && c.tight_word_markup && c.tight_notes && c.lenient_verse_grammar);
    assert!(c.badge_counts_references && c.heading_separator && c.localize_any_tail && c.skip_suspect_rows, "the four reading flags are on since 2026-12-10");
    assert!(!as_built().badge_counts_references && !as_built().heading_separator && !as_built().localize_any_tail && !as_built().skip_suspect_rows, "as_built stays Python");
    assert_eq!(Compat::default(), c);
}

#[test]
fn accumulate_verses_prints_every_verse_of_a_range() {
    let (e, f) = entry(&["5", "6", "7"], &product());
    assert!(e.source_text.contains("six") && e.source_text.contains("seven") && e.source_text.contains("alpha"), "{}", e.source_text);
    assert!(!codes(&f).contains(&"range_text_overwritten"), "{:?}", codes(&f));
    // as built only the last verse is printed, and a finding said so
    let (a, af) = entry(&["5", "6", "7"], &as_built());
    assert_eq!(a.source_text, "seven");
    assert!(codes(&af).contains(&"range_text_overwritten"));
}

#[test]
fn spaced_flat_text_separates_the_paragraphs_of_a_verse() {
    let (e, _) = entry(&["5"], &product());
    assert_eq!(e.source_text, "alpha beta");
    let (a, _) = entry(&["5"], &as_built());
    assert!(a.source_text.starts_with("alphabeta"), "as built the paragraphs run together: {}", a.source_text);
}

#[test]
fn headings_stay_out_of_the_verse_text() {
    let (e, _) = entry(&["5"], &product());
    assert!(!e.source_text.contains("A heading"), "{}", e.source_text);
    let (a, _) = entry(&["5"], &as_built());
    assert!(a.source_text.contains("A heading"), "as built the heading is in the verse: {}", a.source_text);
}

#[test]
fn tight_word_markup_and_tight_notes_are_on_in_the_verse_layer() {
    let v = product().verse();
    assert!(v.tight_word_markup && v.tight_notes, "the source of a verse is read as written");
    let a = as_built().verse();
    assert!(!a.tight_word_markup && !a.tight_notes);
    let src = "\\v 1 \\w nôtre|strong=\"G2257\"\\w*: Dieu. Pai\\f + \\ft a note\\f*.";
    assert!(matches!(doc_verse::source::for_compat(src, &v), std::borrow::Cow::Borrowed(_)), "the product leaves the source as written");
    assert_ne!(doc_verse::source::for_compat(src, &a).as_ref(), src, "as built the source gets the sidecar's spaces and gaps");
}

#[test]
fn lenient_verse_grammar_reads_spaced_and_zero_padded_verse_numbers() {
    let mut findings = Vec::new();
    assert_eq!(doc_stet::refs::expand_verses(" 5, 06,7-8", &product(), "Jude 1: 5, 06,7-8", &mut findings), ["5", "6", "7", "8"].map(String::from));
    assert!(findings.is_empty(), "{findings:?}");
    let built = doc_stet::refs::expand_verses(" 5, 06,7-8", &as_built(), "Jude 1: 5, 06,7-8", &mut findings);
    assert_eq!(built[0], " 5", "as built the part is kept as written and never found");
}

#[test]
fn a_range_whose_verses_are_not_all_found_is_a_finding() {
    let (e, f) = entry(&["5", "6", "99"], &product());
    assert!(e.source_text.contains("six"), "the verses that exist are kept: {}", e.source_text);
    assert!(codes(&f).contains(&"verse_missing") && codes(&f).contains(&"range_verses_not_found"), "{:?}", codes(&f));
    // a single verse that is missing has its own finding and no range summary
    let (_, f) = entry(&["99"], &product());
    assert!(codes(&f).contains(&"verse_missing") && !codes(&f).contains(&"range_verses_not_found"), "{:?}", codes(&f));
}

#[test]
fn a_reference_none_of_whose_verse_parts_can_be_read_is_a_finding() {
    let mut findings = Vec::new();
    let verses = doc_stet::refs::expand_verses("5a", &product(), "Jude 1:5a", &mut findings);
    assert!(verses.is_empty() && findings.iter().any(|f| f.code == "verse_part_dropped"), "{findings:?}");
    // the entry built from it says that its cell stays empty because the verse part was not understood
    let (e, f) = entry(&[], &product());
    assert!(e.source_text.is_empty() && e.target_text.is_empty());
    assert!(codes(&f).contains(&"verse_reference_not_understood"), "{:?}", codes(&f));
}
