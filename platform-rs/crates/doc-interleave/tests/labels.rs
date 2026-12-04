#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! "Chapter N" in the language of each section: a document of several languages writes each language's chapter heading with that language's label set; a language with
//! no set is English; an English-only run is as it always was. The label sets here are written by hand (`LabelSet` is plain data); the resolution of a language to a set is
//! `doc-l10n`'s and is tested there.

use std::collections::BTreeMap;

use doc_interleave::run_json;
use doc_l10n::{LabelSet, Step};
use serde_json::{json, Value};

fn set(language: &str, chapter: &str) -> LabelSet {
    LabelSet {
        group: "DOC".into(),
        requested: language.into(),
        language: language.into(),
        step: Step::Exact,
        version: "00000000".into(),
        messages: BTreeMap::from([("doc_chapter_label".to_string(), chapter.to_string())]),
        draft: false,
    }
}

fn tq(lang: &str, name: &str, code: &str) -> Value {
    json!({"lang_code": lang, "lang_name": name, "book_code": "jud", "resource_type_name": name, "resource_type": code,
           "chapters": [[1, {"verses": [["01", format!("<p>{lang} question</p>")]]}]]})
}

fn run(labels: Value) -> Vec<String> {
    let input = json!({
        "request": {"assembly_strategy_kind": "blo", "document_request_source": "ui", "resource_requests": [
            {"lang_code": "en", "resource_type": "tq", "book_code": "jud"}, {"lang_code": "qaa", "resource_type": "tq", "book_code": "jud"}]},
        "books": {"tq": [tq("en", "Translation Questions", "tq"), tq("qaa", "[qaa] Translation Questions", "tq")]},
        "labels": labels,
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{out}");
    out["parts"].as_array().unwrap().iter().map(|p| p["content"].as_str().unwrap().to_string()).collect()
}

#[test]
fn each_language_writes_its_chapter_heading_in_its_own_labels() {
    let parts = run(json!({"qaa": set("qaa", "[qaa] Capítulo {number}"), "en": LabelSet::english(doc_l10n::Group::Doc)}));
    assert!(parts.iter().any(|p| p.contains("Chapter 1")), "the English section is English: {parts:?}");
    assert!(parts.iter().any(|p| p.contains("[qaa] Capítulo 1")), "the other language's section has its own label: {parts:?}");
    assert!(!parts.iter().any(|p| p.contains("Chapter 1") && p.contains("qaa")), "no section mixes the two");
}

#[test]
fn without_labels_every_heading_is_english_as_it_always_was() {
    let with_none = run(json!({}));
    assert_eq!(with_none.iter().filter(|p| p.contains("Chapter 1")).count(), 2, "{with_none:?}");
    // an explicit English set is the same bytes as no set at all
    let with_english = run(json!({"en": LabelSet::english(doc_l10n::Group::Doc), "qaa": LabelSet::english(doc_l10n::Group::Doc)}));
    assert_eq!(with_none, with_english);
}

#[test]
fn a_language_with_no_set_is_english_even_when_another_has_one() {
    let parts = run(json!({"qaa": set("qaa", "[qaa] Capítulo {number}")}));
    assert!(parts.iter().any(|p| p.contains("Chapter 1")) && parts.iter().any(|p| p.contains("[qaa] Capítulo 1")), "{parts:?}");
}
