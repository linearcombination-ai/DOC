#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The four reading flags of STET, on in the product default since the captain's call of 2026-12-10 and off in `as_built` (Python's behaviour, the test oracle):
//! S2 `badge_counts_references` (the occurrence badge counts references on both sides; the note marker is not part of a reference's identity), S5 `localize_any_tail`
//! (one to three asterisks in parentheses at the end are a note marker, taken off first; the book name is the language's), S7 `skip_suspect_rows` (a completely
//! empty row is skipped and said; a probable header row is kept and named by a warning), S21 `heading_separator` (a comma and a space between the words of a heading).
//! The unit tests use the shapes of the real files; `the_13_bundled_files_before_and_after` measures the real STET input files (`backend/stet/data`).

mod support;

use std::collections::BTreeMap;

use doc_stet::refs::{extract_chapter_and_beyond, parse_ref, passage_identity, split_star_marker};
use doc_stet::{build_entries, read_source, BuildInput, Compat, Finding, LoadedBook, PassageEntry, PassageRefDto, Severity, WordEntry, WordEntryDto};
use doc_verse::{BookVerses, ChapterVerses, Line, LineKind, VerseText};
use doc_wordread::{Para, Row, SourceTable, Table};
use support::{bundled, ctx, english, fixture, pairs};

fn product() -> Compat {
    Compat::from_values(None, None).unwrap()
}

fn as_built() -> Compat {
    Compat::from_values(Some("as_built"), None).unwrap()
}

fn codes(f: &[Finding]) -> Vec<&str> {
    f.iter().map(|f| f.code.as_str()).collect()
}

// --- S5 and S2: the reference ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn one_to_three_asterisks_in_parentheses_are_a_note_marker_after_a_verse_a_range_or_a_list() {
    for (reference, passage, marker) in [
        ("John 3:16 (*)", "John 3:16", Some("(*)")),
        ("John 3:16 (**)", "John 3:16", Some("(**)")),
        ("John 3:16 (***)", "John 3:16", Some("(***)")),
        ("John 3:16(***)", "John 3:16", Some("(***)")),
        ("John 3:16-17 (***)", "John 3:16-17", Some("(***)")),
        ("Jude 1:5, 7-9 (**)", "Jude 1:5, 7-9", Some("(**)")),
        ("1 John 2:1,3 (*)", "1 John 2:1,3", Some("(*)")),
        ("John 3:16", "John 3:16", None),
        ("John 3:16 ", "John 3:16", None),
    ] {
        assert_eq!(split_star_marker(reference), (passage, marker), "{reference}");
        assert_eq!(passage_identity(reference), passage, "{reference}");
    }
    // a tail that is not a run of asterisks is not a marker: it stays part of the reference, as before
    for reference in ["John 3:16 (cf. 4:2)", "John 3:16 (*a)", "John 3:16 ()", "John 3:16 (* 1)", "John 3:16 (**) and more", "John 3:16 (****)", "John 3:16 ( * )"] {
        assert_eq!(passage_identity(reference), reference, "{reference}");
        assert_eq!(split_star_marker(reference).1, None, "{reference}");
    }
}

#[test]
fn the_tail_with_a_marker_is_recognised_with_the_flag_and_only_a_star_tail_as_built() {
    let (on, off) = (product(), as_built());
    for (reference, tail) in [
        ("John 3:16 (*)", "3:16 (*)"),
        ("John 3:16 (**)", "3:16 (**)"),
        ("John 3:16 (***)", "3:16 (***)"),
        ("John 3:16-17 (***)", "3:16-17 (***)"),
        ("John 3:16,18 (**)", "3:16,18 (**)"),
        ("John 3:16, 18-20 (*)", "3:16, 18-20 (*)"),
        ("John 3:16(***)", "3:16(***)"),
        ("John 3:16-17", "3:16-17"),
        ("John 3:16", "3:16"),
        ("Juan 3:16 ", "3:16"),
    ] {
        assert_eq!(extract_chapter_and_beyond(reference, &on).as_deref(), Some(tail), "{reference}");
    }
    // not a star marker: the source's book name is kept, with or without the flag
    for reference in ["John 3:16 (cf. 4:2)", "John 3:16 (see)", "John 3:16 (*a)", "John 3:16 and 17", "John 3:16 (****)"] {
        assert_eq!(extract_chapter_and_beyond(reference, &on), None, "{reference}");
    }
    // as built only a single verse followed by `(*)` or `(**)` has a tail
    assert_eq!(extract_chapter_and_beyond("John 3:16 (**)", &off).as_deref(), Some("3:16 (**)"));
    for reference in ["John 3:16 (***)", "John 3:16-17", "John 3:16-17 (**)", "John 3:16,18 (*)"] {
        assert_eq!(extract_chapter_and_beyond(reference, &off), None, "{reference}");
    }
}

