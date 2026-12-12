//! The summary of a document's findings file, for the pages of STET and Passages (one function for both services, as `api::languages_without_bible`).
//!
//! DOC's findings file has a record per defect of the source text (one per resource, book and code, with a count and three samples) and a handful of others. STET and
//! Passages write a record **per occurrence** of what they could not do: a verse that is not in the book, a passage with no text, a row of the Word file that could not be
//! read. A real file can hold hundreds of them, and a page that listed them would say "412 notes" and nothing else. The page therefore reads this summary, not the file:
//! **one entry per code, severity and language** (and book, resource and repository when the record names them) with how many times it happened and up to
//! [`MAX_EXAMPLES`] places (`Luke 3:16`, `table 1, row 7`), in the shape the file already has, so the page reads both with one reader. The file itself is untouched.
//!
//! * A record of the source text (`origin: "source"`, already one per book and code) goes through as it is.
//! * A code that happened once goes through as it is (its own text says all there is).
//! * A code that happened more than once becomes its first record plus `count` and `examples`; the first record's text stays as the technical detail.
//!
//! Passages is summarised by code and language, not by passage: the key has no passage in it, only the examples name some.

use std::path::Path;

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Map, Value};

/// How many places one summarised entry names.
pub const MAX_EXAMPLES: usize = 10;

/// The longest findings file read (the file is never larger in practice; this keeps a broken file from filling the service's memory).
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// A key of a document: what the services make (`en_es-419_stet_<hash>`, with the flag and label suffixes). Nothing that could leave the output directory.
pub fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 200 && !key.contains("..") && key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn text<'a>(entry: &'a Map<String, Value>, field: &str) -> &'a str {
    entry.get(field).and_then(Value::as_str).unwrap_or("")
}

/// Where an occurrence happened: Passages writes `reference`, STET `location` (the cell's reference or the row of the Word file).
fn place(entry: &Map<String, Value>) -> Option<&str> {
    ["reference", "location"].into_iter().map(|f| text(entry, f)).find(|p| !p.trim().is_empty())
}

/// The summary of a list of findings (see the module). Not a list, or an entry that is not an object, is skipped; the order is the order of the first occurrence.
pub fn summarize(findings: &Value) -> Vec<Value> {
    let Some(list) = findings.as_array() else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    // the position in `out` of each key, and the places seen so far for an entry
    let mut seen: Vec<(String, usize)> = Vec::new();
    for entry in list {
        let Some(map) = entry.as_object() else { continue };
        if text(map, "code").is_empty() {
            continue;
        }
        // a record of the source text is already one per book and code; one that carries its own count is already a summary
        if text(map, "origin") == "source" || map.contains_key("count") {
            out.push(entry.clone());
            continue;
        }
        let key = ["code", "severity", "lang", "book", "resource", "repo"].map(|f| text(map, f)).join("\u{1f}");
        match seen.iter().find(|(k, _)| *k == key).map(|(_, at)| *at) {
            None => {
                seen.push((key, out.len()));
                out.push(entry.clone());
            }
            Some(at) => {
                let Some(first) = out[at].as_object_mut() else { continue };
                // the first occurrence becomes a summary: its place is the first example
                if !first.contains_key("count") {
                    let first_place = place(first).map(str::to_string);
                    first.insert("count".into(), json!(1));
                    first.insert("examples".into(), json!(first_place.into_iter().collect::<Vec<_>>()));
                }
                let count = first.get("count").and_then(Value::as_u64).unwrap_or(1) + 1;
                first.insert("count".into(), json!(count));
                if let (Some(p), Some(Value::Array(examples))) = (place(map), first.get_mut("examples")) {
                    let known = examples.iter().any(|e| e.as_str() == Some(p));
                    if !known && examples.len() < MAX_EXAMPLES {
                        examples.push(json!(p));
                    }
                }
            }
        }
    }
    out
}

