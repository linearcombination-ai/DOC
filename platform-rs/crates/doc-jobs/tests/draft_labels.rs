#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The approval switch (`DOC_L10N_APPROVAL`) on DOC's documents: with it on (`draft`) a document in nl, ne, es-419, fr, hi or id has its section names, title line, chapter
//! words and footer from the machine drafts, its key carries the `_l<8 hex>` of those words, and the findings say draft text was used; with it off (`required`, the default)
//! the same request is English with DOC's own key. English is the same either way. The stores here are built for each setting, so both are proved in one process.

use doc_jobs::pipeline::{footer_of, label_findings, label_sets, label_suffix, prepare_with, resource_name};
use doc_jobs::titles::{title_page_strings_with, TitleDto};
use doc_l10n::{shipped_store, Approval, Group, Labeler};
use serde_json::{json, Value};

fn on() -> Labeler {
    Labeler::with_store(shipped_store(Approval::Draft))
}

fn off() -> Labeler {
    Labeler::with_store(shipped_store(Approval::Required))
}

fn request(langs: &[&str]) -> Value {
    let rr: Vec<Value> = langs.iter().map(|l| json!({"lang_code": l, "resource_type": "tn", "book_code": "jud"})).collect();
    json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": rr})
}

fn english_key(raw: &Value) -> String {
    doc_request::request::request_key(&doc_request::request::validate(raw).unwrap())
}

const DRAFT_LANGS: [&str; 6] = ["nl", "ne", "es-419", "fr", "hi", "id"];

#[test]
fn with_the_switch_off_every_request_is_english_with_docs_own_key() {
    for lang in DRAFT_LANGS {
        let raw = request(&[lang]);
        assert_eq!(prepare_with(&off(), &raw).unwrap().key, english_key(&raw), "{lang}");
        let valid = doc_request::request::validate(&raw).unwrap();
        let sets = label_sets(&off(), &valid);
        assert_eq!(resource_name(&sets, lang, "tn"), "Translation Notes", "{lang}");
        assert!(!sets[lang].draft, "{lang}");
        // the finding that is there is the fallback one, as before the switch existed
        let findings = label_findings(&sets, &valid);
        assert!(findings.iter().all(|f| f["code"] == "labels_fell_back"), "{lang}: {findings:?}");
    }
}

#[test]
fn with_the_switch_on_a_dutch_document_uses_the_drafts_and_its_key_and_findings_say_so() {
    let raw = request(&["nl"]);
    let valid = doc_request::request::validate(&raw).unwrap();
    let sets = label_sets(&on(), &valid);
    let nl = &sets["nl"];
    assert!(nl.draft && nl.language == "nl" && !nl.fell_back());
    // section names, the title line, the footer: the drafts' words
    assert_eq!(resource_name(&sets, "nl", "tn"), "Vertaalnotities");
    assert_eq!(resource_name(&sets, "nl", "tn-condensed"), "Verkorte vertaalnotities");
    assert_eq!(nl.fmt("doc_chapter_label", &[("number", "3".into())]), "Hoofdstuk 3");
    let dto = TitleDto { lang_code: "nl".into(), lang_name: "Dutch".into(), localized_lang_name: "Nederlands".into(), resource_type_name: resource_name(&sets, "nl", "tn"), book_code: "jud".into() };
    let names = [("nl".to_string(), "jud".to_string(), "Judas".to_string())];
    let (line, _) = title_page_strings_with(&[dto], &names, &sets);
    assert_eq!(line, "Dutch (Nederlands): Vertaalnotities voor Judas");
    assert_eq!(footer_of(&sets, &valid).as_deref(), Some("Pagina \u{1} van \u{2}"));
    // the key: DOC's own key and the `_l<8 hex>` of the words written, which are not English's, so a draft never shares a cache entry with an approved or English document
    let key = prepare_with(&on(), &raw).unwrap().key;
    assert_eq!(key, format!("{}_l{}", english_key(&raw), nl.version));
    assert_eq!(label_suffix(&sets, &valid), format!("_l{}", nl.version));
    assert_eq!(nl.version.len(), 8);
    assert_ne!(key, prepare_with(&off(), &raw).unwrap().key, "the switch moves the key");
    // the findings: draft text was used (info); no fallback is claimed
    let findings = label_findings(&sets, &valid);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!((findings[0]["code"].as_str(), findings[0]["severity"].as_str(), findings[0]["lang"].as_str(), findings[0]["label_language"].as_str()), (Some("labels_used_draft"), Some("info"), Some("nl"), Some("nl")));
    assert!(findings[0]["message"].as_str().unwrap().contains("machine-drafted"));
}

