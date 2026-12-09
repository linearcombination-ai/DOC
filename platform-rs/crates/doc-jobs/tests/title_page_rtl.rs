#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The DOC title page line of an Arabic-script label language (`{language} ({own_name}): {books} کے لیے {resources}`), through the real draft catalog and the real writers.
//!
//! A line that starts in Latin (the English name of the language, always the case for a catalog language) is a left-to-right paragraph in Word, and its tail is Arabic script:
//! to Word's classic bidi the `)` after the native name, the colon and the space lie between two right-to-left letters and take their direction, so the group loses its closing
//! parenthesis. The Word writer fences the Arabic-script group with U+200E on each side (`doc_look::html::fence_title_line`). The line itself (DOC's HTML and the PDF, whose
//! engines implement the paired-bracket rule and draw it right as it is: checked with Prince) is not changed, and the line of any other language is what it always was.

use doc_jobs::pipeline::{label_lang_of, label_sets, resource_name};
use doc_jobs::titles::{title_page_strings_with, TitleDto};
use doc_l10n::{shipped_store, Approval, Labeler};
use serde_json::json;

const LRM: char = '\u{200E}';
const RLM: char = '\u{200F}';

struct Built {
    line: String,
    label: Option<String>,
    xml: String,
    html: String,
}

/// The title line and the first Title paragraph of the Word file, and the PDF front matter, for a one-resource request in `code` whose language is named `name` (English
/// name) and `own` (its own name) and whose book has the national name `book`.
fn build(code: &str, name: &str, own: &str, book: &str) -> Built {
    let labeler = Labeler::with_store(shipped_store(Approval::Draft));
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": [{"lang_code": code, "resource_type": "tn", "book_code": "jud"}]});
    let valid = doc_request::request::validate(&raw).unwrap();
    let sets = label_sets(&labeler, &valid);
    let dto = TitleDto { lang_code: code.into(), lang_name: name.into(), localized_lang_name: own.into(), resource_type_name: resource_name(&sets, code, "tn"), book_code: "jud".into() };
    let names = [(code.to_string(), "jud".to_string(), book.to_string())];
    let (line, _) = title_page_strings_with(&[dto], &names, &sets);
    let label = label_lang_of(&sets, &valid);
    let job = doc_docx::Job { book: "Jude", title1: &line, title2: "", year: 2026, parts: &["<p>x</p>"], books: &[], page_footer: None, generated_on: None, label_lang: label.as_deref(), rtl: &[] };
    let files = doc_docx::body::build(&job).unwrap().files;
    let doc = String::from_utf8(files.iter().find(|(n, _)| n == "word/document.xml").unwrap().1.clone()).unwrap();
    let at = doc.find("<w:p>").unwrap();
    let xml = doc[at..at + doc[at..].find("</w:p>").unwrap() + 6].to_string();
    let front = doc_look::html::front_matter_preset(&line, "", 2026, None);
    let html = front.lines().find(|l| l.contains("<h1")).unwrap().to_string();
    Built { line, label, xml, html }
}

fn marks(s: &str) -> String {
    s.replace(LRM, "<LRM>").replace(RLM, "<RLM>")
}

const URDU_BOOK: &str = "یہوداہ";
const URDU_LINE: &str = "Urdu (اردو): یہوداہ کے لیے ترجمے کے نوٹس";