/// `GET /stet/findings/{key}` and `GET /passages/findings/{key}`: the summary of `<output>/<key>.findings.json` (a JSON list like the file's), `404` when there is no file
/// (the setting `DOC_FINDINGS` is off, the document is gone, the key is not one of ours), so the page shows nothing. Not in the OpenAPI documents (a plain list, like the
/// language lists the page reads once).
pub async fn findings_summary(output_dir: &Path, key: &str) -> Response {
    let gone = || (StatusCode::NOT_FOUND, Json(json!({"detail": "no findings for this document", "code": "findings_not_found", "retryable": false}))).into_response();
    if !valid_key(key) {
        return gone();
    }
    let path = crate::output::Dirs::new(output_dir.to_path_buf()).findings_path(key);
    match tokio::fs::metadata(&path).await {
        Ok(m) if m.is_file() && m.len() <= MAX_FILE_BYTES => {}
        _ => return gone(),
    }
    let Ok(bytes) = tokio::fs::read(&path).await else { return gone() };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        tracing::warn!(key = %key, "the findings file is not JSON");
        return gone();
    };
    let mut r = Json(Value::Array(summarize(&value))).into_response();
    // the file is rewritten when an email step adds its finding: the page always asks again
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verse_missing(verse: u32) -> Value {
        json!({"code": "verse_missing", "severity": "warning", "message": format!("source: Luke 3:{verse} is not in the book; the text is empty"), "lang": "gu", "location": format!("Luke 3:{verse}")})
    }

    #[test]
    fn many_occurrences_of_one_code_and_language_are_one_entry_with_a_count_and_ten_places() {
        let list: Vec<Value> = (1..=40).map(verse_missing).collect();
        let s = summarize(&Value::Array(list));
        assert_eq!(s.len(), 1, "{s:?}");
        assert_eq!(s[0]["code"], "verse_missing");
        assert_eq!(s[0]["count"], 40);
        let examples: Vec<&str> = s[0]["examples"].as_array().unwrap().iter().map(|e| e.as_str().unwrap()).collect();
        assert_eq!(examples.len(), MAX_EXAMPLES);
        assert_eq!(examples[0], "Luke 3:1", "the first occurrence's place is the first example");
        assert_eq!(examples[9], "Luke 3:10");
        assert!(s[0]["message"].as_str().unwrap().contains("Luke 3:1 "), "the first record's text stays as the technical detail");
    }

    #[test]
    fn the_language_the_severity_and_the_code_keep_entries_apart() {
        let mut other_lang = verse_missing(1);
        other_lang["lang"] = json!("en");
        let mut other_code = verse_missing(1);
        other_code["code"] = json!("verse_inside_bridge");
        let mut other_severity = verse_missing(1);
        other_severity["severity"] = json!("info");
        let s = summarize(&json!([verse_missing(1), other_lang, other_code, other_severity, verse_missing(2)]));
        assert_eq!(s.len(), 4);
        assert_eq!(s[0]["count"], 2);
        assert!(s[1].get("count").is_none() && s[2].get("count").is_none() && s[3].get("count").is_none(), "a code that happened once goes through as it is: {s:?}");
    }

    #[test]
    fn passages_are_summarised_by_code_and_language_not_by_passage() {
        let one = |reference: &str, lang: &str| json!({"code": "verse_not_found", "severity": "warning", "message": format!("verse(s) 99 are not in {lang}'s text of luk"), "lang": lang, "reference": reference});
        let s = summarize(&json!([one("Luke 1:99", "gu"), one("Luke 2:99", "gu"), one("Luke 3:99", "gu"), one("Luke 1:99", "en")]));
        assert_eq!(s.len(), 2);
        assert_eq!((s[0]["lang"].as_str(), s[0]["count"].as_u64(), s[0]["examples"].as_array().unwrap().len()), (Some("gu"), Some(3), 3));
        assert!(s[1].get("count").is_none(), "{s:?}");
    }

    #[test]
    fn a_label_that_is_not_a_plain_number_is_one_entry_per_language_with_its_places() {
        let one = |reference: &str, label: &str, lang: &str| json!({"code": "verse_label_not_plain", "severity": "info", "message": format!("In the {lang} text the verse number {label} is printed as the source writes it"), "lang": lang, "reference": reference});
        let s = summarize(&json!([one("John 6:4", "4a", "en"), one("John 6:4", "4b", "en"), one("John 7:7", "7The", "en"), one("Juan 7:7", "7El", "es-419")]));
        assert_eq!(s.len(), 2, "{s:?}");
        assert_eq!((s[0]["code"].as_str(), s[0]["severity"].as_str(), s[0]["count"].as_u64()), (Some("verse_label_not_plain"), Some("info"), Some(3)));
        assert_eq!(s[0]["examples"], json!(["John 6:4", "John 7:7"]), "the same place is named once");
        assert!(s[1].get("count").is_none(), "a label that happened once goes through as it is: {s:?}");
    }

    #[test]
    fn a_repeat_with_no_place_has_a_count_and_no_examples_and_the_same_place_is_named_once() {
        let bare = json!({"code": "email_in_doubt", "severity": "warning", "message": "m"});
        let s = summarize(&json!([bare, bare, bare]));
        assert_eq!((s[0]["count"].as_u64(), s[0]["examples"].as_array().unwrap().len()), (Some(3), 0));
        let s = summarize(&json!([verse_missing(1), verse_missing(1)]));
        assert_eq!(s[0]["examples"], json!(["Luke 3:1"]));
    }

    #[test]
    fn records_of_the_source_text_and_records_with_a_count_go_through_untouched() {
        let glued = json!({"code": "verse-number-glued", "severity": "warning", "origin": "source", "count": 2, "samples": [{"chapter": 1, "verse": 2}], "book": "jud"});
        let counted = json!({"code": "english_book_name_in_source", "severity": "warning", "count": 4, "samples": [{"chapter": 1}], "lang": "id"});
        let s = summarize(&json!([glued, glued, counted, counted]));
        assert_eq!(s.len(), 4, "a record that is already a summary is not merged: {s:?}");
        assert_eq!(s[0], glued);
    }

    #[test]
    fn a_file_that_is_not_a_list_and_entries_that_are_not_findings_give_nothing() {
        assert!(summarize(&json!({"code": "x"})).is_empty());
        assert_eq!(summarize(&json!([1, "x", null, {"severity": "info"}, {"code": "a_b", "severity": "info", "message": "m"}])).len(), 1);
    }

    #[test]
    fn only_a_plain_key_can_name_a_file() {
        for ok in ["en_es-419_stet_0123456789abcdef", "gu_passages_ab.c", "k"] {
            assert!(valid_key(ok), "{ok}");
        }
        for bad in ["", "../x", "a/b", "a\\b", "a..b", "a b", "a%2f", &"k".repeat(201)] {
            assert!(!valid_key(bad), "{bad}");
        }
    }
}
