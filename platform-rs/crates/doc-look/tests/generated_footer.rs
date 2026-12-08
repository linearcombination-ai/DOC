#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The PDF's footer with the "Generated on ..." line (the page's margin boxes): the line in the box at the end edge (the right in a left-to-right document, the left in a
//! right-to-left one, where the logo has the right), 10 pt, the two side boxes equally wide so that "Page n of N" stays on the centre line. Without the line the CSS is what
//! it was. The same text as the Word file's footer paragraph (`doc-docx/tests/generated_footer.rs`).

use doc_look::css::{english_footer, page_css, page_css_dir, page_css_full, GENERATED_BOX_IN};
use doc_look::html::{pdf_document_dir, pdf_document_full};

const LINE: &str = "Generated on 2026-12-08 09:05:07";

fn box_of<'a>(css: &'a str, name: &str) -> &'a str {
    let start = css.find(&format!("@{name} {{")).unwrap_or_else(|| panic!("no @{name} in {css}"));
    let rest = &css[start..];
    &rest[..rest.find('}').unwrap()]
}

#[test]
fn left_to_right_the_line_is_the_right_hand_box_and_the_logo_keeps_the_left() {
    let css = page_css_full("luk", &english_footer(), Some(LINE), false);
    let right = box_of(&css, "bottom-right");
    assert!(right.contains(&format!("content: \"{LINE}\"")) && right.contains("text-align: right") && right.contains("font-size: 10pt"), "{right}");
    assert!(right.contains("vertical-align: bottom") && right.contains("padding-bottom: 0.5in") && right.contains("color: #000"), "the footer's own box rules: {right}");
    let left = box_of(&css, "bottom-left");
    assert!(left.contains("url(\"data:image/png;base64,") && left.contains("no-repeat 0 "), "the logo is at the left: {left}");
    // equal side boxes: the page number box is centred on the page
    let width = format!("width: {GENERATED_BOX_IN}in");
    assert!(left.contains(&width) && right.contains(&width), "{left} / {right}");
    // the page number keeps the look's 12 pt
    let centre = box_of(&css, "bottom-center");
    assert!(centre.contains("\"Page \" counter(page) \" of \" counter(pages)") && centre.contains("font-size: 12pt"), "{centre}");
    // no other box says the line, and the front matter's page has no footer text
    assert_eq!(css.matches("Generated on").count(), 1);
    assert!(css.contains("@page front {") && css.contains("@bottom-center { content: none; }"));
}

#[test]
fn right_to_left_the_line_is_the_left_hand_box_and_the_logo_is_at_the_right() {
    let css = page_css_full("luk", "الصفحة \u{1} من \u{2}", Some("تاريخ الإنشاء: 2026-12-08 09:05:07"), true);
    let left = box_of(&css, "bottom-left");
    assert!(left.contains("تاريخ الإنشاء: 2026-12-08 09:05:07") && left.contains("text-align: left") && left.contains("font-size: 10pt"), "{left}");
    let right = box_of(&css, "bottom-right");
    assert!(right.contains("url(\"data:image/png;base64,") && right.contains("no-repeat 100%"), "the logo is at the right, the start edge: {right}");
    assert!(css.matches("2026-12-08").count() == 1 && css.contains("counter(page)"));
}

#[test]
fn without_the_line_the_css_and_the_document_are_what_they_were() {
    assert_eq!(page_css_full("luk", &english_footer(), None, false), page_css("luk"));
    assert_eq!(page_css_full("luk", &english_footer(), None, true), page_css_dir("luk", &english_footer(), true));
    let body = r#"<h1 class="resource-title">T</h1><p class="ulb-text">x</p>"#;
    assert_eq!(pdf_document_full(body, "luk", "A", "B", 2026, None, None, None, false), pdf_document_dir(body, "luk", "A", "B", 2026, None, None, false));
    assert!(!pdf_document_dir(body, "luk", "A", "B", 2026, None, None, false).contains("Generated"));
}

#[test]
fn the_document_carries_the_line_with_or_without_a_footer_text_of_its_own() {
    let body = r#"<h1 class="resource-title">T</h1><p class="ulb-text">x</p>"#;
    // an English document has no footer text of its own (None) and still has the line
    let en = pdf_document_full(body, "luk", "A", "B", 2026, None, Some(LINE), None, false);
    assert!(en.contains(&format!("content: \"{LINE}\"")) && en.contains("\"Page \" counter(page)"));
    // a Chinese document: the Chinese footer words and the Chinese line
    let zh = pdf_document_full(body, "luk", "A", "B", 2026, Some("第\u{1}页，共\u{2}页"), Some("生成时间：2026-12-08 09:05:07"), Some("zh-Hans"), false);
    assert!(zh.contains("生成时间：2026-12-08 09:05:07") && zh.contains("counter(page) \"页，共\" counter(pages)") && zh.contains("lang=\"zh-Hans\""));
    // a quote or a backslash in the line is a CSS escape, not the end of the string
    let odd = pdf_document_full(body, "luk", "A", "B", 2026, None, Some("a \"b\" \\ c"), None, false);
    assert!(odd.contains(r#"content: "a \"b\" \\ c""#));
}
