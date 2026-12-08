#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Chinese Union Version (`WA-Catalog/zh_cuv`, the Rust-only augmented repository of `docs/AUGMENTED.md`) through the verse model, against the platform's verse tables
//! (`BOOK_CHAPTER_VERSES`, DOC's English counts): 66 books, the chapter count and the verse numbers of every chapter, and that every verse has text.
//!
//! `DOC_VERSE_PINS` names the directory of pinned checkouts (CI: the `verse-corpus` job fetches `fixtures/zh_cuv_pin.json` into it, as `<pins>/zh_cuv/`); without it, or
//! without that directory, the test says so and passes. `DOC_ZH_CUV_REPORT` names a file the report is written to.
//!
//! The differences are **not** hidden: the known ones (the verses the CUV leaves out where the Greek text it follows has none, and Revelation 12:18) are listed in
//! `KNOWN`, each with its reason; the test fails on any other difference and on any listed one that has gone away (so the list is the repository's, not a guess).

use std::fmt::Write as _;
use std::path::PathBuf;

use doc_verse::{english_verse_count, BookVerses, Compat};

/// `(book, chapter, verse in the table but not in the file, verse in the file but not in the table)`.
const KNOWN: &[(&str, u32, &str, &str)] = &[
    ("mat", 18, "11", ""), // the verse the CUV omits (not in the Greek text it follows)
    ("mat", 23, "14", ""),
    ("mrk", 7, "16", ""),
    ("mrk", 15, "28", ""),
    ("luk", 17, "36", ""),
    ("luk", 23, "17", ""),
    ("jhn", 5, "4", ""),
    ("jhn", 7, "53", ""), // the passage 7:53-8:11 is whole in chapter 8 here; only the number 7:53 of the table is not in the file
    ("act", 8, "37", ""),
    ("act", 15, "34", ""),
    ("act", 24, "7", ""),
    ("act", 28, "29", ""),
    ("rev", 12, "", "18"), // the CUV (like the Greek verse division) has the English 13:1 as 12:18: the table's 12 has 17 verses, the file's 18
];

#[test]
fn the_chinese_union_version_matches_the_verse_tables_but_for_the_known_differences() {
    let Ok(pins) = std::env::var("DOC_VERSE_PINS") else {
        eprintln!("DOC_VERSE_PINS is not set: the zh_cuv test needs the checkout (CI: the `verse-corpus` job); skipped");
        return;
    };
    let dir = PathBuf::from(pins).join("zh_cuv");
    if !dir.is_dir() {
        eprintln!("{} is not there: skipped", dir.display());
        return;
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "usfm")).collect();
    files.sort();
    assert_eq!(files.len(), 66, "66 USFM books");
    let compat = Compat::as_built();
    let mut report = String::new();
    let mut found: Vec<(String, u32, String, String)> = Vec::new();
    let (mut chapters, mut verses) = (0usize, 0usize);
    for f in &files {
        let name = f.file_name().unwrap().to_string_lossy().to_lowercase();
        let code = name.trim_end_matches(".usfm").rsplit('-').next().unwrap().to_string();
        let counts: Vec<u16> = (1u32..).map_while(|c| english_verse_count(&code, c).ok()).collect();
        assert!(!counts.is_empty(), "{code}: not a book of the table");
        let source = std::fs::read_to_string(f).unwrap();
        let source = doc_lookup::pytext::remove_xml_incompatible_chars(&source);
        let source = doc_canon::chapter_labels::remove_chapter_labels(&source);
        let source = doc_verse::source::for_compat(&source, &compat).into_owned();
        let bv: BookVerses = BookVerses::from_usfm(&doc_usfm::usfm::parse_book(&source));
        assert!(bv.has_text(), "{code}: no text");
        assert_eq!(bv.chapters.len(), counts.len(), "{code}: chapters in the file against the table");
        for (i, count) in counts.iter().enumerate() {
            let number = u32::try_from(i + 1).unwrap();
            let ch = bv.chapter(number).unwrap_or_else(|| panic!("{code} {number}: chapter missing"));
            chapters += 1;
            let mut numbers: Vec<u32> = Vec::new();
            for v in &ch.verses {
                verses += 1;
                assert!(!v.flat(&compat).trim().is_empty(), "{code} {number}:{}: empty verse", v.label);
                numbers.extend(u32::from(v.first)..=u32::from(v.last));
            }
            for n in 1..=u32::from(*count) {
                if !numbers.contains(&n) {
                    found.push((code.clone(), number, n.to_string(), String::new()));
                }
            }
            for n in numbers.iter().filter(|n| **n > u32::from(*count)) {
                found.push((code.clone(), number, String::new(), n.to_string()));
            }
        }
    }
    for (b, c, miss, extra) in &found {
        writeln!(report, "{b} {c}: {}", if extra.is_empty() { format!("verse {miss} of the table is not in the file") } else { format!("verse {extra} of the file is beyond the table") }).unwrap();
    }
    writeln!(report, "{} books, {chapters} chapters, {verses} verses; {} differences from the tables", files.len(), found.len()).unwrap();
    eprintln!("{report}");
    if let Ok(path) = std::env::var("DOC_ZH_CUV_REPORT") {
        std::fs::write(path, &report).unwrap();
    }
    let known: Vec<(String, u32, String, String)> = KNOWN.iter().map(|(b, c, m, e)| ((*b).into(), *c, (*m).into(), (*e).into())).collect();
    let unexpected: Vec<_> = found.iter().filter(|f| !known.contains(f)).collect();
    let gone: Vec<_> = known.iter().filter(|k| !found.contains(k)).collect();
    assert!(unexpected.is_empty(), "differences nobody listed: {unexpected:?}");
    assert!(gone.is_empty(), "listed differences that are not there any more (the repository changed): {gone:?}");
}
