#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Rust emitters against what the Python generator makes (tests/golden/, written by tools/look/look_golden.py, checked in CI).
//! Text that carries numbers is compared after normalising Python's `12.0` to `12` (equivalent CSS); the XML is compared exactly.

use doc_look::css::{look_css, page_css, style_css};
use doc_look::docx::{numbering_xml, styles_xml};
use doc_look::html::{front_matter, pdf_document};
use doc_look::table::LOOK;
use serde_json::Value;

fn golden(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("golden {name}: {e}"))
}

/// `12.0` to `12`: a digit, `.0`, and no digit after.
fn norm(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '.' && i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1) == Some(&'0') && !c.get(i + 2).is_some_and(|d| d.is_ascii_digit()) {
            i += 2;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn same(name: &str, got: &str) {
    let want = golden(name);
    if norm(&want) != norm(got) {
        let at = norm(&want).chars().zip(norm(got).chars()).position(|(a, b)| a != b).unwrap_or(0);
        let (w, g) = (norm(&want), norm(got));
        let lo = at.saturating_sub(60);
        panic!("{name} differs at char {at}:\n want …{}…\n  got …{}…", &w.chars().skip(lo).take(160).collect::<String>(), &g.chars().skip(lo).take(160).collect::<String>());
    }
}

fn exactly(name: &str, got: &str) {
    assert!(golden(name) == got, "{name} differs (first difference at byte {})", golden(name).bytes().zip(got.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(golden(name).len())));
}

fn numerically_equal(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => assert!(x.as_f64() == y.as_f64(), "{path}: {x} != {y}"),
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: length");
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                numerically_equal(p, q, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>(), "{path}: keys");
            for (k, v) in x {
                numerically_equal(v, &y[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}

#[test]
fn the_table_is_the_pythons() {
    let want: Value = serde_json::from_str(&golden("look.json")).unwrap();
    let got: Value = serde_json::from_str(&doc_look::table::look_json()).unwrap();
    numerically_equal(&want, &got, "look");
}

#[test]
fn styles_and_numbering_are_byte_identical() {
    exactly("styles.xml", &styles_xml(&LOOK));
    exactly("numbering.xml", &numbering_xml());
}

#[test]
fn css_matches() {
    same("css-style.css", &style_css(&LOOK));
    same("css-look.css", &look_css());
    same("css-page-luk.css", &page_css("luk"));
    same("css-page-quote.css", &page_css("Tit \"us\" \\ one\ntwo"));
    same("css-page-generated.css", &doc_look::css::page_css_full("luk", &doc_look::css::english_footer(), Some(GENERATED), false));
}

#[test]
fn front_matter_matches() {
    same("front-matter.html", &front_matter("Cebuano (Cebuano): ULB for Luke & <John>", "Lucas 'x'", 2026));
    same("front-matter-one.html", &front_matter("", "Only second", 2026));
}

const BODY: [&str; 3] = [
    r#"<h1 class="resource-title">Unlocked Literal Bible</h1><p class="line-space"></p>"#,
    r##"<p class="ulb-chapter-num">1</p><p class="ulb-text"><sup class="vn">1</sup>In the beginning &amp; so on <a href="#x">link</a></p>"##,
    r#"<h4 class="tn-note">Note</h4><p class="indented">Indented</p><ul><li class="bullet-3">b</li></ul>"#,
];

/// The body of the run goldens (`ci/look_golden.py` `RUN_BODY`): a book name, then the resource title, at the start.
const RUN_BODY: [&str; 3] = [
    r#"<h1 class="resource-title">Lucas</h1><p class="line-space"></p><h1 class="resource-title">Unlocked Literal Bible &amp; more</h1>"#,
    r#"<p class="ulb-chapter-num">1</p><p class="ulb-text"><sup class="vn">1</sup>In the beginning</p>"#,
    r#"<p class="line-space"></p><h1 class="resource-title">Translation Notes</h1>"#,
];

/// The footer's "Generated on ..." line as printed (`ci/look_golden.py` is given the same text: it holds a quote, which the CSS string escapes).
const GENERATED: &str = "Generated on 2026-12-08 09:05:07 \"x\"";

#[test]
fn documents_match() {
    let body = BODY.concat();
    same("html-pdf-1c.html", &pdf_document(&body, "luk", "Cebuano: ULB <1>", r#"Lucas & "Juan""#, 2026));
    same("html-pdf-1c-notitle.html", &pdf_document(&body, "", "", "", 2026));
    same("html-pdf-run.html", &pdf_document(&RUN_BODY.concat(), "luk", "Cebuano: ULB <1>", r#"Lucas & "Juan""#, 2026));
    same("html-pdf-1c-generated.html", &doc_look::html::pdf_document_full(&body, "luk", "Cebuano: ULB <1>", r#"Lucas & "Juan""#, 2026, None, Some(GENERATED), None, false));
}

/// The PDF's author is the app that made it: DOC (the only app with a PDF); the engines copy the meta tag into the Info dictionary's /Author.
#[test]
fn the_pdf_author_is_doc() {
    assert!(pdf_document("", "luk", "", "", 2026).contains(r#"<meta name="author" content="DOC">"#));
}

/// The notice for a language with no verse text has its CSS rule only in a document that has the notice; every other document's source is as it was.
#[test]
fn the_notice_rule_is_in_the_pdf_source_only_when_the_body_has_the_notice() {
    let with = pdf_document(r#"<h1 class="resource-title">T</h1><p class="verse-notice">No verse text was found for gu, so its verse cells are empty.</p>"#, "luk", "", "", 2026);
    assert!(with.contains("p.verse-notice { font-style: italic; font-size: 9pt; color: #767676; }"));
    let without = pdf_document(r#"<h1 class="resource-title">T</h1>"#, "luk", "", "", 2026);
    assert!(!without.contains("verse-notice"));
}

/// The Han step of the Chinese drafts: `lang` and the font stack are written only for Simplified Chinese; every other document's PDF source is what it was.
#[test]
fn simplified_chinese_gets_lang_and_the_han_font_stack_and_nothing_else_changes() {
    use doc_look::html::{han_css, han_lang, pdf_document_lang, pdf_document_with};
    for yes in ["zh", "ZH", "zh-CN", "zh_cn", "zh-SG", "zh-Hans", "zh-Hans-CN", "cmn", "cmn-Hans"] {
        assert_eq!(han_lang(yes), Some("zh-Hans"), "{yes}");
    }
    for no in ["zh-Hant", "zh-TW", "zh-HK", "zh-MO", "zh-Hant-TW", "cmn-Hant", "en", "ja", "ko", "fr", "zhx", "ceb", "", "yue-HK"] {
        assert_eq!(han_lang(no), None, "{no}");
    }
    let body = r#"<h1 class="resource-title">T</h1>"#;
    let base = pdf_document_with(body, "luk", "", "", 2026, None);
    assert_eq!(base, pdf_document(body, "luk", "", "", 2026));
    assert_eq!(pdf_document_lang(body, "luk", "", "", 2026, None, None), base, "no language: byte for byte the document it was");
    assert!(!base.contains("lang=") && !base.contains(":lang("));
    let zh = pdf_document_lang(body, "luk", "", "", 2026, None, Some("zh-Hans"));
    assert!(zh.starts_with("<!doctype html>\n<html lang=\"zh-Hans\"><head>"));
    assert!(zh.contains(&han_css()) && han_css() == ":lang(zh) { font-family: 'Noto Sans CJK SC', 'Noto Sans'; }");
    // only the opening tag and the one rule differ
    assert_eq!(zh.replace("<html lang=\"zh-Hans\">", "<html>").replace(&format!("\n{}", han_css()), ""), base);
    // a language that is not Chinese given by a caller gets `lang` but not the Han rule
    let fr = pdf_document_lang(body, "luk", "", "", 2026, None, Some("fr"));
    assert!(fr.contains("<html lang=\"fr\">") && !fr.contains(":lang("));
}
