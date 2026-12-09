#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The running header's resource on the first body page: the headings that open the body set nothing, the front matter presets the last of them (the book name, then the resource
//! title: the docx's `plan_sections` runs of titles), so Prince (the page's entry value) and WeasyPrint (the first heading) both name the resource, as Word does.

use doc_look::html::{lead_titles, pdf_document, LEAD_TITLE_CLASS, RESOURCE_PRESET_CLASS};

const T: &str = "<h1 class=\"resource-title\">";

#[test]
fn a_book_name_then_the_resource_title_is_one_run_and_the_last_is_the_preset() {
    let body = format!("{T}Lucas</h1><p class=\"line-space\"></p>{T}Unlocked Literal Bible &amp; more</h1><p class=\"ulb-chapter-num\">1</p><p class=\"line-space\"></p>{T}Translation Notes</h1>");
    let (marked, preset) = lead_titles(&body).unwrap();
    assert_eq!(preset, "Unlocked Literal Bible &amp; more");
    assert_eq!(
        marked,
        format!("<h1 class=\"resource-title {LEAD_TITLE_CLASS}\">Lucas</h1><p class=\"line-space\"></p><h1 class=\"resource-title {LEAD_TITLE_CLASS}\">Unlocked Literal Bible &amp; more</h1><p class=\"ulb-chapter-num\">1</p><p class=\"line-space\"></p>{T}Translation Notes</h1>"),
        "the headings after the first content are untouched"
    );
}

#[test]
fn a_single_title_is_its_own_preset_and_content_before_a_title_means_no_run() {
    let single = format!("{T}Translation Words</h1><p class=\"tw-text\">x</p>");
    let (marked, preset) = lead_titles(&single).unwrap();
    assert_eq!((preset, marked.matches(LEAD_TITLE_CLASS).count()), ("Translation Words", 1));
    assert!(lead_titles(&format!("<p class=\"ulb-text\">text</p>{T}Translation Notes</h1>")).is_none(), "the page starts with content: the header is empty until the title, as in Word");
    assert!(lead_titles("").is_none());
    assert!(lead_titles("<p class=\"line-space\"></p>").is_none());
    assert!(lead_titles(&format!("{T}unclosed")).is_none());
}

#[test]
fn a_run_inside_the_wrappers_of_a_right_to_left_document_is_found() {
    let body = format!("<div class=\"ltr\" dir=\"ltr\">{T}Lucas</h1></div>\n<div class=\"ltr\" dir=\"ltr\"><p class=\"line-space\"></p></div><div class=\"rtl\" dir=\"rtl\">{T}Notes</h1></div><div class=\"rtl\" dir=\"rtl\"><p class=\"ulb-chapter-num\">1</p></div>");
    let (marked, preset) = lead_titles(&body).unwrap();
    assert_eq!(preset, "Notes");
    assert_eq!(marked.matches(LEAD_TITLE_CLASS).count(), 2);
}

#[test]
fn the_document_presets_the_resource_on_the_last_front_page_and_only_there() {
    let body = format!("{T}Lucas</h1><p class=\"line-space\"></p>{T}Unlocked Literal Bible</h1><p class=\"ulb-text\">x</p>");
    let doc = pdf_document(&body, "luk", "A", "B", 2026);
    let span = "<span class=\"resource-preset\">Unlocked Literal Bible</span>\n</div><h1 class=\"resource-title title-lead\">Lucas</h1>";
    assert!(doc.contains(span), "{doc}");
    assert_eq!(doc.matches(&format!("class=\"{RESOURCE_PRESET_CLASS}\"")).count(), 1);
    // a body that does not open with a title has no preset, and the document is what it was apart from the two rules
    let plain = pdf_document("<p class=\"ulb-text\">x</p>", "luk", "A", "B", 2026);
    assert!(!plain.contains(&format!("class=\"{RESOURCE_PRESET_CLASS}\"")) && !plain.contains(&format!("{LEAD_TITLE_CLASS}\"")));
}

/// The three rules of the header: the heading of the run sets another string, the preset sets the resource, the centre box reads the page's start value.
#[test]
fn the_stylesheet_has_the_run_rules_and_still_reads_the_resource_at_the_start_of_the_page() {
    let css = doc_look::css::page_css("luk");
    assert!(css.contains("h1.resource-title { string-set: resource content(); }"));
    assert!(css.contains("h1.title-lead { string-set: booktitle content(); }"));
    assert!(css.contains("span.resource-preset { display: block; height: 0; overflow: hidden; visibility: hidden; string-set: resource content(); }"));
    assert!(css.contains("@top-center { content: string(resource, start);"));
    assert!(css.find("h1.resource-title {").unwrap() < css.find("h1.title-lead").unwrap(), "later, so it wins at equal specificity");
}
