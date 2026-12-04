#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A Translation Words list under a heading in another language than English keeps its list in the docx look. The books come with the code of their type
//! (`resource_type`), as the pipeline writes them; the heading's words ("Mots de traduction") classify nothing on their own.

use doc_interleave::run_json;
use serde_json::{json, Value};

fn run(lang: &str, tw_name: &str, tn_name: &str, tw_mode: &str) -> Vec<String> {
    let input = json!({
        "request": {"assembly_strategy_kind": "blo", "document_request_source": "ui", "tw_mode": tw_mode, "resource_requests": [
            {"lang_code": lang, "resource_type": "ulb", "book_code": "mat"}, {"lang_code": lang, "resource_type": "tn", "book_code": "mat"}, {"lang_code": lang, "resource_type": "tw", "book_code": "mat"}]},
        "books": {
          "usfm": [{"lang_code": lang, "lang_name": lang, "book_code": "mat", "national_book_name": "Matthieu", "resource_type_name": "Bible", "resource_type": "ulb",
                    "chapters": [[1, {"content": "<p>Abraham engendra</p>", "verses": [["1", "<span>Abraham engendra</span>"]]}]]}],
          "tn": [{"lang_code": lang, "lang_name": lang, "book_code": "mat", "resource_type_name": tn_name, "resource_type": "tn", "book_intro": "",
                  "chapters": [[1, {"intro_html": "", "verses": [["1", "<h4>Matthew 1:1</h4><h5>Note</h5><p>text</p>"]]}]]}],
          "tw": [{"lang_code": lang, "lang_name": lang, "resource_type_name": tw_name, "resource_type": "tw",
                  "name_content_pairs": [{"localized_word": "Abraham", "path": "bible/names/abraham.md", "content": "<h3>Abraham</h3><p>x</p>"}]}]},
        "structure": "proposed_look",
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{out}");
    out["parts"].as_array().unwrap().iter().map(|p| p["content"].as_str().unwrap().to_string()).collect()
}

fn words_list(parts: &[String]) -> Vec<&String> {
    parts.iter().filter(|p| p.starts_with("<p class=\"tw-list\">")).collect()
}

#[test]
fn the_word_list_is_kept_under_a_heading_in_another_language() {
    for mode in ["link", "include"] {
        let fr = run("fr", "Mots de traduction", "Notes de traduction", mode);
        assert_eq!(words_list(&fr).len(), 1, "{mode}: {fr:?}");
        assert!(!fr.iter().any(|p| p.starts_with("<div>")), "{mode}: no list is left unwritten: {fr:?}");
        let en = run("en", "Translation Words", "Translation Notes", mode);
        assert_eq!(words_list(&en).len(), 1);
        // the notes of the same language are in the look too (their verse reference is a level-2 heading)
        assert!(fr.iter().any(|p| p.contains("<h2 class=\"tn-verse-ref\">")), "{mode}: {fr:?}");
    }
}

#[test]
fn the_same_document_in_french_and_english_has_the_same_structure() {
    let shape = |parts: Vec<String>| -> Vec<String> { parts.iter().map(|p| p.split('>').next().unwrap_or("").to_string()).collect() };
    assert_eq!(shape(run("fr", "Mots de traduction", "Notes de traduction", "link")), shape(run("en", "Translation Words", "Translation Notes", "link")));
}
