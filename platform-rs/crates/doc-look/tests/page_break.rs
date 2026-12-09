#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The PDF of a document with a title that starts a page (`h1.resource-title.page-break-before`, the Translation Words definitions block) gets the rule `break-before: page` for
//! it; the stylesheet of every other document is what it was (the rule is written only when the body has the class).

use doc_look::css::{page_break_css, PAGE_BREAK_CLASS};
use doc_look::html::{pdf_document, pdf_document_full};

#[test]
fn the_rule_is_written_only_for_a_body_that_has_the_class() {
    let with = pdf_document(&format!("<h1 class=\"resource-title {PAGE_BREAK_CLASS}\">Translation Words</h1><p>x</p>"), "Jude", "One", "Two", 2026);
    assert!(with.contains(&page_break_css()), "{with}");
    assert_eq!(page_break_css(), "h1.page-break-before { break-before: page; }");
    let without = pdf_document("<h1 class=\"resource-title\">Translation Words</h1><p>x</p>", "Jude", "One", "Two", 2026);
    assert!(!without.contains(&page_break_css()), "no rule for a document without the class");
    // a right-to-left part is wrapped in a div, the class is still found
    let rtl = pdf_document_full(&format!("<div class=\"rtl\" dir=\"rtl\"><h1 class=\"resource-title {PAGE_BREAK_CLASS}\">x</h1></div>"), "Jude", "One", "Two", 2026, None, None, None, true);
    assert!(rtl.contains(&page_break_css()));
}

#[test]
fn the_text_of_a_paragraph_that_names_the_class_is_not_enough() {
    let doc = pdf_document("<p>the class page-break-before in a sentence</p>", "Jude", "One", "Two", 2026);
    assert!(!doc.contains(&page_break_css()), "{doc}");
}