fn line(text: &str) -> Line {
    Line { kind: LineKind::Prose, marker: "p".into(), level: 0, text: text.into() }
}

fn verse(n: u16, text: &str) -> VerseText {
    VerseText { label: n.to_string(), written: n.to_string(), first: n, last: n, glued: false, lines: vec![line(text)], bare_lines: None, headings: Vec::new() }
}

fn loaded(lang: &str, name: &str) -> LoadedBook {
    LoadedBook {
        lang: lang.into(),
        resource_type_name: doc_l10n::resource_type_name("ulb").unwrap().to_string(),
        national_book_name: name.into(),
        verses: BookVerses { book: "jhn".into(), chapters: vec![ChapterVerses { number: 3, verses: (14..=20).map(|n| verse(n, &format!("text {n}"))).collect() }] },
    }
}

/// A reference as the parser makes it (`John 3:16-17 (***)`: book, chapter, the verse part as written, the comment), with its verses as the parser expands them.
fn passage(source: &str, verses: &[&str]) -> PassageRefDto {
    let (book, rest) = source.split_once(" 3:").unwrap();
    PassageRefDto {
        lang0_code: "en".into(),
        lang1_code: "es-419".into(),
        book_code: "jhn".into(),
        book_name: book.into(),
        chapter_num: 3,
        source_reference: source.into(),
        // the parser's target reference: the target language's name, the chapter and the verse part (the comment is not in it)
        target_reference: format!("Juan 3:{}", rest.split('(').next().unwrap()),
        verse_refs: verses.iter().map(|v| (*v).to_string()).collect(),
        source_text_with_bolding: None,
    }
}

fn entry(refs: Vec<PassageRefDto>) -> WordEntryDto {
    WordEntryDto { words: vec!["love".into()], strongs_numbers: String::new(), definition: "A definition.".into(), passage_ref_dtos: refs, bolded_phrases: Vec::new() }
}

fn build(dtos: &[WordEntryDto], compat: &Compat) -> (Vec<PassageEntry>, Vec<Finding>) {
    let (src, tgt) = ([loaded("en", "John")], [loaded("es-419", "Juan")]);
    let input = BuildInput { lang0: "en", lang1: "es-419", lang0_type: "ulb", lang1_type: "ulb", dtos, source_books: &src, target_books: &tgt };
    let out = build_entries(&input, compat).unwrap();
    (out.entries.into_iter().flat_map(|e| e.passage_entries).collect(), out.findings)
}

fn badges(passages: &[PassageEntry]) -> Vec<(i64, i64)> {
    passages.iter().map(|p| (p.occurrence_index, p.occurrence_total)).collect()
}

#[test]
fn a_range_that_occurs_once_is_one_of_one_not_one_of_two() {
    let dtos = [entry(vec![passage("John 3:16-17", &["16", "17"])])];
    let (on, _) = build(&dtos, &product());
    assert_eq!(badges(&on), [(1, 1)], "the badge counts references on both sides (and (1/1) is not printed: a badge shows when the total is above one)");
    // as built the total counts verses: the badge says (1/2) and no (2/2) ever follows
    let (off, _) = build(&dtos, &as_built());
    assert_eq!(badges(&off), [(1, 2)]);
}

