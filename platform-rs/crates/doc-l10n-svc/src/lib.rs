//! doc-l10n-svc: the words of the web pages, served per language (stage 4 of the localization plan; `docs/L10N.md`).
//!
//! | route | what |
//! |---|---|
//! | `GET /l10n/web/languages` | `{"approval": "required"\|"draft", "languages": [{"code", "name", "english_name"?}]}`: the languages the picker offers (English first, then by the languages' own names); `name` is the language's own, `english_name` its English name for the search |
//! | `GET /l10n/web/catalog/{lang}` | `{"requested", "language", "approval", "version", "messages": {id: ICU source}}`: the messages of `lang` that are not English, per string, through the chain (exact tag, parent); the page takes English for an id that is missing |
//! | `GET /l10n/web/catalog/{lang}?related=1` | the same, **under the switch `draft` only** (under `required` the flag is ignored: the answer is the line above, byte for byte), for a heart language: when neither the tag nor its parent has words, the words of its gateway language (`doc_l10n::resolve_gateway`); `language` says which language answered, `requested` stays the tag asked for, and `step` is `exact`, `parent`, `gateway` or `english` |
//!
//! What may be served is decided by `doc_l10n::WebStore`, the document gate: approved text always, a draft only while the process runs with `DOC_L10N_APPROVAL=draft`, never a
//! stale or mismatched translation. The responses are small JSON, `Cache-Control: no-cache` with an ETag (the browser revalidates; a changed switch or text is a new ETag), and carry no
//! cookie or user data. They are not part of DOC's OpenAPI document (`contract/openapi.json` is unchanged) nor of the STET and Passages documents: this is platform plumbing, not DOC's API.
//! A shell crate: the api process of `doc-jobd` merges [`routes`] into its router, inside its CORS, tracing and request-id layers.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use doc_l10n::WebStore;

/// The longest language tag the route reads (BCP 47 allows 35 for a plain tag; the longest private-use tags are longer than anything the platform has).
const MAX_TAG: usize = 35;

/// A tag is letters, digits and hyphens (an underscore is read as a hyphen): nothing else is looked up or echoed.
fn clean_tag(raw: &str) -> Option<String> {
    let tag = raw.replace('_', "-");
    (!tag.is_empty() && tag.len() <= MAX_TAG && tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).then_some(tag)
}

fn json_response(headers: &HeaderMap, etag: &str, body: &serde_json::Value) -> Response {
    let quoted = format!("\"{etag}\"");
    let mut out = if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).is_some_and(|v| v.split(',').any(|t| t.trim() == quoted || t.trim() == format!("W/{quoted}"))) {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        (StatusCode::OK, [(header::CONTENT_TYPE, "application/json")], body.to_string()).into_response()
    };
    let h = out.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&quoted) {
        h.insert(header::ETAG, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    out
}

async fn languages(State(store): State<Arc<WebStore>>, headers: HeaderMap) -> Response {
    let list = store.languages();
    let version = {
        // the list changes with the languages offered and the switch: a hash of both is its ETag
        let text = format!("{}|{}", store.approval().as_str(), list.iter().map(|l| format!("{}={}={}", l.code, l.name, l.english_name.as_deref().unwrap_or(""))).collect::<Vec<_>>().join(","));
        doc_l10n::source_hash(&text)
    };
    json_response(&headers, &version, &serde_json::json!({ "approval": store.approval().as_str(), "languages": list }))
}

/// The query of the catalog route: `?related=1` (or `true`) asks for the heart language's gateway catalog; honoured only under the approval switch `draft`.
async fn catalog(State(store): State<Arc<WebStore>>, Path(lang): Path<String>, Query(query): Query<std::collections::HashMap<String, String>>, headers: HeaderMap) -> Response {
    let Some(tag) = clean_tag(&lang) else {
        return (StatusCode::BAD_REQUEST, [(header::CONTENT_TYPE, "application/json")], serde_json::json!({ "detail": "not a language tag" }).to_string()).into_response();
    };
    if matches!(query.get("related").map(String::as_str), Some("1" | "true")) {
        // under `required` this is `None` and the answer below is the default route's, byte for byte
        if let Some((served, step)) = store.served_related(&tag) {
            let mut body = serde_json::json!(served);
            body["step"] = serde_json::json!(step);
            return json_response(&headers, &served.version.clone(), &body);
        }
    }
    let served = store.served(&tag);
    json_response(&headers, &served.version.clone(), &serde_json::json!(served))
}

/// The routes, for the api process to merge into its router. `store` is `Arc::new(doc_l10n::WebStore::new(Approval::from_env()))` in the process.
pub fn routes(store: Arc<WebStore>) -> Router {
    Router::new().route("/l10n/web/languages", get(languages)).route("/l10n/web/catalog/{lang}", get(catalog)).with_state(store)
}

/// The routes of this process: a store over the shipped web catalogs with the approval switch from the environment (`DOC_L10N_APPROVAL`, `required` unless it says `draft`).
pub fn routes_from_env() -> Router {
    routes(Arc::new(WebStore::new(doc_l10n::Approval::from_env())))
}
