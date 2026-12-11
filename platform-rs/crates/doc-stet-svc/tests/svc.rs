#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The STET service over a real socket: an in-memory job store, a fake catalog (en, es-419, ru, sw) and the bundled source files of the repository. What these prove is
//! the service's own behaviour: the request is validated like DOC's pydantic model and queued as the worker reads it, the status is the job's, the lists follow the
//! production filter and leave out `ru`, the OpenAPI document is the contract file. That the answers equal DOC's FastAPI stack's is the CI comparison.

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use doc_app::{App, AppConfig};
use doc_jobs::api::request_id_mw;
use doc_jobs::mem_store::MemStore;
use doc_jobs::store::JobStore;
use doc_lookup::catalog::Query;
use doc_model::model::BookCode;
use doc_model::names::{NameProvider, ProvidedName};
use doc_ports::{Acquisition, Acquirer, Catalog, CatalogError, CatalogSnapshot, Deadline, RepoRequest};
use doc_stet::Compat;
use doc_stet_svc::{StetSvc, StetSvcConfig};
use serde_json::{json, Value};

struct NoNames;
impl NameProvider for NoNames {
    fn national_name(&self, _lang: &str, _book: BookCode) -> Option<ProvidedName> {
        None
    }
    fn chapter_count(&self, _book: BookCode) -> Option<u32> {
        None
    }
}