#[test]
fn a_reference_and_the_same_reference_with_a_note_marker_are_one_passage_for_the_count() {
    let dtos = [
        entry(vec![passage("John 3:16", &["16"])]),
        entry(vec![passage("John 3:16 (*)", &["16"])]),
        entry(vec![passage("John 3:16 (***)", &["16"])]),
        entry(vec![passage("John 3:17", &["17"])]),
    ];
    let (on, _) = build(&dtos, &product());
    assert_eq!(badges(&on), [(1, 3), (2, 3), (3, 3), (1, 1)], "X, X (*) and X (***) are one identity; John 3:17 is another");
    // the marker is printed as written, on the localised reference
    let refs: Vec<&str> = on.iter().map(|p| p.source_reference.as_str()).collect();
    assert_eq!(refs, ["John 3:16", "John 3:16 (*)", "John 3:16 (***)", "John 3:17"]);
    // as built the marker is part of the key, so each is counted alone
    let (off, _) = build(&dtos, &as_built());
    assert_eq!(badges(&off), [(1, 1), (1, 1), (1, 1), (1, 1)]);
}

#[test]
fn a_range_and_the_same_range_with_a_marker_count_together_and_each_adds_one() {
    let dtos = [entry(vec![passage("John 3:16-18", &["16", "17", "18"])]), entry(vec![passage("John 3:16-18 (***)", &["16", "17", "18"])])];
    let (on, _) = build(&dtos, &product());
    assert_eq!(badges(&on), [(1, 2), (2, 2)]);
    // as built: 3 verses each under its own key (the marker), so (1/3) and (1/3)
    let (off, _) = build(&dtos, &as_built());
    assert_eq!(badges(&off), [(1, 3), (1, 3)]);
}

#[test]
fn a_tail_that_is_not_a_star_marker_stays_part_of_the_identity() {
    let dtos = [entry(vec![passage("John 3:16", &["16"])]), entry(vec![passage("John 3:16 (cf. 4:2)", &["16"])])];
    let (on, f) = build(&dtos, &product());
    assert_eq!(badges(&on), [(1, 1), (1, 1)]);
    // the second keeps the source's book name, and a finding says so
    assert_eq!(on[1].source_reference, "John 3:16 (cf. 4:2)");
    assert!(codes(&f).contains(&"reference_tail_not_localized"), "{:?}", codes(&f));
}

#[test]
fn the_language_s_book_name_is_used_whatever_the_marker() {
    // the source book's national name is "Johannes" here, so a localised reference differs from the one the file wrote
    let (src, tgt) = ([loaded("en", "Johannes")], [loaded("es-419", "Juan")]);
    let dtos: Vec<WordEntryDto> = [
        ("John 3:16 (*)", vec!["16"]),
        ("John 3:16 (***)", vec!["16"]),
        ("John 3:16-17", vec!["16", "17"]),
        ("John 3:16-17 (***)", vec!["16", "17"]),
        ("John 3:16, 18-19 (**)", vec!["16", "18", "19"]),
    ]
    .iter()
    .map(|(r, v)| entry(vec![passage(r, v)]))
    .collect();
    let input = BuildInput { lang0: "en", lang1: "es-419", lang0_type: "ulb", lang1_type: "ulb", dtos: &dtos, source_books: &src, target_books: &tgt };
    let on = build_entries(&input, &product()).unwrap();
    let got: Vec<&str> = on.entries.iter().map(|e| e.passage_entries[0].source_reference.as_str()).collect();
    assert_eq!(got, ["Johannes 3:16 (*)", "Johannes 3:16 (***)", "Johannes 3:16-17", "Johannes 3:16-17 (***)", "Johannes 3:16, 18-19 (**)"]);
    let target: Vec<&str> = on.entries.iter().map(|e| e.passage_entries[0].target_reference.as_str()).collect();
    assert_eq!(target, ["Juan 3:16", "Juan 3:16", "Juan 3:16-17", "Juan 3:16-17", "Juan 3:16, 18-19"], "the target reference has no marker and no trailing space");
    // as built only a single verse with (*) or (**) takes the language's name; the others keep the file's
    let off = build_entries(&input, &as_built()).unwrap();
    let got: Vec<&str> = off.entries.iter().map(|e| e.passage_entries[0].source_reference.as_str()).collect();
    assert_eq!(got, ["Johannes 3:16 (*)", "John 3:16 (***)", "John 3:16-17", "John 3:16-17 (***)", "John 3:16, 18-19 (**)"]);
}

