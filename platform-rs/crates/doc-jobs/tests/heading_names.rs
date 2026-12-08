#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The verse heading of a notes (tn) or questions (tq) verse (`Jude 1:3`) shows the heading language's own book name: the language's own USFM name first, the
//! shared names list (kitchen) as the fallback, English when neither has one. English, and a language with no name, stay as built. Headings only: the notes' text
//! and links are the resource's, as written; the English book names left in a non-English source text are the finding `english_book_name_in_source`. Made-up languages (`qxr`, `qxn`) carry the "own USFM name" cases; `ur-deva` (Devanagari Urdu) is the kitchen case, `fa` and `ur`
//! (Arabic script, no name source) the English one.

use std::collections::HashMap;
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{label_sets, RepoInfo};
use doc_l10n::Labeler;
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

const NOTE: &str = "# Note\n\nSee Jude 1:8 and [Rom 12:18](../../rom/12/17.md).\n";

fn usfm(name: &str) -> String {
    format!("\\id JUD\n\\h {name}\n\\toc1 {name}\n\\toc2 {name}\n\\mt {name}\n\\c 1\n\\p\n\\v 3 In the beginning was the word.\n")
}

/// The whole document's parts as one string, for a request of `tn` and `tq` of `lang` (and its `ulb` named `usfm_name` when given).
fn parts(lang: &str, direction: &str, usfm_name: Option<&str>) -> String {
    built(lang, direction, usfm_name).0
}

/// The parts (one string) and the findings of the same document.
fn built(lang: &str, direction: &str, usfm_name: Option<&str>) -> (String, Vec<Value>) {
    let mut resources = vec![];
    let mut infos: Vec<RepoInfo> = vec![];
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    let mut add = |t: &str, repo: MemRepo, resources: &mut Vec<Value>, infos: &mut Vec<RepoInfo>| {
        let index = infos.len();
        resources.push(json!({"lang_code": lang, "resource_type": t, "book_code": "jud"}));
        infos.push(RepoInfo { index, url: format!("https://example.invalid/{lang}_{t}"), segment: format!("{lang}_{t}"), resource_type: t.into(), lang_name: "Test".into(), localized_lang_name: "Test".into(), direction: direction.into() });
        readers.insert(format!("{lang}_{t}"), Arc::new(repo));
    };
    if let Some(n) = usfm_name {
        add("ulb", MemRepo::new().with("51-JUD.usfm", &usfm(n)), &mut resources, &mut infos);
    }
    add("tn", MemRepo::new().with("jud/01/03.md", NOTE), &mut resources, &mut infos);
    add("tq", MemRepo::new().with("jud/01/03.md", NOTE), &mut resources, &mut infos);
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": resources});
    let valid = doc_request::request::validate(&raw).unwrap();
    let labels = label_sets(&Labeler::shipped(), &valid);
    let out = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, true).expect("the core runs");
    (out.parts.to_string(), out.findings.as_array().cloned().unwrap_or_default())
}

fn english_name_findings(findings: &[Value]) -> Vec<&Value> {
    findings.iter().filter(|f| f["code"] == "english_book_name_in_source").collect()
}

/// Every `Name 1:3` heading of the notes and the questions: the h2 and h4 headings of the parts (the look turns the notes' h4 into an `h2.tn-verse-ref`) whose text ends in `1:3`.
fn h4s(parts: &str) -> Vec<String> {
    let mut out = Vec::new();
    for tag in ["<h2", "<h4"] {
        for s in parts.split(tag).skip(1) {
            let Some((open, rest)) = s.split_once('>') else { continue };
            if open.contains('<') {
                continue;
            }
            if let Some((text, _)) = rest.split_once("</h") {
                if text.ends_with(" 1:3") && !text.contains('<') {
                    out.push(text.to_string());
                }
            }
        }
    }
    out
}

#[test]
fn the_languages_own_usfm_name_is_the_heading_of_tn_and_tq() {
    let p = parts("qxr", "ltr", Some("यहूदाह का खत"));
    let h = h4s(&p);
    assert!(h.len() >= 2, "a tn and a tq heading: {h:?} in {p}");
    assert!(h.iter().all(|x| x == "यहूदाह का खत 1:3"), "{h:?}");
    // the references in the text are the resource's, as written: the heading is the only place the name is the language's
    assert!(p.contains("Jude 1:8"), "the reference to Jude is as written");
    assert!(!p.contains("यहूदाह का खत 1:8"));
    assert!(p.contains("Rom 12:18"), "link text untouched");
}

#[test]
fn a_right_to_left_heading_language_fences_a_name_that_ends_left_to_right_only() {
    let ends_latin = parts("qxr", "rtl", Some("یہوداہ Jude"));
    assert!(h4s(&ends_latin).iter().all(|x| x == "یہوداہ jude\u{200F} 1:3"), "{:?}", h4s(&ends_latin));
    let ends_rtl = parts("qxr", "rtl", Some("یہوداہ"));
    assert!(h4s(&ends_rtl).iter().all(|x| x == "یہوداہ 1:3"), "{:?}", h4s(&ends_rtl));
    // a left-to-right language is never fenced
    let ltr = parts("qxn", "ltr", Some("Judas"));
    assert!(h4s(&ltr).iter().all(|x| x.to_lowercase() == "judas 1:3"), "{:?}", h4s(&ltr));
}

