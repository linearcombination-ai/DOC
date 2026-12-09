#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A resource title that carries the class `page-break-before` (the Translation Words definitions block of the Proposed look) starts a page in Word: its paragraph is
//! `w:pageBreakBefore` (after `w:pStyle`, before `w:bidi`, the schema's order), no other paragraph is, and a document that has no such title is what it was.

use doc_docx::{build_docx, Job};
use std::io::{Cursor, Read};

fn document_xml(parts: &[&str], rtl: &[bool]) -> String {
    let (zip, _) = build_docx(&Job { book: "Jude", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl }).unwrap();
    let mut a = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut s = String::new();
    a.by_name("word/document.xml").unwrap().read_to_string(&mut s).unwrap();
    s
}

const WORDS: &str = r#"<h1 class="resource-title">Translation Words</h1><p class="tw-list">a, b</p>"#;
const DEFINITIONS: &str = r#"<h1 class="resource-title page-break-before">Translation Words</h1><h2 id="en-abraham">Abraham</h2><p>A man.</p>"#;

#[test]
fn the_title_with_the_class_is_page_break_before_and_nothing_else_is() {
    let xml = document_xml(&[WORDS, DEFINITIONS], &[]);
    assert_eq!(xml.matches("<w:pageBreakBefore/>").count(), 1, "{xml}");
    let at = xml.find("<w:pageBreakBefore/>").unwrap();
    let para = &xml[xml[..at].rfind("<w:p>").unwrap()..xml[at..].find("</w:p>").unwrap() + at];
    assert!(para.starts_with(r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:pageBreakBefore/>"#), "{para}");
    assert!(para.contains(">Translation Words</w:t>"), "{para}");
    // the entry that follows is a Heading 2 and carries no break
    assert!(xml.contains(r#"<w:pStyle w:val="Heading2"/>"#));
}

#[test]
fn a_document_without_the_class_has_no_page_break() {
    let xml = document_xml(&[WORDS], &[]);
    assert!(!xml.contains("pageBreakBefore"));
}

#[test]
fn the_break_comes_before_bidi_in_a_right_to_left_part() {
    let xml = document_xml(&[WORDS, DEFINITIONS], &[true, true]);
    let at = xml.find("<w:pageBreakBefore/>").unwrap();
    let para = &xml[xml[..at].rfind("<w:p>").unwrap()..xml[at..].find("</w:p>").unwrap() + at];
    assert!(para.find("<w:pageBreakBefore/>").unwrap() < para.find("<w:bidi/>").expect("a bidi paragraph"), "{para}");
}

#[test]
fn only_a_title_can_start_a_page() {
    // the class on a paragraph is ignored: the writer has no style to put it on
    let xml = document_xml(&[r#"<p class="page-break-before">text</p>"#], &[]);
    assert!(!xml.contains("pageBreakBefore"));
}
