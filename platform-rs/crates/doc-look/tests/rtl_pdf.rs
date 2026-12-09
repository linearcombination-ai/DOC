#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Step P1: the PDF source's direction, mirrored rules and Arabic-script fonts. A left-to-right document is byte for byte what it was; a right-to-left one has `lang` and `dir`,
//! its parts in direction wrappers and the rules written after the look's own. Rendered by neither Prince nor WeasyPrint here: the look on paper is a hand test.

use doc_look::css::{english_footer, page_css, page_css_dir, page_css_with, rtl_css, RTL_PART_CLASS};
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
        // (and the margin boxes are mirrored: `page_css_dir(.., true)`, tested below, is the one sheet that differs)
        let stripped = doc.replace(&format!("<html lang=\"{lang}\" dir=\"rtl\">"), "<html>").replace(&format!("\n{}", rtl_css(&LOOK)), "").replace(&format!("\n{}", rtl_font_css(lang)), "").replace(&page_css_dir("luk", &english_footer(), true), &page_css("luk"));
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

/// Header and page-box sides (decision of the captain after the first look at right-to-left PDFs): in a right-to-left document the start edge, the right, carries the book name
/// and the logo, and the chapter is at the left; a left-to-right document's margin boxes are byte for byte what they were.
#[test]
fn the_margin_boxes_of_a_right_to_left_document_are_mirrored_and_a_left_to_right_one_is_not() {
    let footer = english_footer();
    assert_eq!(page_css_dir("luk", &footer, false), page_css_with("luk", &footer));
    assert_eq!(page_css_dir("luk", &footer, false), page_css("luk"));
    let ltr = page_css_dir("luk", &footer, false);
    let rtl = page_css_dir("luk", &footer, true);
    let box_of = |css: &str, name: &str| css.lines().find(|l| l.trim_start().starts_with(&format!("@{name} "))).unwrap_or_else(|| panic!("no @{name}")).trim().to_string();
    // the book is at the left of an LTR page and the right of an RTL one; the chapter the other way; the centre boxes do not move
    assert!(box_of(&ltr, "top-left").contains("string(book)") && box_of(&ltr, "top-right").contains("string(chapter, first)"));
    assert!(box_of(&rtl, "top-right").contains("string(book)") && box_of(&rtl, "top-left").contains("string(chapter, first)"));
    assert_eq!(box_of(&ltr, "top-center"), box_of(&rtl, "top-center"));
    assert_eq!(box_of(&ltr, "bottom-center"), box_of(&rtl, "bottom-center"));
    // the logo: in the left box at 0 in a left-to-right document, in the right box flush right (100%) in a right-to-left one, the other corner empty, the same size and height
    let (l, r) = (box_of(&ltr, "bottom-left"), box_of(&rtl, "bottom-right"));
    assert!(l.contains("base64,") && l.contains("no-repeat 0 ") && r.contains("base64,") && r.contains("no-repeat 100% "));
    assert_eq!(l.replace("no-repeat 0 ", "no-repeat 100% "), r.replace("@bottom-right", "@bottom-left"));
    assert_eq!(box_of(&rtl, "bottom-left"), "@bottom-left { content: \"\"; width: 1.3in; }");
    assert_eq!(box_of(&ltr, "bottom-right"), "@bottom-right { content: \"\"; width: 1.3in; }");
    // the front matter's rule and the string-set rules are the same in both
    assert_eq!(ltr.lines().filter(|l| l.contains("string-set") || l.contains("@page front") || l.contains("div.front")).collect::<Vec<_>>(), rtl.lines().filter(|l| l.contains("string-set") || l.contains("@page front") || l.contains("div.front")).collect::<Vec<_>>());
    // pdf_document_dir uses it for a right-to-left document only
    assert!(pdf_document_dir(BODY, "luk", "", "", 2026, None, Some("ar"), true).contains(&rtl));
    assert!(pdf_document_dir(BODY, "luk", "", "", 2026, Some(&footer), Some("fa"), true).contains(&rtl));
    assert!(pdf_document_dir(BODY, "luk", "", "", 2026, None, None, false).contains(&ltr));
}