#[test]
fn every_draft_language_has_its_own_words_and_its_own_key() {
    let mut keys = Vec::new();
    for lang in DRAFT_LANGS {
        let raw = request(&[lang]);
        let valid = doc_request::request::validate(&raw).unwrap();
        let sets = label_sets(&on(), &valid);
        assert!(sets[lang].draft && sets[lang].language == lang, "{lang}");
        assert_ne!(resource_name(&sets, lang, "tn"), "Translation Notes", "{lang}");
        let key = prepare_with(&on(), &raw).unwrap().key;
        assert!(key.starts_with(&english_key(&raw)) && key.contains("_l"), "{lang}: {key}");
        keys.push(key);
    }
    let mut unique = keys.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), keys.len(), "no two languages share a key (the language is part of the request key anyway; the words are too)");
    // two languages in one document: a suffix per distinct set, in request order
    let raw = request(&["nl", "en", "fr"]);
    let valid = doc_request::request::validate(&raw).unwrap();
    let sets = label_sets(&on(), &valid);
    assert_eq!(label_suffix(&sets, &valid), format!("_l{}_l{}", sets["nl"].version, sets["fr"].version));
    assert_eq!(label_findings(&sets, &valid).len(), 2, "one draft finding per draft language, none for English");
}

#[test]
fn english_and_languages_without_drafts_are_byte_identical_whatever_the_switch() {
    for langs in [&["en"][..], &["en-gb"], &["bg"], &["ja"], &["xx"], &["en", "qzz"]] {
        let raw = request(langs);
        let (a, b) = (prepare_with(&on(), &raw).unwrap(), prepare_with(&off(), &raw).unwrap());
        assert_eq!(a.key, english_key(&raw), "{langs:?}");
        assert_eq!(a.key, b.key, "{langs:?}");
        let valid = doc_request::request::validate(&raw).unwrap();
        let (sa, sb) = (label_sets(&on(), &valid), label_sets(&off(), &valid));
        assert_eq!(sa, sb, "{langs:?}: the same label sets");
        assert_eq!(label_findings(&sa, &valid), label_findings(&sb, &valid), "{langs:?}");
        assert_eq!(footer_of(&sa, &valid), footer_of(&sb, &valid));
    }
    // and a draft never reaches another group's approved text: STET's es-419 header is the approved one under both settings
    for lang in ["es-419", "fr", "id"] {
        let (a, b) = (on().resolve(Group::Stet, lang), off().resolve(Group::Stet, lang));
        assert_eq!((&a.messages, &a.language, a.step), (&b.messages, &b.language, b.step), "{lang}: STET's labels are approved text and unchanged by the switch");
        // only the notice for a language with no verse text (read outside the group) can be a draft: it marks the set and moves its version
        assert!(a.draft && !b.draft && a.version != b.version, "{lang}");
    }
}

#[test]
fn the_pdf_gets_a_lang_only_for_simplified_chinese() {
    use doc_jobs::pipeline::document_lang;
    let lang = |l: &Labeler, langs: &[&str]| {
        let valid = doc_request::request::validate(&request(langs)).unwrap();
        document_lang(&label_sets(l, &valid), &valid)
    };
    // Chinese labels (a draft) and a Chinese document with English labels (the switch off, or any switch: the content is Chinese)
    assert_eq!(lang(&on(), &["zh"]), Some("zh-Hans"));
    assert_eq!(lang(&off(), &["zh"]), Some("zh-Hans"));
    assert_eq!(lang(&on(), &["zh-CN"]), Some("zh-Hans"));
    // a heart language that reads the Chinese gateway's words has them only under the draft switch
    assert_eq!(lang(&on(), &["acn"]), Some("zh-Hans"));
    assert_eq!(lang(&off(), &["acn"]), None);
    // every other document: no lang, no change (the first requested language decides)
    for l in ["en", "fr", "nl", "bg", "ja", "ceb", "xx", "zh-Hant", "zh-TW"] {
        assert_eq!(lang(&on(), &[l]), None, "{l}");
        assert_eq!(lang(&off(), &[l]), None, "{l}");
    }
    assert_eq!(lang(&on(), &["fr", "zh"]), None, "the first language decides");
}
