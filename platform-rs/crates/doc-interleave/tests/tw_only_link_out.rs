#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A language with Translation Words and no Bible book in the request prints a link page in link mode: a Heading 1 with the resource type's name and one paragraph with a sentence
//! and the link to the language's Translation Words on Bible In Every Language (the address the per-word links use), after the rest of that language's content. Python prints
//! nothing there (its word lists are made from Bible text), so the Python-parity compat (`as_built`) prints nothing, and `include` and `include_used` are as they were.

use doc_interleave::run_json;
use serde_json::{json, Value};

const URL_EN: &str = "https://bibleineverylanguage.org/resources/languages/en?resource-type=tw";
const URL_CEB: &str = "https://bibleineverylanguage.org/resources/languages/ceb?resource-type=tw";

fn tw(lang: &str, name: &str, direction: &str) -> Value {
    json!({"lang_code": lang, "lang_name": name, "resource_type_name": "Translation Words", "resource_type": "tw", "lang_direction": direction,
           "name_content_pairs": [{"localized_word": "Abraham", "path": "bible/names/abraham.md", "content": "<h3>Abraham</h3><p>x</p>"}]})
}

fn tn(lang: &str) -> Value {
    json!({"lang_code": lang, "lang_name": lang, "book_code": "jud", "resource_type_name": "Translation Notes", "resource_type": "tn", "book_intro": "",
           "chapters": [[1, {"intro_html": "", "verses": [["1", "<div><h4>Jude 1:1</h4><h5>Note</h5><p>text</p></div>"]]}]]})
}

fn usfm(lang: &str) -> Value {
    json!({"lang_code": lang, "lang_name": lang, "book_code": "jud", "national_book_name": "Jude", "resource_type_name": "Bible", "resource_type": "ulb",
           "chapters": [[1, {"content": "<p>Abraham was there</p>", "verses": [["1", "<span>Abraham was there</span>"]]}]]})
}

struct Run {
    parts: Vec<String>,
    rtl: Vec<bool>,
}

