#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Translation Notes, Translation Notes Commentary and Translation Questions are one column in every layout and every strategy (captain, 2026-12-08: the stakeholders
//! rejected the two-column layout). The request fields `use_two_column_layout_for_tn_notes` / `..._tq_notes` are gone from the platform; a body that still carries them is
//! accepted and they change nothing. The parts carry no CSS columns and no two-column flag, whatever the request says, in `blo` as in `lbo` (where DOC's Python wrapped TQ
//! with the TN setting: defect D17, gone with the layout).

use doc_interleave::run_json;
use serde_json::{json, Value};

fn notes(lang: &str, name: &str, code: &str) -> Value {
    json!({"lang_code": lang, "lang_name": name, "book_code": "jud", "resource_type_name": name, "resource_type": code,
           "chapters": [[1, {"verses": [["01", format!("<p>{lang} {code} one</p>")], ["02", format!("<p>{lang} {code} two</p>")]]}]]})
}

fn parts(strategy: &str, extra: Value) -> Vec<Value> {
    let mut request = json!({"assembly_strategy_kind": strategy, "document_request_source": "ui", "resource_requests": [
        {"lang_code": "en", "resource_type": "tn", "book_code": "jud"},
        {"lang_code": "en", "resource_type": "tn-condensed", "book_code": "jud"},
        {"lang_code": "en", "resource_type": "tq", "book_code": "jud"}]});
    for (k, v) in extra.as_object().unwrap() {
        request[k] = v.clone();
    }
    let input = json!({
        "request": request,
        "books": {"tn": [notes("en", "Translation Notes", "tn")], "tnc": [notes("en", "Translation Notes Commentary", "tn-condensed")], "tq": [notes("en", "Translation Questions", "tq")]},
    });
    let out: Value = serde_json::from_str(&run_json(&input.to_string())).unwrap();
    assert_eq!(out["ok"], json!(true), "{strategy}: {out}");
    out["parts"].as_array().unwrap().clone()
}

#[test]
fn tn_tnc_and_tq_are_one_column_whatever_the_request_still_says() {
    for strategy in ["lbo", "blo"] {
        for extra in [
            json!({}),
            json!({"use_two_column_layout_for_tn_notes": true}),
            json!({"use_two_column_layout_for_tq_notes": true}),
            json!({"use_two_column_layout_for_tn_notes": true, "use_two_column_layout_for_tq_notes": true}),
        ] {
            let p = parts(strategy, extra.clone());
            let notes: Vec<&Value> = p.iter().filter(|p| p["content"].as_str().unwrap().contains(" one</p>")).collect();
            assert_eq!(notes.len(), 3, "{strategy} {extra}: one notes div each for TN, TNC and TQ: {p:?}");
            for part in &p {
                let content = part["content"].as_str().unwrap();
                assert!(!content.contains("column-count"), "{strategy} {extra}: a part writes CSS columns: {content}");
                assert!(part.get("contained_in_two_column_section").is_none(), "{strategy} {extra}: a part carries the two-column flag: {part}");
            }
            for part in notes {
                assert!(part["content"].as_str().unwrap().starts_with("<div>"), "{strategy} {extra}: {part}");
            }
        }
    }
}

#[test]
fn what_the_request_says_about_columns_changes_no_byte_of_the_parts() {
    for strategy in ["lbo", "blo"] {
        let plain = parts(strategy, json!({}));
        let asked = parts(strategy, json!({"use_two_column_layout_for_tn_notes": true, "use_two_column_layout_for_tq_notes": true}));
        assert_eq!(plain, asked, "{strategy}");
    }
}
