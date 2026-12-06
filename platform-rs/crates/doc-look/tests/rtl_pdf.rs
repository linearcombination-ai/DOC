#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Step P1: the PDF source's direction, mirrored rules and Arabic-script fonts. A left-to-right document is byte for byte what it was; a right-to-left one has `lang` and `dir`,
//! its parts in direction wrappers and the rules written after the look's own. Rendered by neither Prince nor WeasyPrint here: the look on paper is a hand test.

use doc_look::css::{rtl_css, RTL_PART_CLASS};
use doc_look::html::{part_html, pdf_document_dir, pdf_document_lang, pdf_document_with, rtl_font_css, rtl_label_language};
use doc_look::table::LOOK;

const BODY: &str = r#"<h1 class="resource-title">T</h1><p class="ulb-text">x</p>"#;

#[test]
fn left_to_right_documents_and_parts_are_untouched() {
    let base = pdf_document_with(BODY, "luk", "", "", 2026, None);
    assert_eq!(pdf_document_dir(BODY, "luk", "", "", 2026, None, None, false), base);
    assert_eq!(pdf_document_lang(BODY, "luk", "", "", 2026, None, None), base);
    assert!(!base.contains("dir=") && !base.contains("div.rtl") && !base.contains(":lang("));
    assert_eq!(part_html(BODY, false, false, None), BODY, "a left-to-right part of a left-to-right document is its own string");
    assert_eq!(part_html(BODY, false, false, Some("fr")), BODY);
}

#[test]
fn the_label_language_rule_matches_the_word_writers() {
    for (t, l) in [("arb", "ar"), ("ar-EG", "ar"), ("FA", "fa"), ("fa_IR", "fa"), ("ur", "ur"), ("ur-Arab", "ur")] {
        assert_eq!(rtl_label_language(t), Some(l), "{t}");
    }
    for no in ["en", "ur-Deva", "he", "pes", "zh", "", "arbx"] {
        assert_eq!(rtl_label_language(no), None, "{no}");
    }
}

#[test]
fn a_right_to_left_label_set_has_lang_dir_the_mirrored_rules_and_its_font() {
    for (lang, face) in [("ar", "Noto Naskh Arabic"), ("fa", "Noto Naskh Arabic"), ("ur", "Noto Nastaliq Urdu")] {
        let doc = pdf_document_dir(BODY, "luk", "", "", 2026, None, Some(lang), true);
        assert!(doc.starts_with(&format!("<!doctype html>\n<html lang=\"{lang}\" dir=\"rtl\"><head>")), "{lang}");
        assert!(doc.contains(&rtl_css(&LOOK)) && doc.contains(&rtl_font_css(lang)), "{lang}");
        assert!(rtl_font_css(lang).contains(face));
        // the rules come after the look's own, so they win at equal specificity; nothing else of the document changed
        let base = pdf_document_with(BODY, "luk", "", "", 2026, None);
        let stripped = doc.replace(&format!("<html lang=\"{lang}\" dir=\"rtl\">"), "<html>").replace(&format!("\n{}", rtl_css(&LOOK)), "").replace(&format!("\n{}", rtl_font_css(lang)), "");
        assert_eq!(stripped, base, "{lang}");
    }
    assert!(rtl_font_css("ur").contains("line-height: 2"), "Nastaliq needs a taller line");
    assert_eq!(rtl_font_css("fr"), "");
}

#[test]
fn a_right_to_left_part_is_wrapped_and_a_left_to_right_part_of_such_a_document_too() {
    let rtl = part_html(BODY, true, false, Some("fa"));
    assert_eq!(rtl, format!("<div class=\"{RTL_PART_CLASS}\" dir=\"rtl\" lang=\"fa\">{BODY}</div>"));
    assert!(part_html(BODY, true, false, Some("arb")).contains("lang=\"ar\""));
    assert!(!part_html(BODY, true, false, Some("x\" onload=\"")).contains("onload"), "a language that is not a plain tag is left out");
    assert!(!part_html(BODY, true, false, None).contains("lang="));
    assert_eq!(part_html(BODY, false, true, None), format!("<div class=\"ltr\" dir=\"ltr\">{BODY}</div>"));
    // an LTR document with one RTL part gets the mirrored rules and the font of the part's language, and no `dir` on the page
    let body = format!("{BODY}{rtl}");
    let doc = pdf_document_dir(&body, "luk", "", "", 2026, None, None, false);
    assert!(doc.contains("<html><head>") && doc.contains(&rtl_css(&LOOK)) && doc.contains(&rtl_font_css("fa")));
}

#[test]
fn the_mirrored_rules_are_all_under_the_rtl_wrapper_and_mirror_the_physical_ones() {
    let css = rtl_css(&LOOK);
    for l in css.lines().filter(|l| !l.starts_with("html[dir=rtl]")) {
        assert!(l.starts_with(&format!("div.{RTL_PART_CLASS} ")), "{l}");
    }
    // the indented paragraph: 0.2in at the left in the look, at the right here
    assert!(css.contains("div.rtl p.indented { margin-left: 0; margin-right: 0.2in; }"), "{css}");
    assert!(css.contains("div.rtl p.ulb-chapter-num { float: right;"));
    assert!(css.contains("div.rtl ol > li::before, div.rtl ul > li::before { left: auto; right: -0.25in; }"));
    assert!(css.contains("p.license"), "the English license block stays left to right");
}
