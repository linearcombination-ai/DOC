#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! DOC's documents choose their labels per language: the key says which labels were used (and is DOC's own when they are English), each language's resource names and title
//! line are in its own labels, the footer is the first language's, and a fallback is an info finding. The approved language is a fixture that exists only in tests.

#[path = "../../doc-l10n/tests/support/label_fixture.rs"]
mod label_fixture;

use doc_jobs::pipeline::{footer_of, label_findings, label_sets, label_suffix, prepare, prepare_with, resource_name};
use doc_jobs::titles::{title_page_strings, title_page_strings_with, TitleDto};
use doc_l10n::{Group, Labeler};
use label_fixture::*;
use serde_json::{json, Value};

fn request(langs: &[&str]) -> Value {
    let rr: Vec<Value> = langs.iter().map(|l| json!({"lang_code": l, "resource_type": "tn", "book_code": "jud"})).collect();
    json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": rr})
}

fn english_key(raw: &Value) -> String {
    doc_request::request::request_key(&doc_request::request::validate(raw).unwrap())
}

#[test]
fn english_and_unapproved_languages_have_docs_key_with_or_without_a_fixture_around() {
    let l = labeler();
    for langs in [&["en"][..], &["es-419"], &["fr", "en"], &["en", "es-419", "ceb"], &["qzz"]] {
        let raw = request(langs);
        assert_eq!(prepare(&raw).unwrap().key, english_key(&raw), "{langs:?}");
        assert_eq!(prepare_with(&l, &raw).unwrap().key, english_key(&raw), "{langs:?}: a fixture language elsewhere changes nothing");
    }
}

#[test]
fn the_key_has_a_part_per_distinct_approved_label_set_and_moves_with_an_approved_label() {
    let l = labeler();
    let v = |lang: &str| l.resolve(Group::Doc, lang).version;
    let one = request(&[COMPLETE]);
    assert_eq!(prepare_with(&l, &one).unwrap().key, format!("{}_l{}", english_key(&one), v(COMPLETE)));
    // several languages: the sets that are not English, once each, in request order
    let many = request(&["en", COMPLETE, GATEWAY_ONLY, "fr"]);
    assert_eq!(prepare_with(&l, &many).unwrap().key, format!("{}_l{}", english_key(&many), v(COMPLETE)), "the gateway's words are the same words");
    // an approved label of the DOC group changes the key; another group or an unused language does not
    let key = prepare_with(&l, &one).unwrap().key;
    assert_ne!(prepare_with(&labeler_with(&[(COMPLETE, "doc_chapter_label", "[qaa] Cap {number}")]), &one).unwrap().key, key);
    assert_ne!(prepare_with(&labeler_with(&[(COMPLETE, "common_list_separator", " / ")]), &one).unwrap().key, key);
    assert_eq!(prepare_with(&labeler_with(&[(COMPLETE, "passages_title", "[qaa] Other")]), &one).unwrap().key, key);
    assert_eq!(prepare_with(&labeler_with(&[(DOC_INCOMPLETE, "doc_chapter_label", "[qac] Other {number}")]), &one).unwrap().key, key);
    // an incomplete or stale set is English, so the key is DOC's
    for lang in [DOC_INCOMPLETE, DOC_STALE] {
        let raw = request(&[lang]);
        assert_eq!(prepare_with(&l, &raw).unwrap().key, english_key(&raw), "{lang}");
    }
    // the suffix is the same function the key uses
    let valid = doc_request::request::validate(&many).unwrap();
    assert_eq!(label_suffix(&label_sets(&l, &valid), &valid), format!("_l{}", v(COMPLETE)));
}