#[test]
fn the_reference_pattern_reads_a_marker_after_a_range_and_the_parsed_reference_keeps_it() {
    let (en, l0, l1) = (english(), vec![("jhn".to_string(), "John".to_string())], vec![("jhn".to_string(), "Juan".to_string())]);
    let c = ctx("en", "es-419", &l0, &l1, &en);
    let mut findings = Vec::new();
    let p = parse_ref("John 3:16-17 (***)", &c, None, &product(), "table 1, row 2", &mut findings).unwrap();
    assert_eq!(p.dto.source_reference, "John 3:16-17 (***)");
    assert_eq!(p.dto.verse_refs, ["16", "17"]);
    assert_eq!(passage_identity(&p.dto.source_reference), "John 3:16-17");
    assert!(findings.is_empty(), "{findings:?}");
}

// --- S7: the rows ---------------------------------------------------------------------------------------------------------------------------------------

fn row(cells: &[&str]) -> Row {
    Row { cells: cells.iter().map(|c| (*c).to_string()).collect(), definition: cells.get(1).map(|c| vec![Para { text: (*c).to_string(), style: Some("Normal".into()) }]).unwrap_or_default() }
}

fn read(rows: Vec<Row>, compat: &Compat) -> doc_stet::ReadResult {
    let (en, l0, l1) = (english(), vec![("jhn".to_string(), "John".to_string())], vec![("jhn".to_string(), "Juan".to_string())]);
    read_source(&SourceTable { tables: vec![Table { rows }] }, &ctx("en", "es-419", &l0, &l1, &en), compat)
}

fn finding<'a>(f: &'a [Finding], code: &str) -> Vec<&'a Finding> {
    f.iter().filter(|f| f.code == code).collect()
}

#[test]
fn a_completely_empty_row_is_skipped_and_an_info_finding_names_its_row() {
    let rows = || vec![row(&["love", "Affection.", "John 3:16", ""]), row(&["", "", "", ""]), row(&["  ", "\n", "", ""]), row(&["hate", "Dislike.", "John 3:17", ""])];
    let on = read(rows(), &product());
    assert_eq!(on.dtos.iter().map(|d| d.words[0].as_str()).collect::<Vec<_>>(), ["love", "hate"], "no entry is made of an empty row");
    let empty = finding(&on.findings, "source_row_empty");
    assert_eq!(empty.len(), 2, "{:?}", codes(&on.findings));
    assert!(empty.iter().all(|f| f.severity == Severity::Info));
    assert_eq!(empty[0].location.as_deref(), Some("table 1, row 2"));
    assert_eq!(empty[1].location.as_deref(), Some("table 1, row 3"));
    assert!(empty[0].message.contains("row 2") && empty[0].message.contains("skipped"), "{}", empty[0].message);
    // as built the empty row is an entry with the word "" (and a quiet finding)
    let off = read(rows(), &as_built());
    assert_eq!(off.dtos.len(), 4);
    assert_eq!(off.dtos[1].words, [""]);
    assert!(finding(&off.findings, "source_row_empty").is_empty());
}

#[test]
fn a_row_with_a_definition_but_no_word_is_not_empty_and_keeps_its_content() {
    let on = read(vec![row(&["love", "Affection.", "John 3:16", ""]), row(&["", "A definition with no word.", "", ""])], &product());
    assert_eq!(on.dtos.len(), 2, "nothing is lost without a finding");
    assert!(on.dtos[1].definition.contains("no word"));
    assert!(finding(&on.findings, "source_row_empty").is_empty());
    assert!(!finding(&on.findings, "source_row_suspect").is_empty(), "the old quiet finding says an entry was made of it all the same");
}

