//! The wasm op `job_docx`: JSON in, bytes out.
//!
//! Input `{"book","title1","title2","parts":[{"content":".."},..]}` (a part without a string `content` is skipped, as the Python does).
//! Output, success: a 4-byte big-endian length N, N bytes of JSON metadata `{"ok":true,"warnings":[..],"paragraphs":..,"sections":..,"header_parts":..,
//! "links_external":..,"links_internal":..}`, then the .docx. Output, failure: the JSON text `{"ok":false,"kind":"input"|"render","error":".."}` (it starts with
//! `{`, a success starts with a zero byte).

use crate::error::DocxError;
use crate::{build_docx, Job};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct In {
    #[serde(default)]
    book: String,
    #[serde(default)]
    title1: String,
    #[serde(default)]
    title2: String,
    parts: Vec<Value>,
}

fn failure(e: &DocxError) -> Vec<u8> {
    json!({"ok": false, "kind": e.kind_name(), "error": e.message}).to_string().into_bytes()
}

pub fn docx_bytes(input: &str) -> Vec<u8> {
    let parsed: In = match serde_json::from_str(input) {
        Ok(i) => i,
        Err(e) => return failure(&DocxError::input(e)),
    };
    let contents: Vec<&str> = parsed.parts.iter().filter_map(|p| p.get("content").and_then(Value::as_str)).collect();
    let job = Job { book: &parsed.book, title1: &parsed.title1, title2: &parsed.title2, parts: &contents };
    match build_docx(&job) {
        Ok((zip, built)) => {
            let meta = json!({
                "ok": true,
                "warnings": built.warnings,
                "paragraphs": built.paragraphs,
                "sections": built.sections,
                "header_parts": built.header_parts,
                "links_external": built.links_external,
                "links_internal": built.links_internal,
            })
            .to_string();
            let mut out = Vec::with_capacity(4 + meta.len() + zip.len());
            out.extend_from_slice(&(meta.len() as u32).to_be_bytes());
            out.extend_from_slice(meta.as_bytes());
            out.extend_from_slice(&zip);
            out
        }
        Err(e) => failure(&e),
    }
}