#[test]
fn an_urdu_line_that_starts_in_latin_is_unchanged_in_html_and_has_its_native_name_fenced_in_word() {
    let b = build("ur", "Urdu", "اردو", URDU_BOOK);
    assert_eq!(b.line, URDU_LINE);
    assert_eq!(b.html, format!("<h1 class=\"title\">{URDU_LINE}</h1>"), "the PDF and DOC's HTML have the line as it is");
    // Word: a left-to-right paragraph (it starts in Latin: no w:bidi); the name is in a right-to-left run of its own, the marks are in plain runs with the brackets and the colon
    assert!(b.xml.starts_with(r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr>"#), "{}", b.xml);
    let t: Vec<&str> = b.xml.split("<w:t xml:space=\"preserve\">").skip(1).map(|r| r.split("</w:t>").next().unwrap()).collect();
    assert_eq!(t.iter().map(|s| marks(s)).collect::<Vec<_>>(), ["Urdu <LRM>(", "اردو", ")<LRM>: ", "یہوداہ کے لیے ترجمے کے نوٹس"], "{}", b.xml);
    assert_eq!(b.xml.matches("<w:rtl/>").count(), 2, "the two Arabic-script runs are right to left, the others are not: {}", b.xml);
}

#[test]
fn a_persian_and_an_arabic_line_are_fenced_in_word_the_same_way() {
    let fa = build("fa", "Persian", "فارسی", URDU_BOOK);
    assert_eq!(fa.line, "Persian (فارسی): یادداشت‌های ترجمه برای کتاب‌های یہوداہ");
    assert!(fa.xml.contains("Persian \u{200E}(") && fa.xml.contains(")\u{200E}: ") && !fa.xml.contains("<w:bidi/>"), "{}", fa.xml);
    let ar = build("arb", "Arabic", "العربية", URDU_BOOK);
    assert_eq!(ar.line, "Arabic (العربية): ملاحظات الترجمة للأسفار: یہوداہ");
    assert!(ar.xml.contains("Arabic \u{200E}(") && ar.xml.contains(")\u{200E}: ") && !ar.xml.contains("<w:bidi/>"), "{}", ar.xml);
    assert_eq!(ar.label.as_deref(), Some("arb"));
}

#[test]
fn a_line_that_starts_in_arabic_script_is_written_as_before_bidi_and_one_run() {
    // a language named in its own script first (not what the catalog gives, but the frame allows it): a right-to-left paragraph, where the group is enclosed already
    let b = build("ur", "اردو", "اردو", URDU_BOOK);
    assert_eq!(b.line, "اردو (اردو): یہوداہ کے لیے ترجمے کے نوٹس");
    assert!(b.xml.starts_with(r#"<w:p><w:pPr><w:pStyle w:val="Title"/><w:bidi/></w:pPr>"#), "{}", b.xml);
    assert!(!b.xml.contains(LRM) && !b.xml.contains(RLM) && b.xml.matches("<w:r>").count() == 1, "{}", b.xml);
}

#[test]
fn a_urdu_line_in_a_document_with_english_labels_is_fenced_the_same_way() {
    // the second language of a request (or any language when the label language is not Urdu): its line is written with its own labels, whatever the first language's are
    let b = build("ur", "Urdu", "اردو", URDU_BOOK);
    let job = doc_docx::Job { book: "Jude", title1: "English (English): Translation Notes for Jude", title2: &b.line, year: 2026, parts: &["<p>x</p>"], books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: &[] };
    let files = doc_docx::body::build(&job).unwrap().files;
    let doc = String::from_utf8(files.iter().find(|(n, _)| n == "word/document.xml").unwrap().1.clone()).unwrap();
    assert_eq!(doc.matches(LRM).count(), 2, "{doc}");
    assert!(doc.contains("<w:t xml:space=\"preserve\">English (English): Translation Notes for Jude</w:t>"), "the English line is as before: {doc}");
}

#[test]
fn the_lines_of_left_to_right_languages_and_of_english_labels_have_no_mark_and_their_word_paragraph_is_unchanged() {
    for (code, name, own, line) in [
        ("fr", "French", "Français", "French (Français)\u{a0}: Notes de traduction pour Judas"),
        ("es-419", "Spanish", "Español", "Spanish (Español): Notas de traducción para Judas"),
        ("hi", "Hindi", "हिन्दी", "Hindi (हिन्दी): यहूदा के लिए अनुवाद टिप्पणियाँ"),
        ("en", "English", "English", "English (English): Translation Notes for Judas"),
    ] {
        let book = if code == "hi" { "यहूदा" } else { "Judas" };
        let b = build(code, name, own, book);
        assert!(!b.line.contains(LRM) && !b.line.contains(RLM), "{code}: {}", marks(&b.line));
        assert_eq!(b.line, line, "{code}");
        assert!(!b.xml.contains(LRM) && !b.xml.contains(RLM) && !b.xml.contains("<w:bidi/>"), "{code}: {}", b.xml);
    }
    // an Urdu name in an English-labelled line (the default approval switch makes every request English-labelled, and an English frame has Latin after the name): no mark either
    let en = build("en", "Urdu", "اردو", "Jude");
    assert_eq!(en.line, "Urdu (اردو): Translation Notes for Jude");
    assert!(!en.xml.contains(LRM), "{}", en.xml);
}
