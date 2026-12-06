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

#[test]
fn the_font_rule_is_for_the_right_to_left_parts_and_the_title_not_for_every_element() {
    // Measured with Prince 17 (examples/rtl_label_pdf.rs): a rule on `body *` gave a left-to-right part of an Urdu-label document twice the look's line pitch (24 pt for a 12 pt list)
    // and Nastaliq's own Latin letters, digits and narrow space. The rule now names the right-to-left wrappers and the title page's headings only.
    for lang in ["ar", "fa", "ur"] {
        let css = rtl_font_css(lang);
        assert!(!css.contains("body"), "{lang}: {css}");
        for selector in [format!("html:lang({lang}) div.rtl"), format!("html:lang({lang}) div.rtl *"), format!("html:lang({lang}) div.front h1"), format!("div.rtl:lang({lang})"), format!("div.rtl:lang({lang}) *")] {
            assert!(css.contains(&selector), "{lang}: {selector}");
        }
        assert!(!css.contains("div.ltr") && !css.contains("p.license"), "{lang}: a left-to-right part and the English license block keep the look's face");
    }
    // Urdu: Noto Sans first (it has no Arabic, so every Arabic letter is still Nastaliq; Latin letters, digits and spaces are the look's)
    let ur = rtl_font_css("ur");
    assert!(ur.find("'Noto Sans'").unwrap() < ur.find("Noto Nastaliq Urdu").unwrap(), "{ur}");
    // a document with an Urdu-label title page, a right-to-left part and a left-to-right part: only the first two are selected, by structure
    let body = format!("{}{}", part_html(BODY, true, true, Some("ur")), part_html(BODY, false, true, None));
    let doc = pdf_document_dir(&body, "luk", "T1", "T2", 2026, None, Some("ur"), true);
    assert!(doc.contains("<div class=\"rtl\" dir=\"rtl\" lang=\"ur\">") && doc.contains("<div class=\"ltr\" dir=\"ltr\">"));
    assert!(doc.contains(&rtl_font_css("ur")));
}
