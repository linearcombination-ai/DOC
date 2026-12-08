#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Translation Notes, Translation Notes Commentary and Translation Questions are one column in every layout and every strategy (captain, 2026-12-08: the stakeholders
//! rejected the two-column layout). The parts carry no CSS columns and no two-column flag, in `blo` as in `lbo`.

use doc_interleave::run_json;
use serde_json::{json, Value};

fn notes(lang: &str, name: &str, code: &str) -> Value {
    json!({"lang_code": lang, "lang_name": name, "book_code": "jud", "resource_type_name": name, "resource_type": code,
           "chapters": [[1, {"verses": [["01", format!("<p>{lang} {code} one</p>")], ["02", format!("<p>{lang} {code} two</p>")]]}]]})
}

fn parts(strategy: &str) -> Vec<Value> {
    let request = json!({"assembly_strategy_kind": strategy, "document_request_source": "ui", "resource_requests": [
        {"lang_code": "en", "resource_type": "tn", "book_code": "jud"},
        {"lang_code": "en", "resource_type": "tn-condensed", "book_code": "jud"},
        {"lang_code": "en", "resource_type": "tq", "book_code": "jud"}]});
    let input = json!({
        "request": request,
        "books": {"tn": [notes("en", "Translation Notes", "tn")], "tnc": [notes("en", "Translation Notes Commentary", "tn-condensed")], "tq": [notes("en", "Translation Questions", "tq")]},
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{strategy}: {out}");
    out["parts"].as_array().unwrap().clone()
}

#[test]
fn tn_tnc_and_tq_are_one_column() {
    for strategy in ["lbo", "blo"] {
        let p = parts(strategy);
        let notes: Vec<&Value> = p.iter().filter(|p| p["content"].as_str().unwrap().contains(" one</p>")).collect();
        assert_eq!(notes.len(), 3, "{strategy}: one notes div each for TN, TNC and TQ: {p:?}");
        for part in &p {
            let content = part["content"].as_str().unwrap();
            assert!(!content.contains("column-count"), "{strategy}: a part writes CSS columns: {content}");
            assert!(part.get("contained_in_two_column_section").is_none(), "{strategy}: a part carries a two-column flag: {part}");
        }
        for part in notes {
            assert!(part["content"].as_str().unwrap().starts_with("<div>"), "{strategy}: {part}");
        }
    }
}
