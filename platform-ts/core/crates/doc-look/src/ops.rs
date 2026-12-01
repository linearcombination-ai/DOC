//! The JSON ops of this crate (called through doc-wasm): `look` returns the style table, `job_html` the HTML document of a request.

use crate::html::{html_document, Part, Shell};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct HtmlIn {
    /// `doc`, `proposed` or `pdf`
    #[serde(default = "proposed")]
    look: String,
    /// DOC's `assembly_layout_kind`
    #[serde(default = "one_column")]
    layout: String,
    #[serde(default)]
    book: String,
    #[serde(default)]
    title1: String,
    #[serde(default)]
    title2: String,
    /// What Python's `datetime.now().ctime()` gave; only the `doc` look prints it.
    #[serde(default)]
    timestring: String,
    parts: Vec<Value>,
}

fn proposed() -> String {
    "proposed".into()
}

fn one_column() -> String {
    "1c".into()
}

fn fail(kind: &str, message: impl std::fmt::Display) -> String {
    json!({"ok": false, "kind": kind, "error": message.to_string()}).to_string()
}

/// `look` (no input): `{"ok":true,"look":{..}}`, the style table of the proposed look (the shape of tests/golden/look.json).
pub fn look_json() -> String {
    format!(r#"{{"ok":true,"look":{}}}"#, crate::table::look_json())
}

/// `job_html`: `{look, layout, book, title1, title2, timestring, parts:[{content, use_section_visual_separator?}]}` to `{"ok":true,"html":".."}`.
/// A part without a string `content` is skipped, and a separator is asked for only by `true` (what the Python does).
pub fn html_json(input: &str) -> String {
    let parsed: HtmlIn = match serde_json::from_str(input) {
        Ok(i) => i,
        Err(e) => return fail("input", e),
    };
    if !["doc", "proposed", "pdf"].contains(&parsed.look.as_str()) {
        return fail("input", format!("unknown look {:?}", parsed.look));
    }
    let parts: Vec<Part> = parsed
        .parts
        .iter()
        .filter_map(|p| p.get("content").and_then(Value::as_str).map(|content| Part { content, separator: p.get("use_section_visual_separator") == Some(&Value::Bool(true)) }))
        .collect();
    let shell = Shell { look: &parsed.look, layout: &parsed.layout, book: &parsed.book, title1: &parsed.title1, title2: &parsed.title2, timestring: &parsed.timestring };
    json!({"ok": true, "html": html_document(&shell, &parts)}).to_string()
}
