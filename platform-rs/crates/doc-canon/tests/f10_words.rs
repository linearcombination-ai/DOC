//! fr f10 (French Louis Segond 1910, `\w word|strong="G976"\w*` on nearly every word): the verse text of the DOC document
//! must be the words, with no Strong's markup, no attributes, and the spaces between the words kept. The expected texts are
//! what DOC's Python left on the same verses (`clean_chapter_html` + `split_into_verses`, the `fr_f10` entries of
//! `fixtures/stet-passages/verse_oracle.json.gz`, repository `WA-Catalog/fr_f10` at the pinned commit).

use doc_canon::look::{ulb_chapter_html, UlbOptions};
use doc_canon::usfm::{parse_book, verse_html};

const SOURCE: &str = include_str!("fixtures/fr_f10_words.usfm");

/// Python's `<span class="verse">` text for Matthew 1:1-3 (as the oracle holds it, trailing blank trimmed).
const PYTHON: [&str; 3] = [
    "Généalogie de Jésus-Christ, fils de David, fils d'Abraham.",
    "Abraham engendra Isaac; Isaac engendra Jacob; Jacob engendra Juda et ses frères;",
    "Juda engendra de Thamar Pharès et Zara; Pharès engendra Esrom; Esrom engendra Aram;",
];

/// Drop every `<open ...>...</close>` element (verse numbers, the chapter number), then the tags, then collapse spaces.
fn drop_element(html: &str, open: &str, close: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find(open) {
        out.push_str(&rest[..i]);
        match rest[i..].find(close) {
            Some(j) => rest = &rest[i + j + close.len()..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn text_of(html: &str) -> String {
    let html = drop_element(&drop_element(html, "<sup", "</sup>"), "<p class=\"ulb-chapter-num\"", "</p>");
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn verse_text_is_the_words_as_python_left_them() {
    let model = parse_book(SOURCE);
    let verses = &model.chapters[0].verses;
    assert_eq!(verses.len(), 3);
    for (v, want) in verses.iter().zip(PYTHON) {
        assert_eq!(text_of(&verse_html(&v.text_doc)), want, "verse {}", v.label);
    }
}

#[test]
fn the_docx_chapter_text_keeps_the_spaces_between_word_entries() {
    let model = parse_book(SOURCE);
    let html = ulb_chapter_html(&model.chapters[0], &UlbOptions::default());
    assert!(!html.contains("strong"), "attributes leaked: {html}");
    assert!(!html.contains('|') && !html.contains('\\'), "markup leaked: {html}");
    assert_eq!(text_of(&html), PYTHON.join(" "), "{html}");
}