/// Upright verse notice: the look's rule makes the notice italic (`notice_css`); a right-to-left document (its `<html>` has `dir="rtl"`) writes `font-style: normal` after it, with
/// a selector that also outranks it. A left-to-right document, and one that only has a right-to-left part, keeps the italic (the rule is under `html[dir=rtl]`).
#[test]
fn the_verse_notice_is_upright_in_a_right_to_left_document_and_italic_in_any_other() {
    let body = format!("{BODY}<p class=\"verse-notice\">x</p>");
    let upright = "html[dir=rtl] p.verse-notice { font-style: normal; }";
    assert!(rtl_css(&LOOK).contains(upright));
    let ltr = pdf_document_with(&body, "luk", "", "", 2026, None);
    assert!(ltr.contains("p.verse-notice { font-style: italic;") && !ltr.contains(upright));
    let rtl = pdf_document_dir(&body, "luk", "", "", 2026, None, Some("ar"), true);
    assert!(rtl.contains("<html lang=\"ar\" dir=\"rtl\">"));
    assert!(rtl.find("p.verse-notice { font-style: italic;").unwrap() < rtl.find(upright).unwrap(), "the upright rule comes after the look's italic one");
    // a left-to-right document with a right-to-left part has the rule in its sheet, but no `dir=rtl` on the page, so the selector never matches the notice
    let part = part_html(&body, true, false, Some("fa"));
    let mixed = pdf_document_dir(&part, "luk", "", "", 2026, None, None, false);
    assert!(mixed.contains(upright) && mixed.contains("<html><head>"));
}

/// Verse-number order in right-to-left text (problem 5 of the Prince check): a verse number is digits, which join a left-to-right neighbour, so after a verse that ends in a Latin
/// run the number and the full stop land on the wrong side, and before a verse that begins with one the number reads after the word. In a right-to-left part each number is
/// fenced by a right-to-left mark on each side (the same fence the Word writer writes); nothing else of the markup changes, and no other part has them.
#[test]
fn a_verse_number_in_a_right_to_left_part_is_fenced_and_nowhere_else() {
    use doc_look::html::{fence_verse_number, fence_verse_numbers_in_html, VERSE_NUMBER_MARK};
    assert_eq!(VERSE_NUMBER_MARK, '\u{200F}');
    assert_eq!(fence_verse_number("12"), "\u{200F}12\u{200F}");
    let text = r#"<p class="ulb-text"><sup class="vn">1</sup>a USFM. <sup class="vn">2</sup>Word <sup class="vn">3-4</sup>b</p><sup class="other">9</sup><sup class="vn">5"#;
    let fenced = fence_verse_numbers_in_html(text);
    assert_eq!(fenced, "<p class=\"ulb-text\"><sup class=\"vn\">\u{200F}1\u{200F}</sup>a USFM. <sup class=\"vn\">\u{200F}2\u{200F}</sup>Word <sup class=\"vn\">\u{200F}3-4\u{200F}</sup>b</p><sup class=\"other\">9</sup><sup class=\"vn\">5");
    assert_eq!(fence_verse_numbers_in_html("no numbers <b>here</b>"), "no numbers <b>here</b>");
    assert_eq!(fenced.replace('\u{200F}', ""), text, "only the marks were added");
    // a right-to-left part is fenced, in a left-to-right document and in a right-to-left one; a left-to-right part never is
    let part = r#"<p class="ulb-text"><sup class="vn">1</sup>x</p>"#;
    for document_rtl in [false, true] {
        assert!(part_html(part, true, document_rtl, Some("fa")).contains("<sup class=\"vn\">\u{200F}1\u{200F}</sup>"), "{document_rtl}");
    }
    assert!(!part_html(part, false, true, None).contains('\u{200F}'));
    assert_eq!(part_html(part, false, false, None), part);
}

