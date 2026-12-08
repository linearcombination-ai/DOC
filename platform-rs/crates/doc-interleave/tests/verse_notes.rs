#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Where a Bible verse's footnotes and cross references stand in the parts. In a chapter layout (`lbo`, `blo`) the note block is the end of the chapter's own content, so it comes
//! after the chapter's text and before the chapter's Translation Notes and Questions; in a verse layout (`lvo`, `bvo`) a verse's own notes are a part of their own right after the
//! verse and before the verse's Translation Notes and Questions, and a verse with none has none. The text of a note is looked at by nothing else: Translation Words are found in
//! the verse's own text, not in the note under it.

use doc_interleave::run_json;
use serde_json::{json, Value};

const NOTE_1: &str = "<p class=\"doc-note\"><sup class=\"doc-note-caller\" id=\"t1\"><a class=\"doc-xref\" href=\"#c1\">1</a></sup> <b class=\"doc-note-ref\">1:1</b> Abraham in some copies</p>\n";

fn run(strategy: &str) -> Vec<String> {
    let verses = json!([["1", "<span>Abraham one</span>", NOTE_1], ["2", "<span>second</span>"]]);
    let chapter_content = format!("<p class=\"ulb-text\"><sup class=\"vn\">1</sup>Abraham one</p>\n{NOTE_1}");
    let input = json!({
        "request": {"assembly_strategy_kind": strategy, "document_request_source": "ui", "tw_mode": "include", "resource_requests": [
            {"lang_code": "en", "resource_type": "ulb", "book_code": "mat"}, {"lang_code": "en", "resource_type": "tn", "book_code": "mat"}, {"lang_code": "en", "resource_type": "tw", "book_code": "mat"}]},
        "books": {
          "usfm": [{"lang_code": "en", "lang_name": "English", "book_code": "mat", "national_book_name": "Matthew", "resource_type_name": "Bible", "resource_type": "ulb",
                    "chapters": [[1, {"content": chapter_content, "verses": verses}]]}],
          "tn": [{"lang_code": "en", "lang_name": "English", "book_code": "mat", "resource_type_name": "Translation Notes", "resource_type": "tn", "book_intro": "",
                  "chapters": [[1, {"intro_html": "", "verses": [["1", "<h4>Matthew 1:1</h4><p>tn one</p>"], ["2", "<h4>Matthew 1:2</h4><p>tn two</p>"]]}]]}],
          "tw": [{"lang_code": "en", "lang_name": "English", "resource_type_name": "Translation Words", "resource_type": "tw",
                  "name_content_pairs": [{"localized_word": "copies", "path": "bible/other/copies.md", "content": "<h3>copies</h3><p>x</p>"}]}]},
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{strategy}: {out}");
    out["parts"].as_array().unwrap().iter().map(|p| p["content"].as_str().unwrap().to_string()).collect()
}

fn at(parts: &[String], needle: &str) -> usize {
    parts.iter().position(|p| p.contains(needle)).unwrap_or_else(|| panic!("no part with {needle}: {parts:#?}"))
}

#[test]
fn in_a_chapter_layout_the_block_ends_the_chapter_and_comes_before_the_chapters_notes() {
    for strategy in ["lbo", "blo"] {
        let parts = run(strategy);
        let chapter = at(&parts, "Abraham one</p>");
        assert!(parts[chapter].ends_with(NOTE_1), "{strategy}: the note block is the end of the chapter's own part");
        assert!(chapter < at(&parts, "tn one"), "{strategy}");
        assert_eq!(parts.iter().filter(|p| p.contains("doc-note-caller")).count(), 1, "{strategy}: it is written once");
    }
}

#[test]
fn in_a_verse_layout_a_verses_notes_are_a_part_after_the_verse_and_before_its_translation_notes() {
    for strategy in ["lvo", "bvo"] {
        let parts = run(strategy);
        let verse = at(&parts, "<span>Abraham one</span>");
        assert!(parts[verse + 1].starts_with("<p class=\"doc-note\">"), "{strategy}: the part after the verse is its notes: {parts:#?}");
        assert_eq!(parts[verse + 1], NOTE_1, "{strategy}");
        assert!(verse + 1 < at(&parts, "tn one"), "{strategy}");
        // the second verse has none, and its notes are not repeated under it
        let second = at(&parts, "<span>second</span>");
        assert!(!parts[second + 1].contains("doc-note"), "{strategy}: {}", parts[second + 1]);
        assert_eq!(parts.iter().filter(|p| p.contains("doc-note-caller")).count(), 1, "{strategy}");
        // Translation Words are looked for in the verse, not in its note: "copies" is in the note only
        assert!(!parts.iter().any(|p| p.contains("<h3>copies</h3>")), "{strategy}: no word entry for a word that only the note has");
    }
}
