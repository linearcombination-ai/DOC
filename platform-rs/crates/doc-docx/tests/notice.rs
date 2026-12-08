#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The notice paragraph (`<p class="verse-notice">`) of a document with a language that has no verse text: Normal paragraph, its runs italic, grey and 9 pt, written on
//! the runs (the notice has no style of its own, so the style table is the one every document has); a document without the notice is what it was.

use doc_docx::{build_docx, Job};
use std::io::{Cursor, Read};

fn part(zip: &[u8], name: &str) -> String {
    let mut a = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut s = String::new();
    a.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn make(parts: &[&str]) -> Vec<u8> {
    build_docx(&Job { book: "Jude", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] }).unwrap().0
}

const TITLE: &str = r#"<h1 class="resource-title">Unlocked Literal Bible</h1><p class="line-space"></p>"#;
const TEXT: &str = r#"<p class="ulb-chapter-num">1</p><p class="ulb-text"><sup class="vn">1</sup>In the beginning</p>"#;
const NOTICE: &str = r#"<p class="verse-notice">No verse text was found for Gujarati (gu), so its verse cells are empty.</p>"#;

#[test]
fn the_notice_is_a_normal_paragraph_with_italic_grey_nine_point_runs() {
    let with = make(&[TITLE, NOTICE, TEXT]);
    let xml = part(&with, "word/document.xml");
    let at = xml.find("No verse text was found for Gujarati (gu)").unwrap();
    let p_start = xml[..at].rfind("<w:p>").unwrap();
    let p = &xml[p_start..xml[at..].find("</w:p>").unwrap() + at + "</w:p>".len()];
    assert!(p.starts_with(r#"<w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:rPr><w:i/><w:color w:val="767676"/><w:sz w:val="18"/></w:rPr>"#), "{p}");
    // it sits after the title and before the text, in the same section (the body without the notice paragraph is the other document's, sections included)
    assert!(xml.find("Unlocked Literal Bible").unwrap() < at && at < xml.find("In the beginning").unwrap());
    // no style was added for it: the styles part is the one of the document without the notice
    let without = make(&[TITLE, TEXT]);
    assert_eq!(part(&with, "word/styles.xml"), part(&without, "word/styles.xml"));
    // and the rest of the body is the same
    assert_eq!(xml.replacen(p, "", 1), part(&without, "word/document.xml"));
}

#[test]
fn a_notice_in_a_complex_script_has_the_complex_twins() {
    let n = r#"<p class="verse-notice">ગુજરાતી</p>"#;
    let xml = part(&make(&[TITLE, n, TEXT]), "word/document.xml");
    let at = xml.find("ગુજરાતી").unwrap();
    let run = &xml[xml[..at].rfind("<w:r>").unwrap()..at];
    assert!(run.contains("<w:i/><w:iCs/>") && run.contains(r#"<w:sz w:val="18"/><w:szCs w:val="18"/>"#), "{run}");
}