/// A footnote of a Bible chapter in a right-to-left part: its callers (in the verse and at the head of the note) and the reference at the head of the note are fenced by
/// U+200F like a verse number, and the text of the note (Arabic, Urdu or Persian with a Latin or Greek word in it) is left as it is: the paragraph takes its direction from
/// the part's wrapper (`dir="rtl"`), not from its first letter. A left-to-right part has none of it.
#[test]
fn a_note_in_a_right_to_left_part_has_its_callers_and_reference_fenced_and_its_text_alone() {
    let mark = '\u{200F}';
    let cases = [
        ("ar", "arb", "ملاحظة: الكلمة اليونانية <i>λόγος</i> تعني Word"),
        ("ur", "urd", "نوٹ: یونانی لفظ <i>λόγος</i> کا مطلب Word ہے"),
        ("fa", "pes", "یادداشت: واژهٔ یونانی <i>λόγος</i> یعنی Word"),
    ];
    for (lang, _code, text) in cases {
        let caller = r##"<sup class="doc-note-caller" id="footnote-caller-x-ulb-jhn-1-1"><a class="doc-xref" href="#footnote-target-x-ulb-jhn-1-1">1</a></sup>"##;
        let target = r##"<sup class="doc-note-caller" id="footnote-target-x-ulb-jhn-1-1"><a class="doc-xref" href="#footnote-caller-x-ulb-jhn-1-1">1</a></sup>"##;
        let part = format!(
            "<p class=\"ulb-text\"><sup class=\"vn\">1</sup>كلمة{caller} أخرى</p>\n<p class=\"doc-note\">{target} <b class=\"doc-note-ref\">1:1</b> {text}</p>\n<p class=\"doc-note\"><b class=\"doc-note-ref\">1:1</b> Acts 1:1</p>\n"
        );
        let out = part_html(&part, true, true, Some(lang));
        let fenced_caller = format!("<a class=\"doc-xref\" href=\"#footnote-target-x-ulb-jhn-1-1\">{mark}1{mark}</a>");
        let fenced_target = format!("<a class=\"doc-xref\" href=\"#footnote-caller-x-ulb-jhn-1-1\">{mark}1{mark}</a>");
        assert!(out.contains(&fenced_caller) && out.contains(&fenced_target), "{lang}: {out}");
        assert_eq!(out.matches(&format!("<b class=\"doc-note-ref\">{mark}1:1{mark}</b>")).count(), 2, "{lang}: the reference of each note");
        assert!(out.contains(text), "{lang}: the text of the note is untouched");
        assert!(!out.contains("dir=\"auto\""), "{lang}: the direction is the part's");
        // only the marks were added, and the ids are as they were
        let stripped = out.replace(mark, "");
        assert!(stripped.contains(&part), "{lang}: nothing but the marks was added");
        // a left-to-right part of the same markup is its own string
        assert_eq!(part_html(&part, false, false, None), part);
    }
    // the italic of the alternate-translation words is upright in a right-to-left document (the look of the notice's rule)
    assert!(rtl_css(&LOOK).contains("div.rtl p.doc-note i { font-style: normal; }"));
}

#[test]
fn a_parenthesised_latin_name_in_right_to_left_text_is_fenced_on_both_sides() {
    use doc_look::html::fence_ltr_parenthesized as f;
    assert_eq!(f("\u{0627}\u{0631}\u{062f}\u{0648} (Urdu)/English (English)"), "\u{0627}\u{0631}\u{062f}\u{0648} \u{200F}(Urdu)\u{200F}/English \u{200F}(English)\u{200F}");
    // already fenced, a group with an Arabic letter in it, a group with no letter and a text with no group are left as they are
    assert_eq!(f("\u{200F}(Urdu)\u{200F}"), "\u{200F}(Urdu)\u{200F}");
    for same in ["x (\u{0627})", "x (1/3)", "no group", "open (only", "ا (a (b)"] {
        assert_eq!(f(same), same, "{same}");
    }
}

#[test]
fn an_arabic_script_name_in_parentheses_before_arabic_script_text_in_a_left_to_right_line_is_fenced_on_both_sides_with_left_to_right_marks() {
    use doc_look::html::{fence_rtl_parenthesized as f, fence_title_line as title};
    assert_eq!(f("Urdu (\u{0627}\u{0631}\u{062f}\u{0648}): \u{06cc}"), "Urdu \u{200E}(\u{0627}\u{0631}\u{062f}\u{0648})\u{200E}: \u{06cc}");
    // idempotent; a group with a Latin letter, with no letter, with a nested bracket, an unclosed one, a group at the end of the line or before Latin text (the neutrals then take the
    // left-to-right direction as they are) and a text with no group are left as they are
    assert_eq!(f("Urdu \u{200E}(\u{0627})\u{200E}: \u{06cc}"), "Urdu \u{200E}(\u{0627})\u{200E}: \u{06cc}");
    for same in ["x (a): \u{06cc}", "x (1/3): \u{06cc}", "x (\u{0627}a): \u{06cc}", "no group", "open (\u{0627}: \u{06cc}", "x (\u{0627} (b)): \u{06cc}", "x (\u{0627})", "x (\u{0627}): Notes for \u{06cc}"] {
        assert_eq!(f(same), same, "{same}");
    }
    // the title line: a line that starts in Latin is fenced, a line that starts in Arabic script (a right-to-left paragraph) and an English line are returned as they are
    let urdu = "Urdu (\u{0627}): \u{06cc}";
    assert_eq!(title(urdu), "Urdu \u{200E}(\u{0627})\u{200E}: \u{06cc}");
    assert_eq!(title(&title(urdu)), title(urdu));
    for same in ["\u{0627} (\u{0627}): \u{06cc}", "\u{0627} (Urdu): Jude", "English (English): Translation Notes for Jude", ""] {
        assert_eq!(title(same), same, "{same}");
    }
}