fn rows(list: &[(&str, &str)]) -> String {
    let row = |lang: &str, name: &str| {
        format!(r#"{{"repo_url":"https://content.example.org/WA-Catalog/{lang}_ulb","content":{{"resource_type":"ulb","language":{{"english_name":"{name}","ietf_code":"{lang}","national_name":"{name}","direction":"ltr"}}}}}}"#)
    };
    let rows: Vec<String> = list.iter().map(|(l, n)| row(l, n)).collect();
    format!(r#"{{"data":{{"git_repo":[{}]}}}}"#, rows.join(","))
}

/// en, es-419, ru and sw in the primary catalogue; the augmented query answers nothing, so the committed snapshot stands in and adds `bg` (DOC's `bg` row).
struct FakeCatalog;
impl Catalog for FakeCatalog {
    fn snapshot(&self, query: Query, _deadline: Deadline) -> impl Future<Output = Result<Arc<CatalogSnapshot>, CatalogError>> + Send {
        let body = match query {
            Query::Primary => rows(&[("en", "English"), ("es-419", "Spanish"), ("ru", "Russian"), ("sw", "Swahili")]),
            Query::Augmented => rows(&[]),
        };
        std::future::ready(Ok(Arc::new(CatalogSnapshot::new(1, query, Arc::new(body.into_bytes()), false, 0))))
    }
}

/// en and vi with a Bible (`ulb`), pmy (Papuan Malay) with only the translation helps (`tn`, `tq`, `tw`): the catalogue of the captain's STET request that failed.
struct NoBibleCatalog;
impl Catalog for NoBibleCatalog {
    fn snapshot(&self, query: Query, _deadline: Deadline) -> impl Future<Output = Result<Arc<CatalogSnapshot>, CatalogError>> + Send {
        let row = |lang: &str, name: &str, resource_type: &str| {
            format!(r#"{{"repo_url":"https://content.example.org/WA-Catalog/{lang}_{resource_type}","content":{{"resource_type":"{resource_type}","language":{{"english_name":"{name}","ietf_code":"{lang}","national_name":"{name}","direction":"ltr"}}}}}}"#)
        };
        let all = [row("en", "English", "ulb"), row("vi", "Vietnamese", "ulb"), row("pmy", "Papuan Malay", "tn"), row("pmy", "Papuan Malay", "tq"), row("pmy", "Papuan Malay", "tw")];
        let body = match query {
            Query::Primary => format!(r#"{{"data":{{"git_repo":[{}]}}}}"#, all.join(",")),
            Query::Augmented => rows(&[]),
        };
        std::future::ready(Ok(Arc::new(CatalogSnapshot::new(1, query, Arc::new(body.into_bytes()), false, 0))))
    }
}

#[derive(Clone)]
struct FakeGit;
impl Acquirer for FakeGit {
    fn acquire(&self, _repos: &[RepoRequest], _deadline: Deadline) -> impl Future<Output = Acquisition> + Send {
        std::future::ready(Acquisition { acquired: Vec::new(), failed: Vec::new() })
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

struct Server {
    base: String,
    store: Arc<MemStore>,
    client: reqwest::Client,
    _dir: tempfile::TempDir,
}

async fn serve() -> Server {
    serve_with(FakeCatalog).await
}

async fn serve_with<C: Catalog>(catalog: C) -> Server {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(MemStore::new().with_kinds(&["stet.docx".to_string()]));
    let app = Arc::new(App::new(catalog, FakeGit, Arc::new(NoNames), AppConfig::default()));
    let svc = Arc::new(StetSvc::new(
        app,
        store.clone(),
        StetSvcConfig {
            stet_dir: repo_root().join("backend/stet/data"),
            compat: Compat::parity(),
            mode: doc_contract::Mode::AsBuilt,
            in_flight_ttl: Duration::from_secs(60),
            output_dir: dir.path().to_path_buf(),
            min_free_bytes: 0,
        },
    ));
    let router = doc_stet_svc::routes(svc).layer(axum::middleware::from_fn(request_id_mw));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Server { base: format!("http://{addr}"), store, client: reqwest::Client::new(), _dir: dir }
}

async fn get(s: &Server, path: &str, production: bool) -> reqwest::Response {
    let mut r = s.client.get(format!("{}{path}", s.base));
    if production {
        r = r.header("x-is-production", "true");
    }
    r.send().await.unwrap()
}

async fn post(s: &Server, body: &Value) -> reqwest::Response {
    s.client.post(format!("{}/stet/documents_docx", s.base)).json(body).send().await.unwrap()
}

fn request(email: Value) -> Value {
    json!({"lang0_code": "en", "lang1_code": "es-419", "use_increased_line_spacing": false, "email_address": email})
}

fn codes(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|e| e[0].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn a_valid_request_is_queued_as_the_job_the_worker_reads_and_answers_the_task_id() {
    let s = serve().await;
    let r = post(&s, &request(json!("a@example.org"))).await;
    assert_eq!(r.status(), 200);
    let body: Value = r.json().await.unwrap();
    assert_eq!(body.as_object().unwrap().len(), 1, "only the task id: {body}");
    let task_id = body["task_id"].as_str().unwrap().to_string();
    let claim = s.store.next("w", 1, Duration::from_millis(50), Duration::from_secs(30)).await.unwrap().expect("a queued job");
    assert_eq!((claim.task_id.as_str(), claim.kind.as_str()), (task_id.as_str(), "stet.docx"));
    let payload: Value = serde_json::from_str(&claim.payload).unwrap();
    assert_eq!((payload["lang0_code"].as_str(), payload["lang1_code"].as_str(), payload["email_address"].as_str()), (Some("en"), Some("es-419"), Some("a@example.org")));
    let req: doc_stet::StetRequest = serde_json::from_str(&claim.payload).unwrap();
    assert_eq!(req.lang1_code, "es-419");
}

#[tokio::test]
async fn the_same_request_in_flight_joins_one_job_and_another_address_is_another_job() {
    let s = serve().await;
    let a: Value = post(&s, &request(json!("a@example.org"))).await.json().await.unwrap();
    let r2 = post(&s, &request(json!("a@example.org"))).await;
    assert_eq!(r2.headers().get("x-doc-coalesced").map(|v| v.to_str().unwrap()), Some("true"));
    let b: Value = r2.json().await.unwrap();
    assert_eq!(a["task_id"], b["task_id"]);
    let c: Value = post(&s, &request(json!("b@example.org"))).await.json().await.unwrap();
    assert_ne!(a["task_id"], c["task_id"]);
}

#[tokio::test]
async fn the_status_of_an_unknown_id_is_pending() {
    let s = serve().await;
    let v: Value = get(&s, "/stet/task_status/nobody", false).await.json().await.unwrap();
    assert_eq!(v, json!({"state": "PENDING"}));
}

#[tokio::test]
async fn a_bad_request_is_a_422_and_a_missing_address_too() {
    let s = serve().await;
    for body in [json!({}), json!({"lang0_code": "en", "lang1_code": "es-419"}), request(json!("not an address")), json!({"lang0_code": 1, "lang1_code": "es-419", "email_address": "a@example.org"})] {
        let r = post(&s, &body).await;
        assert_eq!(r.status(), 422, "{body}");
        // DOC's own envelope for a validation error (the status 10422 in the body, the pydantic problems as the message)
        let v: Value = r.json().await.unwrap();
        assert_eq!(v["status_code"], 10422, "{v}");
        assert!(v["message"].is_string() && v["data"].is_null(), "{v}");
    }
    let r = s.client.post(format!("{}/stet/documents_docx", s.base)).body("not json").header("content-type", "application/json").send().await.unwrap();
    assert_eq!(r.status(), 422);
}

#[tokio::test]
async fn the_target_languages_leave_out_the_source_and_russian_which_has_no_new_testament() {
    let s = serve().await;
    let v: Value = get(&s, "/stet/target_languages/en", false).await.json().await.unwrap();
    let c = codes(&v);
    assert_eq!(c, ["es-419", "sw", "bg"], "{c:?} (bg is DOC's extra language row, sorted after the Latin names)");
    assert_eq!(v[0].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn the_languages_without_a_bible_are_the_ones_the_catalog_lists_with_no_usfm_type() {
    // pmy has tn, tq and tw but no Bible: a STET document cannot be made with it (the job fails `no_usfm_resource`); en and vi have a Bible
    let s = serve_with(NoBibleCatalog).await;
    let r = get(&s, "/stet/languages_without_bible", false).await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    let list: Vec<&str> = v["lang_codes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    assert!(list.contains(&"pmy"), "{list:?}");
    assert!(!list.contains(&"en") && !list.contains(&"vi"), "a language with a Bible is not listed: {list:?}");
    // the catalogue with a Bible for every language lists none of them
    let s = serve().await;
    let v: Value = get(&s, "/stet/languages_without_bible", false).await.json().await.unwrap();
    let list: Vec<&str> = v["lang_codes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    assert!(!["en", "es-419", "ru", "sw"].iter().any(|c| list.contains(c)), "{list:?}");
}

#[tokio::test]
async fn the_source_languages_follow_the_files_and_the_production_filter() {
    let s = serve().await;
    let all = codes(&get(&s, "/stet/source_languages", false).await.json::<Value>().await.unwrap());
    // the catalogue here has en, es-419, ru, sw; every one with a source file (ru is never listed)
    assert!(all.contains(&"en".to_string()) && all.contains(&"es-419".to_string()) && all.contains(&"sw".to_string()), "{all:?}");
    assert!(!all.contains(&"ru".to_string()), "{all:?}");
    let prod = codes(&get(&s, "/stet/source_languages", true).await.json::<Value>().await.unwrap());
    assert!(prod.iter().all(|c| ["en", "es-419", "pt-br"].contains(&c.as_str())), "{prod:?}");
    assert!(prod.contains(&"en".to_string()), "en has a fourth column: {prod:?}");
    assert!(!prod.contains(&"sw".to_string()), "{prod:?}");
}

#[tokio::test]
async fn the_served_document_is_the_contract_file_and_lists_exactly_the_routes() {
    let s = serve().await;
    let served: Value = get(&s, "/stet/openapi.json", false).await.json().await.unwrap();
    assert_eq!(served, serde_json::to_value(doc_stet_svc::openapi()).unwrap());
    let mut paths: Vec<&str> = served["paths"].as_object().unwrap().keys().map(String::as_str).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["/stet/documents_docx", "/stet/source_languages", "/stet/target_languages/{lang0_code}", "/stet/task_status/{task_id}"]);
    let file_path = repo_root().join("platform-rs/contract/stet-openapi.json");
    if std::env::var("DOC_WRITE_CONTRACT").is_ok() {
        std::fs::write(&file_path, serde_json::to_string_pretty(&served).unwrap() + "\n").unwrap();
    }
    let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(&file_path).expect("platform-rs/contract/stet-openapi.json")).unwrap();
    assert_eq!(on_disk, served, "contract/stet-openapi.json is stale: regenerate it with `doc-jobd print-stet-openapi`");
}

#[tokio::test]
async fn the_findings_of_a_document_are_summarised_per_code_and_language_and_a_missing_file_is_a_404() {
    let s = serve().await;
    // no file: the setting is off, the document is gone or the key is not ours: nothing for the page to show
    for key in ["en_es-419_stet_0123456789abcdef", "..%2Fx", "a..b"] {
        assert_eq!(get(&s, &format!("/stet/findings/{key}"), false).await.status(), 404, "{key}");
    }
    // 60 verses missing in gu, one in en, a glued number of the source text and an empty-row note
    let mut list: Vec<Value> = (1..=60).map(|v| json!({"code": "verse_missing", "severity": "warning", "message": format!("Luke 3:{v} is not in the book"), "lang": "gu", "location": format!("Luke 3:{v}")})).collect();
    list.push(json!({"code": "verse_missing", "severity": "warning", "message": "Luke 9:1 is not in the book", "lang": "en", "location": "Luke 9:1"}));
    list.push(json!({"code": "verse-number-glued", "severity": "warning", "origin": "source", "count": 2, "book": "jud", "message": "m", "samples": []}));
    std::fs::write(s._dir.path().join("en_es-419_stet_0123456789abcdef.findings.json"), serde_json::to_vec(&list).unwrap()).unwrap();
    let r = get(&s, "/stet/findings/en_es-419_stet_0123456789abcdef", false).await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers().get("cache-control").and_then(|v| v.to_str().ok()), Some("no-store"));
    let v: Value = r.json().await.unwrap();
    let v = v.as_array().unwrap();
    assert_eq!(v.len(), 3, "62 records become one entry per code and language, and the source record goes through: {v:?}");
    assert_eq!((v[0]["lang"].as_str(), v[0]["count"].as_u64(), v[0]["examples"].as_array().unwrap().len()), (Some("gu"), Some(60), 10));
    assert!(v[1].get("count").is_none() && v[1]["lang"] == "en", "a code that happened once goes through as it is: {v:?}");
    assert_eq!(v[2]["code"], "verse-number-glued");
    // a file that is not JSON is not a finding either
    std::fs::write(s._dir.path().join("broken.findings.json"), b"<html>").unwrap();
    assert_eq!(get(&s, "/stet/findings/broken", false).await.status(), 404);
}