#[test]
fn ur_deva_without_scripture_takes_the_shared_names_list() {
    let expect = doc_model::names::NameProvider::national_name(&doc_canon::KitchenCanon::new(), "ur-deva", doc_model::model::BookCode::parse("jud").unwrap()).expect("kitchen holds ur-deva");
    assert!(!expect.is_fallback && !expect.text.is_empty());
    let p = parts("ur-deva", "ltr", None);
    let h = h4s(&p);
    assert!(h.len() >= 2, "{h:?}");
    assert!(h.iter().all(|x| *x == format!("{} 1:3", expect.text)), "{h:?} vs {:?}", expect.text);
    assert_ne!(expect.text, "Jude");
}

#[test]
fn english_and_a_language_with_no_name_source_stay_english() {
    for (lang, dir) in [("en", "ltr"), ("fa", "rtl"), ("ur", "rtl"), ("qxr", "ltr")] {
        let h = h4s(&parts(lang, dir, None));
        assert!(h.len() >= 2, "{lang}: {h:?}");
        assert!(h.iter().all(|x| x == "Jude 1:3"), "{lang}: {h:?}");
    }
}

fn kitchen(lang: &str, book: &str) -> String {
    let p = doc_model::names::NameProvider::national_name(&doc_canon::KitchenCanon::new(), lang, doc_model::model::BookCode::parse(book).unwrap()).expect("kitchen holds the language");
    assert!(!p.is_fallback && !p.text.is_empty());
    p.text
}

#[test]
fn ur_deva_text_is_left_as_written_the_heading_is_localized_and_the_findings_say_where_english_names_are() {
    let (jude, rom) = (kitchen("ur-deva", "jud"), kitchen("ur-deva", "rom"));
    assert_ne!((jude.as_str(), rom.as_str()), ("Jude", "Romans"));
    let (p, findings) = built("ur-deva", "ltr", None);
    // `See Jude 1:8 and [Rom 12:18](../../rom/12/17.md).` in tn and in tq: as the resource wrote it
    assert!(p.contains("Jude 1:8"), "the reference stays");
    assert!(p.contains(">Rom 12:18<"), "the link text stays");
    assert!(!p.contains(&format!("{jude} 1:8")) && !p.contains(&format!("{rom} 12:18")), "no name was put into the text");
    assert!(p.contains("../../rom/12/17.md") || p.contains("rom/12/17"), "link target kept");
    // the heading, which DOC generates, is the language's
    assert!(h4s(&p).iter().all(|x| *x == format!("{jude} 1:3")));
    // the findings: one per (language, resource type, book)
    let f = english_name_findings(&findings);
    assert_eq!(f.len(), 2, "tn and tq: {f:?}");
    for (v, resource) in f.iter().zip(["tn", "tq"]) {
        assert_eq!(v["severity"], "info");
        assert_eq!((v["lang"].as_str(), v["resource"].as_str(), v["book"].as_str(), v["count"].as_u64()), (Some("ur-deva"), Some(resource), Some("jud"), Some(2)));
        assert_eq!(v["samples"], json!(["Jude 1:8", "Rom 12:18"]));
        let message = v["message"].as_str().unwrap();
        assert_eq!(v["detail"].as_str().unwrap(), message);
        assert!(message.contains("2 reference(s)") && message.contains("ur-deva") && message.contains("Jude 1:8, Rom 12:18"), "{message}");
    }
}

#[test]
fn a_language_with_its_own_usfm_name_for_one_book_is_reported_for_that_book_only() {
    let (p, findings) = built("qxr", "ltr", Some("यहूदाह का खत"));
    assert!(p.contains("Jude 1:8") && !p.contains("यहूदाह का खत 1:8"), "text as written");
    assert!(p.contains("Rom 12:18"));
    // the language names Jude (own USFM name) and, from kitchen, nothing else: the reference to Romans has no name to read otherwise
    let f = english_name_findings(&findings);
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f.iter().all(|v| v["samples"] == json!(["Jude 1:8"]) && v["count"] == 1), "{f:?}");
}

#[test]
fn english_and_a_language_with_no_name_have_the_text_and_no_finding() {
    for (lang, dir) in [("en", "ltr"), ("fa", "rtl"), ("ur", "rtl"), ("qxn", "ltr")] {
        let (p, findings) = built(lang, dir, None);
        assert!(p.contains("Jude 1:8"), "{lang}: reference stays as written");
        assert!(p.contains("Rom 12:18"), "{lang}: link text stays as written");
        assert!(english_name_findings(&findings).is_empty(), "{lang}: {findings:?}");
    }
}

#[test]
fn a_right_to_left_name_ending_in_latin_letters_still_fences_the_heading_and_leaves_the_text() {
    let (p, findings) = built("qxr", "rtl", Some("یہوداہ Jude"));
    assert!(p.contains("Jude 1:8"), "the text is as written, with no name or fence put into it: {p}");
    assert!(!p.contains("یہوداہ jude\u{200F} 1:8"));
    assert!(p.contains("یہوداہ jude\u{200F} 1:3"), "the heading keeps its fence");
    assert_eq!(english_name_findings(&findings).len(), 2);
}