#[test]
fn a_header_row_is_kept_and_named_by_a_warning() {
    // the real Bulgarian file's first row: Terms / Definition / References
    let rows = || vec![row(&["Terms", "Definition", "References"]), row(&["love", "Affection.", "John 3:16"])];
    let on = read(rows(), &product());
    assert_eq!(on.dtos.len(), 2, "the header row is not skipped: it stays an entry, as before");
    assert_eq!(on.dtos[0].words, ["Terms"]);
    let w = finding(&on.findings, "source_header_row");
    assert_eq!(w.len(), 1, "{:?}", codes(&on.findings));
    assert_eq!(w[0].severity, Severity::Warning);
    assert_eq!(w[0].location.as_deref(), Some("table 1, row 1"));
    assert!(w[0].message.contains("row 1") && w[0].message.contains("\"Terms\""), "names the row and its first cell: {}", w[0].message);
    // its unreadable reference cell is reported as before
    assert!(codes(&on.findings).contains(&"reference_unparsed"));
    // as built: an entry, and the quiet finding only
    let off = read(rows(), &as_built());
    assert_eq!(off.dtos.len(), 2);
    assert!(finding(&off.findings, "source_header_row").is_empty());
}

#[test]
fn only_the_first_row_with_no_reference_cell_content_is_a_header() {
    // a first row with a reference that could not be read (it has digits) is an entry with its own warning, not a header
    let on = read(vec![row(&["love", "Affection.", "Jhn 3.16"]), row(&["hate", "Dislike.", "John 3:17"])], &product());
    assert!(finding(&on.findings, "source_header_row").is_empty());
    assert!(codes(&on.findings).contains(&"reference_unparsed"));
    // the second row with no reference is not a header (only the first row of a table can be)
    let on = read(vec![row(&["love", "Affection.", "John 3:16"]), row(&["hate", "Dislike.", ""])], &product());
    assert!(finding(&on.findings, "source_header_row").is_empty());
    assert_eq!(on.dtos.len(), 2);
    // a first row with a bold list is an entry
    let on = read(vec![row(&["love", "Affection.", "", "love, loved"])], &product());
    assert!(finding(&on.findings, "source_header_row").is_empty());
}

#[test]
fn an_empty_first_row_is_empty_not_a_header() {
    let on = read(vec![row(&["", "", ""]), row(&["love", "Affection.", "John 3:16"])], &product());
    assert_eq!(on.dtos.len(), 1);
    assert_eq!(finding(&on.findings, "source_row_empty").len(), 1);
    assert!(finding(&on.findings, "source_header_row").is_empty());
}

// --- S21: the heading words -----------------------------------------------------------------------------------------------------------------------------

#[test]
fn two_headwords_are_joined_with_a_comma_and_a_space_with_and_without_strongs_numbers() {
    let e = |words: &[&str], strongs: &str| WordEntry { words: words.iter().map(|w| (*w).to_string()).collect(), strongs_numbers: strongs.into(), ..WordEntry::default() };
    for compat in [product(), Compat::fixed()] {
        assert_eq!(doc_stet::job::heading(&e(&["love", "loved"], ""), &compat), "love, loved");
        assert_eq!(doc_stet::job::heading(&e(&["love", "loved"], "G25"), &compat), "love, loved (G25)");
        assert_eq!(doc_stet::job::heading(&e(&["love"], "G25"), &compat), "love (G25)");
    }
    assert_eq!(doc_stet::job::heading(&e(&["love", "loved"], ""), &as_built()), "loveloved");
    assert_eq!(doc_stet::job::heading(&e(&["love", "loved"], "G25"), &as_built()), "love,loved (G25)");
}

// --- the real files -------------------------------------------------------------------------------------------------------------------------------------

