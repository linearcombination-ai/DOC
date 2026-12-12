//! The captain's one-off fix, in both modes: unequal lists never drop or misalign a verse, a bridge's text is shown under every member with a note, a missing verse is a finding.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod support;

use doc_passages::{build, Compat, LangInput, PassagesRequest};
use doc_verse::{BookVerses, ChapterVerses, Line, LineKind, VerseText};
use serde_json::json;

fn verse(label: &str, first: u16, last: u16, text: &str) -> VerseText {
    VerseText { label: label.into(), written: label.into(), first, last, glued: false, lines: vec![Line { kind: LineKind::Prose, marker: "p".into(), level: 0, text: text.into() }], bare_lines: None, headings: Vec::new() }
}

fn book(code: &str, verses: Vec<VerseText>) -> BookVerses {
    BookVerses { book: code.into(), chapters: vec![ChapterVerses { number: 1, verses }] }
}

fn reference(book: &str, lang: &str, verses: &str) -> serde_json::Value {
    json!({"is_available": true, "reference": {"book_code": book, "book_name": book, "end_chapter": null, "end_chapter_verse_ref": null, "lang_code": lang, "start_chapter": 1, "start_chapter_verse_ref": verses}})
}

fn request(refs: Vec<serde_json::Value>) -> PassagesRequest {
    serde_json::from_value(json!({"bible_references": refs, "lang0_code": "en", "lang0_name": "English", "lang1_code": "xx", "lang1_name": "Other"})).unwrap()
}

