#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The capital-case book name rule through the real core (captain, 2026-12-08): the source's `\h` is all capitals and `\toc1` is the same word in capital case, so the
//! title page, the running header (the parts' `book_name`), the book headings and the verse headings of notes and questions carry the `\toc1` spelling, exactly as written, and
//! one info record says so. When the rule does not fire there is no record and the name is `\h`, as written (no `1 Mamat`).

use std::collections::HashMap;
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{label_sets, RepoInfo};
use doc_l10n::Labeler;
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

const NOTE: &str = "# Note\n\nSee Jude 1:8.\n";

fn built(usfm: &str) -> (Value, Vec<Value>, String, String) {
    let lang = "qxr";
    let mut resources = vec![];
    let mut infos: Vec<RepoInfo> = vec![];
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    for (t, repo) in [
        ("ulb", MemRepo::new().with("51-JUD.usfm", usfm)),
        ("tn", MemRepo::new().with("jud/01/03.md", NOTE)),
        ("tq", MemRepo::new().with("jud/01/03.md", NOTE)),
    ] {
        let index = infos.len();
        resources.push(json!({"lang_code": lang, "resource_type": t, "book_code": "jud"}));
        infos.push(RepoInfo { index, url: format!("https://example.invalid/{lang}_{t}"), segment: format!("{lang}_{t}"), resource_type: t.into(), lang_name: "Test".into(), localized_lang_name: "Test".into(), direction: "ltr".into() });
        readers.insert(format!("{lang}_{t}"), Arc::new(repo));
    }
    let raw = json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": resources});
    let valid = doc_request::request::validate(&raw).unwrap();
    let labels = label_sets(&Labeler::shipped(), &valid);
    let out = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, true).expect("the core runs");
    (out.parts.clone(), out.findings.as_array().cloned().unwrap_or_default(), out.title1.clone(), out.title2.clone())
}

fn usfm(h: &str, toc1: &str, toc2: &str) -> String {
    format!("\\id JUD\n\\h {h}\n\\toc1 {toc1}\n\\toc2 {toc2}\n\\toc3 jud\n\\c 1\n\\p\n\\v 3 In the beginning was the word.\n")
}

fn records(findings: &[Value]) -> Vec<&Value> {
    findings.iter().filter(|f| f["code"] == "book_name_from_toc").collect()
}

#[test]
fn the_toc_spelling_is_the_name_everywhere_in_the_document_and_one_record_says_so() {
    let (parts, findings, t1, t2) = built(&usfm("YUDAH", "Yudah", "Yud."));
    let text = parts.to_string();
    // the body's book heading and the verse headings of notes and questions
    assert!(text.contains(">Yudah<") || text.contains("Yudah 1:3"), "{text}");
    assert!(text.contains("Yudah 1:3"), "the verse heading carries the chosen name: {text}");
    assert!(!text.contains("YUDAH"), "the all-capitals spelling is not shown anywhere: {text}");
    assert!(!text.contains("Yud."), "{text}");
    // the running header: the name each part carries
    let names: Vec<&str> = parts.as_array().unwrap().iter().filter_map(|p| p["book_name"].as_str()).collect();
    assert!(!names.is_empty() && names.iter().all(|n| *n == "Yudah"), "{names:?}");
    // the title page
    assert!(t1.contains("Yudah") || t2.contains("Yudah"), "{t1:?} {t2:?}");
    assert!(!t1.contains("YUDAH") && !t2.contains("YUDAH"), "{t1:?} {t2:?}");
    // exactly one info record, with the `\h` value, the shown value and the marker used
    let r = records(&findings);
    assert_eq!(r.len(), 1, "{findings:?}");
    assert_eq!((r[0]["severity"].as_str(), r[0]["h"].as_str(), r[0]["shown"].as_str(), r[0]["marker"].as_str()), (Some("info"), Some("YUDAH"), Some("Yudah"), Some("toc1")));
    assert_eq!((r[0]["lang"].as_str(), r[0]["resource"].as_str(), r[0]["book"].as_str(), r[0]["origin"].as_str()), (Some("qxr"), Some("ulb"), Some("jud"), Some("source")));
}

#[test]
fn toc2_is_used_when_toc1_is_a_different_title() {
    let (parts, findings, _, _) = built(&usfm("YUDAH", "The Letter of Yudah", "Yudah"));
    assert!(parts.to_string().contains("Yudah 1:3"));
    assert_eq!(records(&findings)[0]["marker"], "toc2");
}

#[test]
fn without_a_second_spelling_the_name_is_h_as_written_and_there_is_no_record() {
    let (parts, findings, _, _) = built(&usfm("IYUDAH", "IYUDAH", "IYUDAH"));
    let text = parts.to_string();
    assert!(text.contains("IYUDAH 1:3"), "{text}");
    assert!(!text.contains("1 Yudah") && !text.contains("1 Yudah"), "no normalisation: {text}");
    assert!(records(&findings).is_empty(), "{findings:?}");
    let (_, findings, _, _) = built(&usfm("Yudah", "YUDAH", ""));
    assert!(records(&findings).is_empty(), "{findings:?}");
}
