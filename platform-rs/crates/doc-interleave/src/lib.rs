//! doc-interleave: the interleavers (C12) and the Translation Words matcher (C13), plus the
//! request-to-parts entry point [`run_json`]. Depends on `doc-model` and `doc-request` only:
//! no regex engine, no markdown engine, no kitchen adapter (the 66 books come from kitchen's `canon` through `doc-books`, which builds for wasm too). Builds for `wasm32-unknown-unknown`.

pub mod interleave;
pub mod look;
pub mod tw;
pub mod xref;

use serde::Deserialize;
use serde_json::{json, Value};

use doc_model::model::{Books, Finding, FindingCode, Severity};
use doc_request as request;
use interleave::BugCompat;

#[derive(Deserialize)]
struct Input {
    request: Value,
    #[serde(default)]
    books: Books,
    /// Requests the shell could not resolve to a repository (reported as findings).
    #[serde(default)]
    unresolved: Vec<UnresolvedIn>,
    #[serde(default)]
    bug_compat: CompatIn,
    /// option: the books carry TN cross-reference and Translation Words links (`<a class="doc-xref">`): check them in the output, a dead one is its text and a finding
    #[serde(default)]
    xref_links: bool,
    /// option: Translation Words word rule, `"python"`, `"uax29"` or `"kitchen"`. Absent: `as_built`
    /// uses Python's `\b`; otherwise the shell default (kitchen's `words/1` through `doc-canon::run_json`,
    /// UAX #29 when this crate runs alone).
    #[serde(default)]
    tw_word_rule: Option<String>,
    /// option: output structure, `"as_built"` (default: DOC's heading levels and shapes) or `"proposed_look"`
    /// (P3b: heading levels and semantic classes of `proposed-doc-format.docx`; interleaving unchanged).
    #[serde(default)]
    structure: Option<String>,
    /// option: write each part's `lang` and `book` (the docx writer's running header names the book of the part's language). Absent: the
    /// parts are written as DOC's are, without them.
    #[serde(default)]
    tag_scope: bool,
    /// option: the label set of each requested language (`doc_l10n::LabelSet`, by the language tag as the request gives it): each language's sections are written with
    /// its own labels. Absent or a language without a set: English labels, as always before.
    #[serde(default)]
    labels: interleave::Labels,
}

#[derive(Deserialize)]
struct UnresolvedIn {
    lang_code: String,
    resource_type: String,
    book_code: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CompatIn {
    Named(String),
    Flags(BugCompat),
}
impl Default for CompatIn {
    fn default() -> Self {
        CompatIn::Named("fixed".into())
    }
}

/// JSON in, JSON out. Never panics on bad input: every failure is a JSON `ok:false`.
pub fn run_json(input: &str) -> String {
    run_json_with(input, None)
}

/// [`run_json`] with the Translation Words word rule supplied by the caller (`None`: the rule
/// `bug_compat` names). `doc-canon` uses this to supply kitchen's `words/1`.
pub fn run_json_with(input: &str, rule: Option<&dyn doc_model::text::WordRule>) -> String {
    let parsed: Input = match serde_json::from_str(input) {
        Ok(i) => i,
        Err(e) => return json!({"ok": false, "input_error": e.to_string()}).to_string(),
    };
    let compat = match parsed.bug_compat {
        CompatIn::Named(n) if n == "as_built" => BugCompat::as_built(),
        CompatIn::Named(n) if n == "fixed" => BugCompat::fixed(),
        CompatIn::Named(n) => return json!({"ok": false, "input_error": format!("unknown bug_compat {n}")}).to_string(),
        CompatIn::Flags(f) => f,
    };
    let valid = match request::validate(&parsed.request) {
        Ok(v) => v,
        Err(violations) => return json!({"ok": false, "violations": violations}).to_string(),
    };
    let key = request::request_key(&valid);
    let named: Option<Box<dyn doc_model::text::WordRule>> = match parsed.tw_word_rule.as_deref() {
        Some("python") => Some(Box::new(doc_model::text::PythonBoundary)),
        Some("uax29") => Some(Box::new(tw::Uax29)),
        Some("kitchen") if rule.is_none() => return json!({"ok": false, "input_error": "tw_word_rule kitchen needs doc-canon::run_json"}).to_string(),
        Some("kitchen") | None => None,
        Some(other) => return json!({"ok": false, "input_error": format!("unknown tw_word_rule {other}")}).to_string(),
    };
    let built = match (rule, named.as_deref()) {
        (_, Some(n)) => interleave::build_with_labels(&valid, &parsed.books, compat, n, &parsed.labels),
        (Some(r), None) => interleave::build_with_labels(&valid, &parsed.books, compat, r, &parsed.labels),
        (None, None) => interleave::build_labeled(&valid, &parsed.books, compat, &parsed.labels),
    };
    match built {
        Ok(mut out) => {
            match parsed.structure.as_deref() {
                None | Some("as_built") => {}
                Some("proposed_look") => look::restructure(&mut out.parts),
                Some(other) => return json!({"ok": false, "input_error": format!("unknown structure {other}")}).to_string(),
            }
            if !parsed.tag_scope {
                for p in out.parts.iter_mut() {
                    p.lang = None;
                    p.book = None;
                }
            }
            if parsed.xref_links {
                let mut langs: Vec<String> = valid.resources.iter().map(|r| r.lang_code.clone()).collect();
                langs.sort();
                langs.dedup();
                let (_live, dead) = xref::resolve(&mut out.parts, &langs);
                out.findings.extend(dead);
            } else {
                xref::unlink_definitions(&mut out.parts);
            }
            for u in &parsed.unresolved {
                out.findings.insert(
                    0,
                    Finding::new(FindingCode::UnresolvedRequest, Severity::Warning)
                        .lang(&u.lang_code)
                        .resource(&u.resource_type)
                        .detail(u.book_code.clone()),
                );
            }
            json!({"ok": true, "key": key, "layout": valid.layout.code(), "parts": out.parts, "findings": out.findings}).to_string()
        }
        Err(e) => json!({"ok": false, "key": key, "error": e.to_string()}).to_string(),
    }
}