fn modes() -> [(&'static str, Compat); 2] {
    [("as_built", Compat::as_built()), ("fixed", Compat::fixed())]
}

fn plain(b: &doc_passages::Built, col: usize) -> Vec<String> {
    b.rows
        .iter()
        .map(|r| {
            let p = if col == 0 { r.lang0.as_ref() } else { r.lang1.as_ref() };
            p.map(|p| p.verses.iter().flat_map(|v| v.paragraphs.iter().cloned()).collect::<Vec<_>>().join(" ")).unwrap_or_default()
        })
        .collect()
}

fn eight(book_code: &str, tag: &str) -> BookVerses {
    book(book_code, (1..=8).map(|n| verse(&n.to_string(), n, n, &format!("{tag}{n}"))).collect())
}

#[test]
fn unequal_lists_drop_nothing_and_misalign_nothing() {
    // English asks for 2 and 5; the other language only for 5: Python asserted, and with equal counts it paired by position
    let req = request(vec![reference("jud", "en", "2"), reference("jud", "en", "5"), reference("jud", "xx", "5")]);
    for (mode, compat) in modes() {
        let (en, xx) = (eight("jud", "en"), eight("jud", "xx"));
        let b = build(&req, &LangInput { usfm_type: "ulb", books: &[en], scheme: None }, &LangInput { usfm_type: "ulb", books: &[xx], scheme: None }, &compat).unwrap();
        assert_eq!(b.rows.len(), 2, "{mode}");
        assert_eq!(plain(&b, 0), ["en2", "en5"].map(String::from), "{mode}");
        // the 5 sits beside the 5, the 2 beside nothing
        assert_eq!(plain(&b, 1), ["", "xx5"].map(String::from), "{mode}");
        assert!(b.findings.iter().any(|f| f.code == "passage_unpaired"), "{mode}: a finding names the unpaired passage");
    }
}

#[test]
fn equal_counts_in_another_order_are_paired_by_identity() {
    let req = request(vec![reference("jud", "en", "2"), reference("jud", "en", "5"), reference("jud", "xx", "5"), reference("jud", "xx", "2")]);
    for (mode, compat) in modes() {
        let b = build(&req, &LangInput { usfm_type: "ulb", books: &[eight("jud", "en")], scheme: None }, &LangInput { usfm_type: "ulb", books: &[eight("jud", "xx")], scheme: None }, &compat).unwrap();
        assert_eq!(plain(&b, 0), ["en2", "en5"].map(String::from), "{mode}");
        assert_eq!(plain(&b, 1), ["xx2", "xx5"].map(String::from), "{mode}");
        assert!(!b.findings.iter().any(|f| f.code == "passage_unpaired"), "{mode}");
    }
}

#[test]
fn a_second_language_passage_with_no_partner_is_kept_in_a_row_of_its_own() {
    let req = request(vec![reference("jud", "en", "2"), reference("jud", "xx", "2"), reference("jud", "xx", "7")]);
    for (mode, compat) in modes() {
        let b = build(&req, &LangInput { usfm_type: "ulb", books: &[eight("jud", "en")], scheme: None }, &LangInput { usfm_type: "ulb", books: &[eight("jud", "xx")], scheme: None }, &compat).unwrap();
        assert_eq!(b.rows.len(), 2, "{mode}");
        assert_eq!(plain(&b, 0), ["en2", ""].map(String::from), "{mode}");
        assert_eq!(plain(&b, 1), ["xx2", "xx7"].map(String::from), "{mode}");
        assert!(b.findings.iter().any(|f| f.code == "passage_unpaired"), "{mode}");
    }
}

fn bridged(tag: &str) -> BookVerses {
    book("jud", vec![verse("1", 1, 1, &format!("{tag}1")), verse("2-3", 2, 3, &format!("{tag}23")), verse("4", 4, 4, &format!("{tag}4"))])
}

#[test]
fn a_bridge_shows_its_text_under_every_member_verse_with_a_note_in_both_modes() {
    // English asks for verse 3, the bridge's second member; the other language has the same bridge and is asked for 2
    let req = request(vec![reference("jud", "en", "3"), reference("jud", "xx", "2")]);
    for (mode, compat) in modes() {
        let b = build(&req, &LangInput { usfm_type: "ulb", books: &[bridged("en")], scheme: None }, &LangInput { usfm_type: "ulb", books: &[bridged("xx")], scheme: None }, &compat).unwrap();
        let (l, r) = (b.rows[0].lang0.as_ref().unwrap(), b.rows[1].lang1.as_ref().unwrap());
        assert!(l.verses[0].paragraphs.join(" ").contains("en23"), "{mode}: the bridge's text is under verse 3");
        assert!(r.verses[0].paragraphs.join(" ").contains("xx23"), "{mode}: the bridge's text is under verse 2");
        assert!(l.verses[0].bridge.is_some() && r.verses[0].bridge.is_some(), "{mode}: noted");
        assert!(b.findings.iter().any(|f| f.code == "bridge_text_under_member"), "{mode}");
        // the two passages are different verses of the same bridge: they are not the same passage, so no row hides one of them
        assert_eq!(b.rows.len(), 2, "{mode}: nothing dropped");
    }
}

#[test]
fn a_bridge_on_one_side_only_is_still_shown_beside_the_plain_verse() {
    let plain_book = book("jud", vec![verse("1", 1, 1, "xx1"), verse("2", 2, 2, "xx2"), verse("3", 3, 3, "xx3"), verse("4", 4, 4, "xx4")]);
    let req = request(vec![reference("jud", "en", "2"), reference("jud", "xx", "2")]);
    for (mode, compat) in modes() {
        let b = build(&req, &LangInput { usfm_type: "ulb", books: &[bridged("en")], scheme: None }, &LangInput { usfm_type: "ulb", books: &[plain_book.clone()], scheme: None }, &compat).unwrap();
        assert_eq!(b.rows.len(), 1, "{mode}");
        assert!(b.rows[0].lang0.as_ref().unwrap().verses[0].paragraphs.join(" ").contains("en23"), "{mode}");
        assert!(b.rows[0].lang1.as_ref().unwrap().verses[0].paragraphs.join(" ").contains("xx2"), "{mode}");
    }
}

#[test]
fn a_missing_verse_is_a_finding_and_the_rest_of_the_list_is_kept() {
    let req = request(vec![reference("jud", "en", "1,9,2"), reference("jud", "xx", "1,2")]);
    for (mode, compat) in modes() {
        let b = build(&req, &LangInput { usfm_type: "ulb", books: &[eight("jud", "en")], scheme: None }, &LangInput { usfm_type: "ulb", books: &[eight("jud", "xx")], scheme: None }, &compat).unwrap();
        let l = b.rows.iter().filter_map(|r| r.lang0.as_ref()).flat_map(|p| p.verses.iter()).map(|v| v.marker.clone()).collect::<Vec<_>>();
        assert!(l.contains(&"1".to_string()) && l.contains(&"2".to_string()), "{mode}: {l:?}");
        assert!(b.findings.iter().any(|f| f.code == "verse_without_text" || f.code == "verse_not_found"), "{mode}: {:?}", b.findings.iter().map(|f| &f.code).collect::<Vec<_>>());
    }
}