/// Before (`as_built`) and after (the product default) on the 13 real STET input files: how many references carry a run of three or more asterisks, a range or a list
/// before the marker, how many tails the language's book name now reaches, the rows skipped and the header rows named, the headings that change; and, on the 7 real
/// pairs of the oracle, the badges. Printed for the report (`--nocapture`) and pinned, so a change of the reader or of the rules shows.
#[test]
fn the_13_bundled_files_before_and_after() {
    let oracle = fixture("stet_oracle.json.gz");
    let en = english();
    let mut t: BTreeMap<&str, usize> = BTreeMap::new();
    for (lang, rec) in oracle["f1"].as_object().unwrap() {
        let l0 = pairs(&rec["book_lists"][lang.as_str()]);
        let l1 = pairs(&rec["book_lists"]["en"]);
        let table = read_stet_file(lang);
        let c = ctx(lang, "en", &l0, &l1, &en);
        let before = read_source(&table, &c, &as_built());
        let after = read_source(&table, &c, &product());
        let mut per: BTreeMap<&str, usize> = BTreeMap::new();
        let bump = |k: &'static str, per: &mut BTreeMap<&str, usize>, t: &mut BTreeMap<&str, usize>| {
            *per.entry(k).or_default() += 1;
            *t.entry(k).or_default() += 1;
        };
        for d in &before.dtos {
            for p in &d.passage_ref_dtos {
                bump("references", &mut per, &mut t);
                let marker = split_star_marker(&p.source_reference).1;
                let passage = split_star_marker(&p.source_reference).0;
                let multi = passage.rsplit(':').next().is_some_and(|v| v.contains(',') || v.contains('-'));
                if let Some(m) = marker {
                    bump("with a star marker", &mut per, &mut t);
                    if m.matches('*').count() >= 3 {
                        bump("marker of 3 or more stars", &mut per, &mut t);
                    }
                    if multi {
                        bump("a range or list before the marker", &mut per, &mut t);
                    }
                }
                if extract_chapter_and_beyond(&p.source_reference, &as_built()).is_none() && extract_chapter_and_beyond(&p.source_reference, &product()).is_some() {
                    bump("tail now recognised (the language's book name)", &mut per, &mut t);
                }
                if extract_chapter_and_beyond(&p.source_reference, &product()).is_none() {
                    bump("tail still not recognised (not a star marker)", &mut per, &mut t);
                }
            }
        }
        per.insert("entries as built", before.dtos.len());
        per.insert("entries now", after.dtos.len());
        *t.entry("entries as built").or_default() += before.dtos.len();
        *t.entry("entries now").or_default() += after.dtos.len();
        for (code, key) in [("source_row_empty", "empty rows skipped"), ("source_header_row", "header rows named")] {
            let n = after.findings.iter().filter(|f| f.code == code).count();
            per.insert(key, n);
            *t.entry(key).or_default() += n;
            for f in after.findings.iter().filter(|f| f.code == code) {
                eprintln!("ROWFINDING {lang} [{:?}] {}: {}", f.severity, f.code, f.message);
            }
        }
        for d in &after.dtos {
            let e = WordEntry { words: d.words.clone(), strongs_numbers: d.strongs_numbers.clone(), ..WordEntry::default() };
            if doc_stet::job::heading(&e, &as_built()) != doc_stet::job::heading(&e, &product()) {
                bump("headings that change", &mut per, &mut t);
            }
        }
        eprintln!("READING {lang}: {per:?}");
    }
    eprintln!("READING all 13: {t:?}");
    // pinned (measured 2026-12-10): every one of the 143 references with a marker of three stars gets the language's book name now, none of the real references has a range or a
    // list before a marker (all shipped references are single verses), and the one empty row (sw, row 18) and the one header row (bg, row 1) are named
    let n = |k: &str| t.get(k).copied().unwrap_or(0);
    assert_eq!((n("references"), n("with a star marker"), n("marker of 3 or more stars"), n("a range or list before the marker")), (18128, 965, 143, 0));
    assert_eq!((n("tail now recognised (the language's book name)"), n("tail still not recognised (not a star marker)")), (143, 0));
    assert_eq!((n("entries as built"), n("entries now"), n("empty rows skipped"), n("header rows named"), n("headings that change")), (1324, 1323, 1, 1, 177));
    // the 7 real pairs: the badges (S2) with the other flags as the default, the badge flag off and on
    let books = support::typed_books();
    let (mut passages, mut shown_before, mut shown_after, mut changed) = (0, 0, 0, 0);
    let (mut wrong_before, mut names_source, mut names_target) = (0, 0, 0);
    for (name, doc) in oracle["docs"].as_object().unwrap() {
        if doc["request"].is_null() || doc.get("crafted").is_some_and(|c| c.as_bool() == Some(true)) {
            continue;
        }
        let on = entries_of(&oracle, doc, &books, &product());
        let off = entries_of(&oracle, doc, &books, &product().with_overrides("-badge_counts_references,-localize_any_tail").unwrap());
        assert_eq!(on.len(), off.len());
        let (mut doc_changed, mut doc_before, mut doc_after) = (0, 0, 0);
        for (a, b) in on.iter().zip(&off) {
            for (p, q) in a.passage_entries.iter().zip(&b.passage_entries) {
                passages += 1;
                if q.occurrence_total > 1 {
                    shown_before += 1;
                    doc_before += 1;
                }
                if p.occurrence_total > 1 {
                    shown_after += 1;
                    doc_after += 1;
                }
                if p.source_reference != q.source_reference {
                    names_source += 1;
                }
                if p.target_reference != q.target_reference {
                    names_target += 1;
                }
                if (p.occurrence_index, p.occurrence_total) != (q.occurrence_index, q.occurrence_total) {
                    changed += 1;
                    doc_changed += 1;
                    if q.occurrence_total > 1 && p.occurrence_total == 1 {
                        wrong_before += 1;
                    }
                }
            }
        }
        eprintln!("BADGES {name}: badges shown before {doc_before}, after {doc_after}, passages whose (i/n) changes {doc_changed}");
    }
    eprintln!("BADGES all: {passages} passages, badge shown {shown_before} before and {shown_after} after, {changed} passages change, {wrong_before} of them a badge shown for a reference that occurs once");
    eprintln!("NAMES all: the language's book name changes the source reference of {names_source} passages and the target reference of {names_target} (of {passages})");
    assert_eq!((passages, shown_before, shown_after, changed, wrong_before), (9728, 2666, 2890, 236, 0));
}

