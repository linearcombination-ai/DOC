#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The notice for a language with no verse text in a DOC document: a language asked for scripture whose verses are all empty (no resource, no book, no text) is named once;
//! a language with text in any verse is not; the notice is one quiet paragraph right after the first part, the same part for the docx and the PDF; a document with text
//! in every language has no notice, and the parts are exactly what they were.

use doc_jobs::pipeline::{empty_verse_languages, insert_verse_notices, label_sets, prepare, verse_notice_findings, verse_notices, RepoInfo};
use doc_l10n::Labeler;
use serde_json::{json, Value};

fn request(rr: &[(&str, &str)]) -> Value {
    let rr: Vec<Value> = rr.iter().map(|(l, t)| json!({"lang_code": l, "resource_type": t, "book_code": "jud"})).collect();
    json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": rr})
}

fn book(lang: &str, verses: &[&str]) -> Value {
    let vs: Vec<Value> = verses.iter().enumerate().map(|(i, v)| json!([(i + 1).to_string(), v])).collect();
    json!({"lang_code": lang, "chapters": [[1, {"content": "", "verses": vs}]]})
}

fn info(index: usize, name: &str) -> RepoInfo {
    RepoInfo { index, url: String::new(), segment: String::new(), resource_type: "ulb".into(), lang_name: name.into(), localized_lang_name: String::new(), direction: "ltr".into() }
}

#[test]
fn a_language_with_no_verse_text_in_any_book_is_named_once_with_its_catalog_name() {
    let p = prepare(&request(&[("gu", "ulb"), ("en", "ulb"), ("gu", "tn")])).unwrap();
    let infos = [info(0, "Gujarati"), info(1, "English")];
    // gu: only markup and blanks; en: a verse
    let books = [book("gu", &["<span class=\"verse\"> </span>", "<b></b>&nbsp;"]), book("en", &["<span>In the beginning</span>"])];
    assert_eq!(empty_verse_languages(&p.valid.resources, &infos, &books), vec![("gu".to_string(), "Gujarati".to_string())]);
    // the same language with a verse in one of its books is not named
    let books = [book("gu", &[" "]), book("gu", &["<span>ગુ</span>"]), book("en", &["x"])];
    assert!(empty_verse_languages(&p.valid.resources, &infos, &books).is_empty());
    // a language with no book at all (no resource found for it) is named, by its code when the catalog gave no name
    let books = [book("en", &["x"])];
    assert_eq!(empty_verse_languages(&p.valid.resources, &[info(1, "English")], &books), vec![("gu".to_string(), String::new())]);
    // a request with no scripture names no language
    let tn = prepare(&request(&[("gu", "tn")])).unwrap();
    assert!(empty_verse_languages(&tn.valid.resources, &[], &[]).is_empty());
}

#[test]
fn the_notice_is_one_quiet_paragraph_after_the_first_part_and_says_the_language() {
    let p = prepare(&request(&[("gu", "ulb"), ("en", "ulb")])).unwrap();
    let labels = label_sets(&Labeler::shipped(), &p.valid);
    let empty = vec![("gu".to_string(), "Gujarati".to_string()), ("en".to_string(), String::new())];
    let notices = verse_notices(&labels, &p.valid, &empty);
    assert_eq!(notices, ["No Bible text is available for Gujarati (gu) in the source catalog, so its verse cells are empty.", "No Bible text is available for en in the source catalog, so its verse cells are empty."]);
    let mut parts = json!([{"content": "<h1 class=\"resource-title\">T</h1>", "book_name": "Jude"}, {"content": "<p class=\"ulb-text\">a</p>"}]);
    let before = parts.clone();
    insert_verse_notices(&mut parts, &notices);
    let list = parts.as_array().unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(list[0], before[0]);
    assert_eq!(list[2], before[1]);
    assert_eq!(list[1]["content"], "<p class=\"verse-notice\">No Bible text is available for Gujarati (gu) in the source catalog, so its verse cells are empty.</p><p class=\"verse-notice\">No Bible text is available for en in the source catalog, so its verse cells are empty.</p>");
    assert!(list[1].get("book_name").is_none(), "the notice keeps the book of the part before it");
    // text that is HTML is escaped
    let mut parts = json!([{"content": "x"}]);
    insert_verse_notices(&mut parts, &["a <b> & c".to_string()]);
    assert_eq!(parts[1]["content"], "<p class=\"verse-notice\">a &lt;b&gt; &amp; c</p>");
    // no language, no change at all; an empty document gets the notice as its only part
    let mut same = before.clone();
    insert_verse_notices(&mut same, &[]);
    assert_eq!(same, before);
    let mut none = json!([]);
    insert_verse_notices(&mut none, &["n".to_string()]);
    assert_eq!(none.as_array().unwrap().len(), 1);
    // the findings file names each language
    let f = verse_notice_findings(&empty);
    assert_eq!(f.len(), 2);
    assert_eq!((f[0]["code"].as_str(), f[0]["severity"].as_str(), f[0]["lang"].as_str()), (Some("no_verse_text_notice"), Some("info"), Some("gu")));
    assert!(f[0]["message"].as_str().unwrap().starts_with("No Bible text is available for gu in the source catalog;"));
}
