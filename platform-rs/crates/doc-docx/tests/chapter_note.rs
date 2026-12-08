#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The note about a chapter whose source text has a problem (task `doc-rs-findings-notes-doc`): a `p.verse-notice` paragraph in a part of its own, after the section's heading and
//! before the chapter's drop-cap number. The Word writer already styles that class (the notice for a language with no verse text), so the note needs no new style: it is a Normal
//! paragraph with the quiet look on its runs, the chapter's drop cap still sits directly before its text, a document without the note is what it was, and the direction follows the
//! part (a right-to-left chapter) and the label set (an Arabic, Persian or Urdu label language writes it upright).

use doc_docx::{build_docx, Job};
use std::io::{Cursor, Read};

fn part(zip: &[u8], name: &str) -> String {
    let mut a = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut s = String::new();
    a.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn make(parts: &[&str], rtl: &[bool], label: Option<&str>) -> Vec<u8> {
    build_docx(&Job { book: "Jude", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: label, rtl }).unwrap().0
}

const TITLE: &str = r#"<h1 class="resource-title">Unlocked Literal Bible</h1>"#;
const TEXT: &str = r#"<p class="ulb-chapter-num">2</p><p class="ulb-text"><sup class="vn">1</sup>In the beginning</p>"#;
const NOTE: &str = r#"<p class="verse-notice">This comes from the source resource, not from DOC. DOC printed the text as the resource has it. Some verses of this chapter are missing, repeated or out of order in the source text.</p>"#;
const NOTE_AR: &str = r#"<p class="verse-notice">هذا من المورد المصدر وليس من DOC. وقد طبع DOC النص كما هو في المورد.</p>"#;

fn paragraph_of(xml: &str, needle: &str) -> String {
    let at = xml.find(needle).unwrap_or_else(|| panic!("{needle} is not in the document"));
    let start = xml[..at].rfind("<w:p>").unwrap();
    xml[start..xml[at..].find("</w:p>").unwrap() + at + "</w:p>".len()].to_string()
}

#[test]
fn the_note_is_a_quiet_paragraph_between_the_heading_and_the_chapter_and_the_drop_cap_keeps_its_text() {
    let with = make(&[TITLE, NOTE, TEXT], &[], None);
    let without = make(&[TITLE, TEXT], &[], None);
    let xml = part(&with, "word/document.xml");
    let p = paragraph_of(&xml, "This comes from the source resource");
    assert!(p.starts_with(r#"<w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:rPr><w:i/><w:color w:val="767676"/><w:sz w:val="18"/></w:rPr>"#), "{p}");
    // the order: heading, note, the chapter's number, its text
    let (h, n, c, t) = (xml.find("Unlocked Literal Bible").unwrap(), xml.find("This comes from").unwrap(), xml.find("UlbChapterNumber").unwrap(), xml.find("In the beginning").unwrap());
    assert!(h < n && n < c && c < t);
    // the drop cap's paragraph is still directly followed by the paragraph of its text (the note is not between them)
    let cap = paragraph_of(&xml, "UlbChapterNumber");
    assert!(xml.contains(&format!("{cap}<w:p><w:pPr><w:pStyle w:val=\"UlbText\"/>")), "{xml}");
    // no style was added and the rest of the body is the document without the note
    assert_eq!(part(&with, "word/styles.xml"), part(&without, "word/styles.xml"));
    assert_eq!(xml.replacen(&p, "", 1), part(&without, "word/document.xml"));
}

#[test]
fn a_left_to_right_note_is_neither_bidi_nor_upright_and_a_chapter_without_the_note_is_what_it_was() {
    let xml = part(&make(&[TITLE, NOTE, TEXT], &[false, false, false], None), "word/document.xml");
    let p = paragraph_of(&xml, "This comes from");
    assert!(!p.contains("<w:bidi/>") && p.contains("<w:i/>"), "{p}");
    // with a part flag list shorter or longer the bytes are the same as with none
    assert_eq!(make(&[TITLE, NOTE, TEXT], &[], None), make(&[TITLE, NOTE, TEXT], &[false], None));
}

#[test]
fn a_note_in_a_right_to_left_chapter_is_bidi_and_keeps_its_italic_with_english_labels() {
    // an Arabic Bible, English labels: English words in a part of the chapter's own direction: the part's paragraphs are all `w:bidi`; English italic is fine
    let xml = part(&make(&[TITLE, NOTE, TEXT], &[false, true, true], None), "word/document.xml");
    let p = paragraph_of(&xml, "This comes from");
    assert!(p.starts_with(r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:bidi/></w:pPr>"#), "{p}");
    assert!(p.contains("<w:i/>"), "{p}");
    // the chapter's text is bidi too, as it was
    assert!(paragraph_of(&xml, "In the beginning").contains("<w:bidi/>"));
}

#[test]
fn an_arabic_label_set_writes_the_note_upright_whatever_the_direction_of_the_chapter() {
    for rtl in [&[false, true, true][..], &[][..]] {
        for label in ["arb", "fa", "ur"] {
            let xml = part(&make(&[TITLE, NOTE_AR, TEXT], rtl, Some(label)), "word/document.xml");
            let p = paragraph_of(&xml, "هذا من المورد");
            assert!(p.contains("<w:bidi/>"), "{label} {rtl:?}: bidi (a right-to-left part, or words that start right to left in a right-to-left label set): {p}");
            assert!(!p.contains("<w:i/>") && !p.contains("<w:iCs/>"), "{label} {rtl:?}: upright, Arabic script has no italic: {p}");
            assert!(p.contains(r#"<w:color w:val="767676"/>"#) && p.contains(r#"<w:sz w:val="18"/>"#) && p.contains("<w:szCs w:val=\"18\"/>") && p.contains("<w:rtl/>"), "{label} {rtl:?}: {p}");
        }
    }
}