fn read_stet_file(lang: &str) -> SourceTable {
    doc_wordread::read_stet(&bundled(lang)).expect("reads").value
}

fn entries_of(oracle: &serde_json::Value, doc: &serde_json::Value, books: &std::collections::HashMap<(String, String, String), BookVerses>, compat: &Compat) -> Vec<WordEntry> {
    let req: doc_stet::StetRequest = serde_json::from_value(doc["request"].clone()).unwrap();
    let dtos_value = match doc["dtos_in_f1"].as_str() {
        Some(l) => &oracle["f1"][l]["dtos"],
        None => &doc["dtos"],
    };
    let dtos: Vec<WordEntryDto> = serde_json::from_value(dtos_value.clone()).unwrap();
    let types = |l: &str| -> Vec<String> { doc["resource_types"][l]["types"].as_array().unwrap().iter().map(|t| t[0].as_str().unwrap().to_string()).collect() };
    let p = doc_stet::plan(&req.lang0_code, &req.lang1_code, &types(&req.lang0_code), &types(&req.lang1_code), &pairs(&doc["lang0_book_codes_and_names"]));
    build_entries(
        &BuildInput { lang0: &req.lang0_code, lang1: &req.lang1_code, lang0_type: &p.lang0_type, lang1_type: &p.lang1_type, dtos: &dtos, source_books: &support::loaded(doc, "lang0", books), target_books: &support::loaded(doc, "lang1", books) },
        compat,
    )
    .unwrap()
    .entries
}
