#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The finding `name_fell_back_to_english` of a document (captain, 2026-12-08): a language other than English whose book name is the English one because no resource of the
//! language names the book and the shared names list (kitchen) has nothing for it raises one warning, carrying the language and the book, once however many resources ask for
//! the book. A name from the language's own USFM, from kitchen (`ur-deva`), or an English request raises none. Which name is shown is not changed.
//! Made-up languages (`qxr`) have no kitchen names; `fa` and `ur` are languages kitchen holds no Jude name for.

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

fn fallback(findings: &[Value]) -> Vec<&Value> {
    findings.iter().filter(|f| f["code"] == "name_fell_back_to_english").collect()
}

#[test]
fn a_language_with_no_name_anywhere_raises_the_finding_once() {
    // tn and tq of the same language and book: one finding, not two; the header name stays the English one
    let (p, findings) = built("qxr", "ltr", None);
    let f = fallback(&findings);
    assert_eq!(f.len(), 1, "{findings:?}");
    assert_eq!((f[0]["severity"].as_str(), f[0]["lang"].as_str(), f[0]["book"].as_str()), (Some("warning"), Some("qxr"), Some("jud")));
    assert!(f[0]["message"].as_str().is_some_and(|m| m.contains("English name is used")), "{}", f[0]);
    assert!(p.contains("\"book_name\":\"Jude\""), "the English name is still the one shown: {p}");
}

#[test]
fn a_name_from_the_languages_usfm_raises_nothing() {
    let (_, findings) = built("qxr", "ltr", Some("यहूदाह का खत"));
    assert!(fallback(&findings).is_empty(), "{findings:?}");
}

#[test]
fn a_name_from_kitchen_raises_nothing() {
    let (_, findings) = built("ur-deva", "ltr", None);
    assert!(fallback(&findings).is_empty(), "{findings:?}");
}

#[test]
fn english_raises_nothing() {
    let (_, findings) = built("en", "ltr", None);
    assert!(fallback(&findings).is_empty(), "{findings:?}");
}