fn run_with(types: &[(&str, &str)], books: Value, strategy: &str, tw_mode: &str, compat: &str, structure: &str) -> Run {
    let resources: Vec<Value> = types.iter().map(|(l, t)| json!({"lang_code": l, "resource_type": t, "book_code": "jud"})).collect();
    let input = json!({
        "request": {"assembly_strategy_kind": strategy, "document_request_source": "ui", "tw_mode": tw_mode, "resource_requests": resources},
        "books": books, "bug_compat": compat, "structure": structure,
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{out}");
    let list = out["parts"].as_array().unwrap();
    Run { parts: list.iter().map(|p| p["content"].as_str().unwrap().to_string()).collect(), rtl: list.iter().map(|p| p["is_rtl"].as_bool().unwrap_or(false)).collect() }
}

fn run(types: &[(&str, &str)], books: Value, strategy: &str, tw_mode: &str) -> Run {
    run_with(types, books, strategy, tw_mode, "fixed", "as_built")
}

fn sentence(shown: &str, url: &str) -> String {
    format!("The Translation Words for {shown} are not printed in this document. They are available online: <a href='{url}'>{url}</a>")
}

#[test]
fn a_request_of_translation_words_only_has_the_heading_and_the_link_in_every_strategy() {
    for strategy in ["lbo", "blo", "lvo", "bvo"] {
        let r = run(&[("en", "tw")], json!({"tw": [tw("en", "English", "ltr")]}), strategy, "link");
        assert_eq!(r.parts, ["<h1 class='book-name'>Translation Words</h1>".to_string(), format!("<div>{}</div>", sentence("English (en)", URL_EN))], "{strategy}");
        assert_eq!(r.rtl, [false, false]);
    }
}

#[test]
fn the_look_gives_the_page_a_resource_title_and_a_paragraph() {
    let r = run_with(&[("en", "tw")], json!({"tw": [tw("en", "English", "ltr")]}), "lbo", "link", "fixed", "proposed_look");
    assert_eq!(r.parts[0], "<h1 class=\"resource-title\">Translation Words</h1>");
    assert_eq!(r.parts[1], format!("<p class=\"tw-list\">{}</p>\n", sentence("English (en)", URL_EN)));
}

#[test]
fn notes_and_words_without_a_bible_have_the_page_after_the_notes() {
    let r = run(&[("en", "tn"), ("en", "tw")], json!({"tn": [tn("en")], "tw": [tw("en", "English", "ltr")]}), "lbo", "link");
    let at = r.parts.iter().position(|p| p == "<h1 class='book-name'>Translation Words</h1>").expect("the heading");
    assert_eq!(at, r.parts.len() - 2, "the page is the last two parts: {:?}", r.parts);
    assert!(r.parts[..at].iter().any(|p| p.contains("Jude 1:1")), "the notes come first");
    assert_eq!(r.parts.iter().filter(|p| p.contains(URL_EN)).count(), 1);
}

#[test]
fn a_bible_of_the_language_means_the_word_lists_as_before_and_no_page() {
    let r = run(&[("en", "ulb"), ("en", "tw")], json!({"usfm": [usfm("en")], "tw": [tw("en", "English", "ltr")]}), "lbo", "link");
    assert!(r.parts.iter().any(|p| p.contains("<span><a href='https://bibleineverylanguage.org/resources/languages/en?resource-type=tw'>Abraham</a></span>")), "{:?}", r.parts);
    assert!(!r.parts.iter().any(|p| p.contains("are not printed in this document")), "{:?}", r.parts);
}

#[test]
fn two_languages_get_a_page_each_named_by_language_after_their_own_content() {
    let books = json!({"tn": [tn("en")], "tw": [tw("en", "English", "ltr"), tw("ceb", "Cebuano", "ltr")]});
    let r = run(&[("en", "tn"), ("en", "tw"), ("ceb", "tw")], books, "lbo", "link");
    let headings: Vec<&String> = r.parts.iter().filter(|p| p.starts_with("<h1 class='book-name'>Translation Words")).collect();
    assert_eq!(headings, ["<h1 class='book-name'>Translation Words (en)</h1>", "<h1 class='book-name'>Translation Words (ceb)</h1>"]);
    assert!(r.parts.iter().any(|p| p.contains(&sentence("Cebuano (ceb)", URL_CEB))));
    assert!(r.parts.iter().any(|p| p.contains(&sentence("English (en)", URL_EN))));
    let notes = r.parts.iter().position(|p| p.contains("Jude 1:1")).unwrap();
    let en_page = r.parts.iter().position(|p| p.contains("(en)</h1>")).unwrap();
    assert!(notes < en_page, "the English page follows the English notes");
}

#[test]
fn a_right_to_left_language_has_the_address_in_a_left_to_right_isolate_and_the_parts_are_right_to_left() {
    let r = run(&[("ar", "tw")], json!({"tw": [tw("ar", "Arabic", "rtl")]}), "lbo", "link");
    assert_eq!(r.rtl, [true, true]);
    assert!(r.parts[1].contains(&format!("\u{2066}<a href='https://bibleineverylanguage.org/resources/languages/ar?resource-type=tw'>https://bibleineverylanguage.org/resources/languages/ar?resource-type=tw</a>\u{2069}")), "{}", r.parts[1]);
    let ltr = run(&[("en", "tw")], json!({"tw": [tw("en", "English", "ltr")]}), "lbo", "link");
    assert!(!ltr.parts[1].contains('\u{2066}') && !ltr.parts[1].contains('\u{2069}'), "a left-to-right part has no isolate");
}

#[test]
fn the_python_parity_compat_prints_nothing_for_words_alone_and_for_notes_and_words() {
    let r = run(&[("en", "tw")], json!({"tw": [tw("en", "English", "ltr")]}), "lbo", "link");
    assert_eq!(r.parts.len(), 2);
    let parity = run_with(&[("en", "tw")], json!({"tw": [tw("en", "English", "ltr")]}), "lbo", "link", "as_built", "as_built");
    assert!(parity.parts.is_empty(), "{:?}", parity.parts);
    let parity = run_with(&[("en", "tn"), ("en", "tw")], json!({"tn": [tn("en")], "tw": [tw("en", "English", "ltr")]}), "lbo", "link", "as_built", "as_built");
    assert!(!parity.parts.iter().any(|p| p.contains("Translation Words")), "{:?}", parity.parts);
}

#[test]
fn include_modes_print_the_whole_list_and_no_link_page() {
    for mode in ["include", "include_used"] {
        // the Python-parity compat prints the section as it always was: a Heading 2
        let parity = run_with(&[("en", "tw")], json!({"tw": [tw("en", "English", "ltr")]}), "lbo", mode, "as_built", "as_built");
        assert!(parity.parts.iter().any(|p| p.starts_with("<h2>Translation Words</h2>")), "{mode}: {:?}", parity.parts);
        // the product's compat: a Heading 1 for the block (tests/tw_definitions_look.rs), the entries after it
        let r = run(&[("en", "tw")], json!({"tw": [tw("en", "English", "ltr")]}), "lbo", mode);
        assert_eq!(r.parts[0], "<h1 class='book-name'>Translation Words</h1>", "{mode}: {:?}", r.parts);
        assert!(r.parts.iter().any(|p| p.starts_with("<h3 id=\"en-abraham\">Abraham</h3>")), "{mode}: {:?}", r.parts);
        assert!(!r.parts.iter().any(|p| p.contains("are not printed in this document")), "{mode}");
    }
}

#[test]
fn a_language_without_translation_words_prints_nothing() {
    let r = run(&[("en", "tn")], json!({"tn": [tn("en")]}), "lbo", "link");
    assert!(!r.parts.iter().any(|p| p.contains("Translation Words")), "{:?}", r.parts);
}

#[test]
fn the_address_of_the_page_and_of_the_word_links_is_one_function() {
    assert_eq!(doc_interleave::tw::biel_tw_url("es-419"), "https://bibleineverylanguage.org/resources/languages/es-419?resource-type=tw");
}
