#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The cross-reference links of the notes in Word (captain, 2026-12-08): a link whose target is in the document is a real internal hyperlink to a bookmark at the target
//! and carries NO character style (no underline, no colour: the print stays clean); a link whose target is not in the document is plain text, no hyperlink; a link of the
//! document that is not a cross-reference keeps the hyperlink style it always had.

use doc_docx::{build_docx, Job};
use std::io::{Cursor, Read};

fn part(zip: &[u8], name: &str) -> String {
    let mut a = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut s = String::new();
    a.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn make(parts: &[&str]) -> (Vec<u8>, doc_docx::Built) {
    build_docx(&Job { book: "Jude", title1: "One", title2: "Two", year: 2026, parts, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] }).unwrap()
}

const TITLE: &str = r#"<h1 class="resource-title">Translation Notes</h1><p class="line-space"></p>"#;
const NOTES: &str = r##"<h2 class="tn-verse-ref" id="x">Jude 1</h2><h4 class="tn-note" id="en-065-ch-001-v-004">Jude 1:4</h4><p class="indented">The note.</p><h4 class="tn-note" id="en-065-ch-001-v-008">Jude 1:8</h4><p class="indented">See <a class="doc-xref" href="#en-065-ch-001-v-004">Jude 1:4</a> and <a class="doc-xref" href="#en-065-ch-001-v-099">Jude 1:99</a> and <a href="#en-065-ch-001-v-004">again</a> and <a href="https://example.org/">the site</a>.</p>"##;

#[test]
fn a_cross_reference_with_its_target_is_an_internal_hyperlink_with_no_character_style() {
    let (zip, built) = make(&[TITLE, NOTES]);
    let xml = part(&zip, "word/document.xml");
    let bm = doc_docx::body::bookmark_name("en-065-ch-001-v-004");
    // the bookmark sits at the target note, the hyperlink points at it
    assert!(xml.contains(&format!(r#"w:name="{bm}""#)), "{xml}");
    let at = xml.find(&format!(r#"<w:hyperlink w:anchor="{bm}" w:history="1"><w:r>"#)).expect("an internal hyperlink");
    let link = &xml[at..xml[at..].find("</w:hyperlink>").unwrap() + at];
    assert!(link.contains("Jude 1:4") && !link.contains("w:rStyle") && !link.contains("<w:u") && !link.contains("<w:color"), "no style on the link: {link}");
    // a link of the document that is not a cross-reference (no class) and an external link keep the hyperlink style they always had
    for text in ["again", "the site"] {
        let at = xml.find(&format!(">{text}</w:t>")).unwrap();
        let run = &xml[xml[..at].rfind("<w:r>").unwrap()..at];
        assert!(run.contains(r#"<w:rStyle w:val="PlainHyperlinkChar0"/>"#), "{text}: {run}");
    }
    assert_eq!(built.links_internal, 2, "the cross-reference and the plain internal link");
    assert!(built.links_external >= 1);
}

#[test]
fn a_cross_reference_without_its_target_is_plain_text_and_no_hyperlink() {
    let (zip, built) = make(&[TITLE, NOTES]);
    let xml = part(&zip, "word/document.xml");
    let at = xml.find("Jude 1:99").expect("the link text is in the document");
    let run_start = xml[..at].rfind("<w:r>").unwrap();
    let run = &xml[run_start..xml[at..].find("</w:r>").unwrap() + at + "</w:r>".len()];
    assert_eq!(run, r#"<w:r><w:t xml:space="preserve">Jude 1:99</w:t></w:r>"#, "plain text, no style");
    assert!(!xml.contains(&doc_docx::body::bookmark_name("en-065-ch-001-v-099")));
    assert_eq!(built.warnings, vec!["internal link to #en-065-ch-001-v-099 has no target in the document; left as text".to_string()]);
}

#[test]
fn a_document_with_no_cross_reference_is_the_document_it_was() {
    // the same part with the class taken off: the link has the hyperlink style again, so the class is the only thing that changed the output
    let with_class = make(&[TITLE, NOTES]).0;
    let without = NOTES.replace(r#" class="doc-xref""#, "");
    let plain = make(&[TITLE, &without]).0;
    let (a, b) = (part(&with_class, "word/document.xml"), part(&plain, "word/document.xml"));
    assert_ne!(a, b);
    let strip = |x: &str| x.replace(r#"<w:rPr><w:rStyle w:val="PlainHyperlinkChar0"/></w:rPr>"#, "");
    assert!(a.matches("PlainHyperlinkChar0").count() < b.matches("PlainHyperlinkChar0").count());
    assert_eq!(strip(&a), strip(&b), "nothing but the character style differs");
    assert_eq!(part(&with_class, "word/styles.xml"), part(&plain, "word/styles.xml"));
}
