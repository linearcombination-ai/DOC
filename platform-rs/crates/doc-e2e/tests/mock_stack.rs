#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The suite against an in-process stand-in for the stack (no Docker, no network): every catalogue entry runs, the table is DOC's, and the
//! all-66 test passes on a complete answer and fails when a book is left out of the document.
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use doc_e2e::{all66, api::Api, catalogue, report, runner};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Mock {
    requests: Mutex<HashMap<String, Value>>,
    polls: Mutex<HashMap<String, u32>>,
    drop_book: Mutex<Option<String>>,
    next: Mutex<u32>,
}
type S = Arc<Mock>;

async fn submit(State(s): State<S>, Json(body): Json<Value>) -> Json<Value> {
    let mut n = s.next.lock().unwrap();
    *n += 1;
    let id = format!("t{n}");
    s.requests.lock().unwrap().insert(id.clone(), body);
    Json(json!({"task_id": id}))
}

async fn status(State(s): State<S>, Path(id): Path<String>) -> Json<Value> {
    let mut polls = s.polls.lock().unwrap();
    let n = polls.entry(id.clone()).or_default();
    *n += 1;
    if *n < 2 {
        Json(json!({"state": "Locating assets"}))
    } else {
        Json(json!({"state": "SUCCESS", "result": id}))
    }
}

fn html_for(s: &Mock, id: &str) -> String {
    let req = s.requests.lock().unwrap().get(id).cloned().unwrap_or(Value::Null);
    let drop = s.drop_book.lock().unwrap().clone();
    let mut body = String::new();
    for r in req["resource_requests"].as_array().cloned().unwrap_or_default() {
        let (lang, book) = (r["lang_code"].as_str().unwrap_or(""), r["book_code"].as_str().unwrap_or(""));
        if drop.as_deref() == Some(book) {
            continue;
        }
        let n = all66::BOOKS.iter().position(|b| *b == book).map_or(0, |p| p + 1);
        body.push_str(&format!("<span id=\"{lang}-{n:03}-ch-001\" class=\"versemarker\">1</span>"));
    }
    body.push_str("<p>So they glorified God because of me. no de hombres</p>");
    format!("<html><body>{body}</body></html>")
}

async fn file(State(s): State<S>, Path(name): Path<String>) -> Response {
    let (key, suffix) = name.rsplit_once('.').unwrap_or((name.as_str(), ""));
    match suffix {
        "html" => ([(header::CONTENT_TYPE, "text/html")], html_for(&s, key)).into_response(),
        "docx" => {
            let mut buf = std::io::Cursor::new(Vec::new());
            {
                use std::io::Write;
                let mut z = zip::ZipWriter::new(&mut buf);
                z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(b"<w:document xmlns:w=\"w\"><w:body><w:p/></w:body></w:document>").unwrap();
                z.finish().unwrap();
            }
            buf.into_inner().into_response()
        }
        "pdf" => (StatusCode::OK, "%PDF").into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn books(Path(lang): Path<String>) -> Json<Value> {
    let n = if lang == "en" { 66 } else { 7 };
    Json(Value::Array(all66::BOOKS.iter().take(n).map(|b| json!([b, format!("name {b}")])).collect()))
}

async fn types(Path((_l, _b)): Path<(String, String)>) -> Json<Value> {
    Json(json!([["ulb", "Unlocked Literal Bible"], ["tn", "Translation Notes"]]))
}

async fn start() -> (S, Api) {
    let state: S = Arc::default();
    let app = Router::new()
        .route("/documents", post(submit))
        .route("/documents_docx", post(submit))
        .route("/stet/documents_docx", post(submit))
        .route("/task_status/{id}", get(status))
        .route("/language_codes_and_names", get(|| async { Json(json!([["en", "English"]])) }))
        .route("/chapters_in_books", get(|| async { Json(json!({"gen": 50})) }))
        .route("/book_codes_for_lang/{lang}", get(books))
        .route("/resource_types/{lang}/{book}", get(types))
        .route("/{name}", get(file).head(file))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let api = Api::new(&url, &url, Duration::from_millis(5), Duration::from_secs(30)).unwrap();
    (state, api)
}

#[tokio::test]
async fn the_whole_catalogue_runs_and_the_table_is_dois() {
    let (_s, api) = start().await;
    let entries = catalogue::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../e2e-native/catalogue.json")).unwrap();
    assert!(entries.len() > 400, "catalogue has {} entries", entries.len());
    let results = runner::run_all(&api, &entries, 16).await;
    let (passed, failed, skipped) = report::counts(&results);
    let want_skipped = entries.iter().filter(|e| e.skip.is_some()).count();
    assert_eq!(failed, 0, "{}", report::markdown(&results, 0.0));
    assert_eq!(skipped, want_skipped);
    assert_eq!(passed + skipped, entries.len());
    let xml = report::junit(&results, 1.0);
    assert!(xml.contains("classname=\"tests.e2e.doc.test_api\""));
    roxmltree::Document::parse(&xml).unwrap();
}

#[tokio::test]
async fn all66_passes_on_a_complete_document_and_fails_when_a_book_is_missing() {
    let (state, api) = start().await;
    let langs = vec!["ceb".to_string(), "en".to_string()];
    let rep = all66::run(&api, &langs, true).await.unwrap();
    assert!(rep.ok, "{:#?}", rep.lines);
    assert!(rep.lines.iter().any(|l| l.starts_with("en: 66 of 66 books")), "{:#?}", rep.lines);
    *state.drop_book.lock().unwrap() = Some("rev".into());
    let rep = all66::run(&api, &langs, false).await.unwrap();
    assert!(!rep.ok);
    assert!(rep.lines.iter().any(|l| l.contains("missing") && l.contains("en/rev")), "{:#?}", rep.lines);
}