#[test]
fn each_language_has_its_resource_names_and_title_line_in_its_own_labels() {
    let l = labeler();
    let sets = l.resolve_all(Group::Doc, ["en", COMPLETE]);
    assert_eq!(resource_name(&sets, COMPLETE, "tn"), "[qaa] Translation Notes");
    assert_eq!(resource_name(&sets, COMPLETE, "tn-condensed"), "[qaa] Condensed Translation Notes");
    assert_eq!(resource_name(&sets, "en", "tn"), "Translation Notes");
    assert_eq!(resource_name(&sets, "fr", "tn"), "Translation Notes", "a language with no set is English");
    assert_eq!(resource_name(&sets, COMPLETE, "udb"), "udb", "a code with no name is its code, as before");
    let dto = |lang: &str, name: &str, own: &str, rt: &str| TitleDto { lang_code: lang.into(), lang_name: name.into(), localized_lang_name: own.into(), resource_type_name: rt.into(), book_code: "jud".into() };
    let dtos = [
        dto(COMPLETE, "Qaa", "Qaa own", &resource_name(&sets, COMPLETE, "tn")),
        dto(COMPLETE, "Qaa", "Qaa own", &resource_name(&sets, COMPLETE, "tn-condensed")),
        dto("en", "English", "English", &resource_name(&sets, "en", "tn")),
    ];
    let names = [(COMPLETE.to_string(), "jud".to_string(), "Judas".to_string()), ("en".to_string(), "jud".to_string(), "Jude".to_string())];
    let (one, two) = title_page_strings_with(&dtos, &names, &sets);
    assert_eq!(one, "[qaa] Qaa (Qaa own): [qaa] Translation Notes | [qaa] Condensed Translation Notes for Judas", "the frame, the list separator and the resource names are the language's");
    assert_eq!(two, "English (English): Translation Notes for Jude", "the second language is English: its own section, its own labels");
    // without sets the title is what it was
    let (a, b) = title_page_strings(&dtos, &names);
    assert_eq!((a.as_str(), b.as_str()), ("Qaa (Qaa own): [qaa] Translation Notes, [qaa] Condensed Translation Notes for Judas", "English (English): Translation Notes for Jude"));
    let (c, d) = title_page_strings_with(&dtos, &names, &Default::default());
    assert_eq!((c, d), (a, b));
}

#[test]
fn the_footer_is_the_first_languages_and_a_fallback_is_an_info_finding() {
    let l = labeler();
    let raw = request(&[COMPLETE, "en"]);
    let valid = doc_request::request::validate(&raw).unwrap();
    let sets = label_sets(&l, &valid);
    assert_eq!(footer_of(&sets, &valid).as_deref(), Some("[qaa] p. \u{1}/\u{2}"));
    assert!(label_findings(&sets, &valid).is_empty(), "an exact answer says nothing, and English needs no finding");
    // first language English, second approved: the document's footer is English; nothing else of the document is the second's by the footer
    let raw = request(&["en", COMPLETE]);
    let valid = doc_request::request::validate(&raw).unwrap();
    assert_eq!(footer_of(&label_sets(&l, &valid), &valid), None);
    // a gateway fallback and an English fallback: one finding per language, request order, naming language and step
    let raw = request(&[GATEWAY_ONLY, "es-419", "es-419", "en"]);
    let valid = doc_request::request::validate(&raw).unwrap();
    let findings = label_findings(&label_sets(&l, &valid), &valid);
    let brief: Vec<(&str, &str, &str)> = findings.iter().map(|f| (f["lang"].as_str().unwrap(), f["label_language"].as_str().unwrap(), f["step"].as_str().unwrap())).collect();
    assert_eq!(brief, [("qab", "qaa", "gateway"), ("es-419", "en", "english")]);
    assert!(findings.iter().all(|f| f["code"] == "labels_fell_back" && f["severity"] == "info"));
    // the shipped catalog: the English footer is not carried (the writer's default stands)
    let valid = doc_request::request::validate(&request(&["es-419"])).unwrap();
    assert_eq!(footer_of(&label_sets(&Labeler::shipped(), &valid), &valid), None);
}
