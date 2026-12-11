//! The product default of Passages (the captain's call: the platform never drops, reorders, glues together or inserts source text): every one of the five text flags
//! is on when nothing is set, each one visible in the built passages, and each case where the source text cannot be used in full is a finding, not a silent gap.
//! The same inputs under `as_built` (Python's text, reachable only by naming it) show what each flag changes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod support;

use doc_passages::{build, Built, Compat, LangInput, PassagesRequest};
use doc_verse::BookVerses;
use serde_json::json;
use support::repo_root;

fn product() -> Compat {
    Compat::from_values(None, None).unwrap()
}

fn as_built() -> Compat {
    Compat::from_values(Some("as_built"), None).unwrap()
}

/// A book as the job reads it under `compat` (the source transform of the two tight flags, then the parse).
fn book(usfm: &str, compat: &Compat) -> BookVerses {
    let source = doc_verse::source::for_compat(usfm, &compat.verse()).into_owned();
    BookVerses::from_usfm(&doc_usfm::usfm::parse_book(&source))
}

fn request(book_code: &str, start_chapter: i64, start: &str, end_chapter: Option<i64>, end: Option<&str>) -> PassagesRequest {
    serde_json::from_value(json!({
        "bible_references": [{"is_available": true, "reference": {"book_code": book_code, "book_name": book_code, "end_chapter": end_chapter, "end_chapter_verse_ref": end, "lang_code": "en", "start_chapter": start_chapter, "start_chapter_verse_ref": start}}],
        "lang0_code": "en", "lang0_name": "English", "lang1_code": null, "lang1_name": null
    }))
    .unwrap()
}

fn built(usfm: &str, req: &PassagesRequest, compat: &Compat) -> Built {
    let b = book(usfm, compat);
    let none = LangInput { usfm_type: "ulb", books: &[], scheme: None };
    build(req, &LangInput { usfm_type: "ulb", books: &[b], scheme: None }, &none, compat).unwrap()
}

fn text(b: &Built) -> String {
    b.rows.iter().filter_map(|r| r.lang0.as_ref()).flat_map(|p| p.verses.iter()).flat_map(|v| v.paragraphs.iter().cloned()).collect::<Vec<_>>().join(" | ")
}

fn codes(b: &Built) -> Vec<String> {
    b.findings.iter().map(|f| f.code.clone()).collect()
}

const JOHN: &str = "\\id JHN\n\\c 3\n\\p\n\\v 35 The Father loves the Son.\n\\v 36 Whoever believes has life.\n\\c 4\n\\p\n\\v 1 Chapter four, verse one.\n\\v 2 Chapter four, verse two.\n\\c 5\n\\p\n\\v 1 Chapter five, verse one.\n\\v 2 Chapter five, verse two.\n";

#[test]
fn middle_chapters_are_shown_and_a_finding_says_so() {
    let req = request("jhn", 3, "35", Some(5), Some("2"));
    let b = built(JOHN, &req, &product());
    let t = text(&b);
    assert!(t.contains("The Father loves the Son.") && t.contains("Chapter four, verse one.") && t.contains("Chapter four, verse two.") && t.contains("Chapter five, verse two."), "{t}");
    assert!(codes(&b).contains(&"cross_chapter_middle_included".to_string()), "{:?}", codes(&b));
    let f = b.findings.iter().find(|f| f.code == "cross_chapter_middle_included").unwrap();
    assert!(f.message.contains('4'), "the finding names chapter 4: {}", f.message);
    // as built chapter 4 is skipped, and that is a finding too (nothing silent in either set)
    let a = built(JOHN, &req, &as_built());
    assert!(!text(&a).contains("Chapter four, verse one."), "{}", text(&a));
    assert!(codes(&a).contains(&"cross_chapter_middle_skipped".to_string()), "{:?}", codes(&a));
}

#[test]
fn a_range_with_adjacent_chapters_has_no_middle_finding() {
    let req = request("jhn", 3, "35", Some(4), Some("2"));
    let b = built(JOHN, &req, &product());
    assert!(!codes(&b).iter().any(|c| c.starts_with("cross_chapter_middle")), "{:?}", codes(&b));
}

#[test]
fn a_chapter_the_book_does_not_have_is_a_finding_not_a_silent_gap() {
    // the book has chapters 3 and 5 only: the range 3:35-5:2 needs 4 as well
    let usfm = "\\id JHN\n\\c 3\n\\p\n\\v 35 The Father loves the Son.\n\\v 36 Whoever believes has life.\n\\c 5\n\\p\n\\v 1 Chapter five, verse one.\n\\v 2 Chapter five, verse two.\n";
    let b = built(usfm, &request("jhn", 3, "35", Some(5), Some("2")), &product());
    let f = b.findings.iter().find(|f| f.code == "chapter_not_found").unwrap_or_else(|| panic!("{:?}", codes(&b)));
    assert!(f.message.contains('4'), "{}", f.message);
    // a single-chapter reference to a chapter that is not there
    let b = built(usfm, &request("jhn", 9, "1", None, None), &product());
    assert!(codes(&b).contains(&"chapter_not_found".to_string()), "{:?}", codes(&b));
}

#[test]
fn headings_stay_out_of_the_verse() {
    let usfm = "\\id JUD\n\\c 1\n\\p\n\\v 1 First verse.\n\\s A section heading\n\\p\n\\v 2 Second verse.\n";
    let req = request("jud", 1, "1", None, None);
    let p = text(&built(usfm, &req, &product()));
    assert!(p.contains("First verse.") && !p.contains("A section heading"), "{p}");
    let a = text(&built(usfm, &req, &as_built()));
    assert!(a.contains("A section heading"), "as built the heading is printed inside the verse: {a}");
}

#[test]
fn words_and_notes_are_tight_as_written() {
    let usfm = "\\id JUD\n\\c 1\n\\p\n\\v 1 \\w nôtre|strong=\"G2257\"\\w*: Dieu. \\w qu|strong=\"G1\"\\w*'il vient.\n\\v 2 Pai\\f + \\ft a note\\f*. Next.\n";
    let p = text(&built(usfm, &request("jud", 1, "1-2", None, None), &product()));
    assert!(p.contains("nôtre:") && p.contains("qu'il"), "tight word markup: {p}");
    assert!(p.contains("Pai.") && !p.contains("Pai ."), "tight notes: {p}");
    let a = text(&built(usfm, &request("jud", 1, "1-2", None, None), &as_built()));
    assert_ne!(a, p, "as built the text differs from the text as written: {a}");
}

#[test]
fn the_verse_list_is_in_numeric_order() {
    let text = std::fs::read_to_string(repo_root().join("backend/passages/data/Spiritual_Terms_Evaluation_Exhaustive_Verse_List.txt")).unwrap();
    let ours = doc_passages::verse_list::exhaustive_verse_list(&text, "en", &[], &product()).unwrap();
    let theirs = doc_passages::verse_list::exhaustive_verse_list(&text, "en", &[], &as_built()).unwrap();
    assert_ne!(ours, theirs, "as built the list is sorted as strings (19 before 2), the product's in numeric order");
    assert_eq!(ours, doc_passages::verse_list::exhaustive_verse_list(&text, "en", &[], &Compat::fixed()).unwrap());
    let n = |r: &doc_passages::BibleReference| r.start_chapter_verse_ref.parse::<i64>().unwrap_or(0);
    assert!(ours.windows(2).all(|w| w[0].book_code != w[1].book_code || w[0].start_chapter != w[1].start_chapter || n(&w[0]) <= n(&w[1])));
}
