//! The tests whose body is more than "request, wait, check", written by hand. Everything else in the catalogue is generic.
use crate::api::Api;
use crate::catalogue::{Call, Entry};
use crate::checks;
use crate::runner::Outcome;
use serde_json::Value;

/// The two plain GET tests (`test_biel_helper.py`, `test_resource_lookup.py`): the status and, for the language list, that the answer is not empty.
pub async fn get_check(api: &Api, call: &Call) -> Result<(), String> {
    let (status, body) = api.get_json(&call.path).await?;
    if status != 200 {
        return Err(format!("GET {}: HTTP {status}", call.path));
    }
    if call.path == "/language_codes_and_names" {
        let empty = match &body {
            Value::Null => true,
            Value::Array(a) => a.is_empty(),
            Value::Object(o) => o.is_empty(),
            Value::String(s) => s.is_empty(),
            _ => false,
        };
        if empty {
            return Err("GET /language_codes_and_names: empty answer".into());
        }
    }
    Ok(())
}

/// `test_en_ulb_gal_es_419_ulb_gal_by_chapter_1c_by_chapter_check_blo_algo_used`: after the request the HTML must have the two phrases near each
/// other (350 characters), which only the language-then-book order over chapters produces.
async fn blo_algo_used(api: &Api, e: &Entry) -> Result<(), String> {
    let post = e.calls.iter().find(|c| c.op == "post").ok_or("catalogue entry without a request")?;
    let task = api.submit(&post.path, &post.json).await?;
    let key = api.wait(&task).await?;
    api.file_exists(&key, "html").await?;
    let html = api.file_text(&key, "html").await?;
    let body = checks::body_of(&html).ok_or("Body not found in HTML")?;
    if checks::is_within_distance(body, "So they glorified God because of me.", " no de hombres", 350) {
        Ok(())
    } else {
        Err("Two phrases should be near each other, within the specified distance, otherwise book then lang algo is not being used when it should be".into())
    }
}

pub async fn run(api: &Api, e: &Entry) -> Outcome {
    let name = e.id.rsplit("::").next().unwrap_or("");
    if name.ends_with("check_blo_algo_used") {
        return match blo_algo_used(api, e).await {
            Ok(()) => Outcome::Passed,
            Err(m) => Outcome::Failed(m),
        };
    }
    Outcome::Failed(format!("no native counterpart for this test (pytest recorded: {})", e.custom.as_deref().unwrap_or("")))
}
