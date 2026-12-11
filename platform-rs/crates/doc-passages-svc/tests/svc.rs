#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Passages service over a real socket: an in-memory job store, a fake catalog and git, and the bundled data of the repository (the five Reviewer's Guides and
//! the exhaustive verse list). What these prove is the service's own behaviour: the request is validated like DOC's pydantic model and queued as the worker reads it,
//! the status is the job's, the lists are the core's output for the language's book names, the OpenAPI document is the contract file. That the answers equal DOC's
//! FastAPI stack's is the CI comparison (`ci/passages_lc.py`).

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use doc_app::{App, AppConfig};
use doc_jobs::api::request_id_mw;
use doc_jobs::mem_store::MemStore;
use doc_jobs::store::JobStore;
use doc_lookup::catalog::Query;
use doc_lookup::reader::MemRepo;
use doc_model::model::BookCode;
use doc_model::names::{NameProvider, ProvidedName};
use doc_passages::Compat;
use doc_passages_svc::{PassagesSvc, PassagesSvcConfig};
use doc_ports::{Acquired, Acquisition, Acquirer, Catalog, CatalogError, CatalogSnapshot, Deadline, Freshness, RepoRequest};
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

/// One language, `es-419`, with a Spanish ULB that has Matthew and Genesis (`\h` gives the names); every other language has no repository.
struct FakeCatalog;
impl Catalog for FakeCatalog {
    fn snapshot(&self, query: Query, _deadline: Deadline) -> impl Future<Output = Result<Arc<CatalogSnapshot>, CatalogError>> + Send {
        let body = match query {
            Query::Primary => {
                let row = |url: &str, rt: &str, lang: &str, name: &str| format!(r#"{{"repo_url":"{url}","content":{{"resource_type":"{rt}","language":{{"english_name":"{name}","ietf_code":"{lang}","national_name":"{name}","direction":"ltr"}}}}}}"#);
                format!(r#"{{"data":{{"git_repo":[{}]}}}}"#, row("https://content.example.org/WycliffeAssociates/es-419_ulb", "ulb", "es-419", "Spanish"))
            }
            Query::Augmented => r#"{"data":{"git_repo":[]}}"#.to_string(),
        };
        std::future::ready(Ok(Arc::new(CatalogSnapshot::new(1, query, Arc::new(body.into_bytes()), false, 0))))
    }
}

/// en and vi with a Bible (`ulb`), pmy (Papuan Malay) with only the translation helps (`tn`, `tq`, `tw`): the catalogue of the captain's request (the same as the STET service's test).
struct NoBibleCatalog;
impl Catalog for NoBibleCatalog {
    fn snapshot(&self, query: Query, _deadline: Deadline) -> impl Future<Output = Result<Arc<CatalogSnapshot>, CatalogError>> + Send {
        let row = |lang: &str, name: &str, resource_type: &str| {
            format!(r#"{{"repo_url":"https://content.example.org/WA-Catalog/{lang}_{resource_type}","content":{{"resource_type":"{resource_type}","language":{{"english_name":"{name}","ietf_code":"{lang}","national_name":"{name}","direction":"ltr"}}}}}}"#)
        };
        let all = [row("en", "English", "ulb"), row("vi", "Vietnamese", "ulb"), row("pmy", "Papuan Malay", "tn"), row("pmy", "Papuan Malay", "tq"), row("pmy", "Papuan Malay", "tw")];
        let body = match query {
            Query::Primary => format!(r#"{{"data":{{"git_repo":[{}]}}}}"#, all.join(",")),
            Query::Augmented => r#"{"data":{"git_repo":[]}}"#.to_string(),
        };
        std::future::ready(Ok(Arc::new(CatalogSnapshot::new(1, query, Arc::new(body.into_bytes()), false, 0))))
    }
}

#[derive(Clone)]
struct FakeGit;
impl Acquirer for FakeGit {
    fn acquire(&self, repos: &[RepoRequest], _deadline: Deadline) -> impl Future<Output = Acquisition> + Send {
        let acquired = repos
            .iter()
            .map(|r| {
                let repo = MemRepo::new().with("41-MAT.usfm", "\\id MAT\n\\h Mateo\n\\c 1\n\\p\n\\v 1 uno\n").with("01-GEN.usfm", "\\id GEN\n\\h Génesis\n\\c 1\n\\p\n\\v 1 uno\n");
                Acquired { url: r.url.clone(), segment: r.segment.clone(), reader: Arc::new(repo), freshness: Freshness::Fetched, age_secs: 0, refresh_error: None, root: None }
            })
            .collect();
        std::future::ready(Acquisition { acquired, failed: Vec::new() })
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

async fn serve_with(data_dir: PathBuf, mode: doc_contract::Mode, compat: Compat) -> Server {
    serve_with_catalog(FakeCatalog, data_dir, mode, compat).await
}

async fn serve_with_catalog<C: Catalog>(catalog: C, data_dir: PathBuf, mode: doc_contract::Mode, compat: Compat) -> Server {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(MemStore::new().with_kinds(&["passages.docx".to_string()]));
    let app = Arc::new(App::new(catalog, FakeGit, Arc::new(NoNames), AppConfig::default()));
    let svc = Arc::new(PassagesSvc::new(
        app,
        store.clone(),
        PassagesSvcConfig { data_dir, compat, mode, in_flight_ttl: Duration::from_secs(60), output_dir: dir.path().to_path_buf(), min_free_bytes: 0 },
    ));
    let router = doc_passages_svc::routes(svc).layer(axum::middleware::from_fn(request_id_mw));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Server { base: format!("http://{addr}"), store, client: reqwest::Client::new(), _dir: dir }
}

async fn serve() -> Server {
    serve_with(repo_root().join("backend/passages/data"), doc_contract::Mode::AsBuilt, Compat::as_built()).await
}

fn reference(code: &str, name: &str, chapter: i64, verses: &str, lang: &str) -> Value {
    json!({"reference": {"lang_code": lang, "book_code": code, "book_name": name, "start_chapter": chapter, "start_chapter_verse_ref": verses, "end_chapter": null, "end_chapter_verse_ref": null}, "is_available": true})
}

fn request(email: Value) -> Value {
    json!({
        "lang0_code": "en", "lang0_name": "English", "lang1_code": "es-419", "lang1_name": "Español",
        "bible_references": [reference("mat", "Matthew", 2, "1-12", "en"), reference("mat", "Mateo", 2, "1-12", "es-419")],
        "email_address": email,
    })
}

async fn post(s: &Server, body: &Value) -> reqwest::Response {
    s.client.post(format!("{}/passages/document_docx", s.base)).json(body).send().await.unwrap()
}

async fn get(s: &Server, path: &str) -> reqwest::Response {
    s.client.get(format!("{}{path}", s.base)).send().await.unwrap()
}

#[tokio::test]
async fn a_valid_request_is_queued_as_the_job_the_worker_reads_and_answers_the_task_id() {
    let s = serve().await;
    let r = post(&s, &request(json!("a@example.org"))).await;
    assert_eq!(r.status(), 200);
    assert!(r.headers().get("x-request-id").is_some());
    let body: Value = r.json().await.unwrap();
    let task_id = body["task_id"].as_str().unwrap().to_string();
    assert_eq!(body.as_object().unwrap().len(), 1, "only the task id: {body}");
    // the job as the worker's handler reads it: kind, and a payload that is the request plus the address
    let claim = s.store.next("w", 1, Duration::from_millis(50), Duration::from_secs(30)).await.unwrap().expect("a queued job");
    assert_eq!((claim.task_id.as_str(), claim.kind.as_str()), (task_id.as_str(), "passages.docx"));
    let payload: Value = serde_json::from_str(&claim.payload).unwrap();
    assert_eq!(payload["email_address"], "a@example.org");
    assert_eq!(payload["lang1_code"], "es-419");
    assert_eq!(payload["bible_references"].as_array().unwrap().len(), 2);
    let req: doc_passages::PassagesRequest = serde_json::from_str(&claim.payload).unwrap();
    assert_eq!(req.bible_references[1].reference.book_name, "Mateo");
}

#[tokio::test]
async fn the_same_request_in_flight_joins_one_job_and_another_address_is_another_job() {
    let s = serve().await;
    let first: Value = post(&s, &request(json!("a@example.org"))).await.json().await.unwrap();
    let again = post(&s, &request(json!("a@example.org"))).await;
    assert_eq!(again.headers().get("x-doc-coalesced").map(|v| v.to_str().unwrap()), Some("true"));
    let again: Value = again.json().await.unwrap();
    assert_eq!(first["task_id"], again["task_id"]);
    let other = post(&s, &request(json!("b@example.org"))).await;
    assert!(other.headers().get("x-doc-coalesced").is_none());
    let other: Value = other.json().await.unwrap();
    assert_ne!(first["task_id"], other["task_id"], "each person who asked for the mail gets a job of their own");
    let none = post(&s, &request(Value::Null)).await;
    assert_eq!(none.status(), 200);
}

#[tokio::test]
async fn the_status_is_the_jobs_state_pending_for_an_unknown_id_then_progress_then_success_with_the_key() {
    let s = serve().await;
    let unknown: Value = get(&s, "/passages/task_status/nobody").await.json().await.unwrap();
    assert_eq!(unknown, json!({"state": "PENDING"}));
    let id = post(&s, &request(Value::Null)).await.json::<Value>().await.unwrap()["task_id"].as_str().unwrap().to_string();
    let queued: Value = get(&s, &format!("/passages/task_status/{id}")).await.json().await.unwrap();
    assert_eq!(queued, json!({"state": "PENDING"}));
    let claim = s.store.next("w", 1, Duration::from_millis(50), Duration::from_secs(30)).await.unwrap().unwrap();
    s.store.set_progress(&claim.lease, "Locating assets").await.unwrap();
    let running: Value = get(&s, &format!("/passages/task_status/{id}")).await.json().await.unwrap();
    assert_eq!(running, json!({"state": "Locating assets"}));
    s.store.complete(&claim.lease, "the-key", Duration::from_secs(60)).await.unwrap();
    let done: Value = get(&s, &format!("/passages/task_status/{id}")).await.json().await.unwrap();
    assert_eq!(done, json!({"state": "SUCCESS", "result": "the-key"}));
}

async fn rejected(s: &Server, body: &Value) -> Value {
    let r = post(s, body).await;
    assert_eq!(r.status(), 422, "{body}");
    r.json().await.unwrap()
}

#[tokio::test]
async fn a_bad_request_is_a_422_in_the_envelope_doc_answers_every_validation_error_with() {
    let s = serve().await;
    // a missing field (every field is required; a nullable one must be present)
    let mut missing = request(Value::Null);
    missing.as_object_mut().unwrap().remove("lang1_code");
    let b = rejected(&s, &missing).await;
    assert_eq!(b["status_code"], 10422);
    assert!(b["data"].is_null());
    let m = b["message"].as_str().unwrap();
    assert!(m.contains("'type': 'missing'") && m.contains("('body', 'lang1_code')") && m.contains("Field required"), "{m}");
    // no email_address key at all is also missing
    let mut no_email = request(Value::Null);
    no_email.as_object_mut().unwrap().remove("email_address");
    assert!(rejected(&s, &no_email).await["message"].as_str().unwrap().contains("('body', 'email_address')"));
    // wrong types, in a nested reference
    let mut wrong = request(Value::Null);
    wrong["bible_references"][1]["reference"]["start_chapter"] = json!("two");
    wrong["bible_references"][0]["is_available"] = json!("maybe");
    wrong["lang0_name"] = json!(5);
    let m = rejected(&s, &wrong).await["message"].as_str().unwrap().to_string();
    assert!(m.contains("('body', 'bible_references', 1, 'reference', 'start_chapter')") && m.contains("int_parsing"), "{m}");
    assert!(m.contains("('body', 'bible_references', 0, 'is_available')") && m.contains("bool_parsing"), "{m}");
    assert!(m.contains("('body', 'lang0_name')") && m.contains("string_type"), "{m}");
    // pydantic's lax numbers: a numeric string is a chapter
    let mut lax = request(Value::Null);
    lax["bible_references"][1]["reference"]["start_chapter"] = json!("2");
    assert_eq!(post(&s, &lax).await.status(), 200);
    // the address must be one
    for bad in ["nobody", "a@b", "a b@example.org", "@example.org"] {
        let m = rejected(&s, &request(json!(bad))).await["message"].as_str().unwrap().to_string();
        assert!(m.contains("email_address") && m.contains("value_error"), "{bad}: {m}");
    }
    // not an object, not a list, not JSON
    assert!(rejected(&s, &json!([1])).await["message"].as_str().unwrap().contains("model_attributes_type"));
    let mut not_list = request(Value::Null);
    not_list["bible_references"] = json!("x");
    assert!(rejected(&s, &not_list).await["message"].as_str().unwrap().contains("list_type"));
    let r = s.client.post(format!("{}/passages/document_docx", s.base)).header("content-type", "application/json").body("{nope").send().await.unwrap();
    assert_eq!(r.status(), 422);
    assert!(r.json::<Value>().await.unwrap()["message"].as_str().unwrap().contains("json_invalid"));
    // nothing of the rejected requests was queued: only the lax one
    let q = s.store.health().await.unwrap();
    assert_eq!(q.queued, 1);
}

#[tokio::test]
async fn a_request_the_size_of_the_whole_new_testament_survey_is_accepted() {
    let s = serve().await;
    let mut refs: Vec<Value> = Vec::new();
    for i in 0..1000 {
        refs.push(reference("mat", "Matthew", i % 28 + 1, "1-12,14,16-20", "en"));
    }
    let mut big = request(Value::Null);
    big["bible_references"] = Value::Array(refs);
    assert!(serde_json::to_vec(&big).unwrap().len() > 150_000);
    assert_eq!(post(&s, &big).await.status(), 200);
}

/// The survey's lists as the core makes them, localised with the language's USFM book names (the fake `es-419` has Matthew and Genesis).
fn expected_survey(file: &str, lang: &str, books: &[(&str, &str)]) -> Value {
    let bytes = std::fs::read(repo_root().join("backend/passages/data/en_rg").join(file)).unwrap();
    let paragraphs = doc_wordread::read_rg(&bytes).unwrap().value.paragraphs;
    let refs = doc_passages::rg::rg_references(&paragraphs).unwrap();
    let books: Vec<(String, String)> = books.iter().map(|(c, n)| ((*c).to_string(), (*n).to_string())).collect();
    serde_json::to_value(doc_passages::rg::localize(refs, lang, &books)).unwrap()
}

#[tokio::test]
async fn the_five_survey_routes_list_the_guides_passages_with_the_languages_book_names() {
    let s = serve().await;
    for (route, file) in [
        ("nt_survey_rg_passages", "en_rg_nt_survey.docx"),
        ("ot_survey_rg1_passages", "en_ot_survey_rg1_gen_deu.docx"),
        ("ot_survey_rg2_passages", "en_ot_survey_rg2_jos_est.docx"),
        ("ot_survey_rg3_passages", "en_ot_survey_rg3_job_sng.docx"),
        ("ot_survey_rg4_passages", "en_ot_survey_rg4_isa_mal.docx"),
    ] {
        // a language with no repository: English names from the guide, the language code set
        let r = get(&s, &format!("/{route}/en")).await;
        assert_eq!(r.status(), 200, "{route}");
        let got: Value = r.json().await.unwrap();
        assert_eq!(got, expected_survey(file, "en", &[]), "{route} en");
        assert!(got.as_array().unwrap().len() > 20, "{route}");
        let first = &got[0];
        assert_eq!(first.as_object().unwrap().keys().collect::<Vec<_>>(), ["lang_code", "book_code", "book_name", "start_chapter", "start_chapter_verse_ref", "end_chapter", "end_chapter_verse_ref"]);
    }
    // a language whose USFM has names for some books: those books take the language's name, the others keep the guide's
    let nt: Value = get(&s, "/nt_survey_rg_passages/es-419").await.json().await.unwrap();
    assert_eq!(nt, expected_survey("en_rg_nt_survey.docx", "es-419", &[("mat", "Mateo"), ("gen", "Génesis")]));
    assert_eq!(nt[0]["book_name"], "Mateo");
    assert_eq!(nt[0]["lang_code"], "es-419");
    let ot: Value = get(&s, "/ot_survey_rg1_passages/es-419").await.json().await.unwrap();
    assert_eq!(ot[0]["book_name"], "Génesis");
    assert!(ot.as_array().unwrap().iter().any(|r| r["book_name"] == "Exodus"), "a book the language has no name for keeps the guide's");
}

#[tokio::test]
async fn the_verse_list_is_the_exhaustive_list_unique_sorted_and_localised() {
    let s = serve().await;
    let text = std::fs::read_to_string(repo_root().join("backend/passages/data/Spiritual_Terms_Evaluation_Exhaustive_Verse_List.txt")).unwrap();
    let want = serde_json::to_value(doc_passages::verse_list::exhaustive_verse_list(&text, "es-419", &[("mat".to_string(), "Mateo".to_string()), ("gen".to_string(), "Génesis".to_string())], &Compat::as_built()).unwrap()).unwrap();
    let got: Value = get(&s, "/passages/stet_verse_list/es-419").await.json().await.unwrap();
    assert_eq!(got, want);
    assert!(got.as_array().unwrap().len() > 1000);
}

#[tokio::test]
async fn a_missing_data_file_is_a_500_and_fixed_mode_validates_the_language_code() {
    let s = serve_with(PathBuf::from("/nonexistent"), doc_contract::Mode::AsBuilt, Compat::as_built()).await;
    let r = get(&s, "/nt_survey_rg_passages/en").await;
    assert_eq!(r.status(), 500);
    assert_eq!(r.text().await.unwrap(), "Internal Server Error");
    let fixed = serve_with(repo_root().join("backend/passages/data"), doc_contract::Mode::Fixed, Compat::as_built()).await;
    let r = get(&fixed, "/nt_survey_rg_passages/not%20a%20code").await;
    assert_eq!(r.status(), 422);
    assert_eq!(r.json::<Value>().await.unwrap()["status_code"], 10422);
    assert_eq!(get(&fixed, "/nt_survey_rg_passages/en").await.status(), 200);
}

#[tokio::test]
async fn the_served_document_is_the_contract_file_and_lists_exactly_the_routes() {
    let s = serve().await;
    let served: Value = get(&s, "/passages/openapi.json").await.json().await.unwrap();
    assert_eq!(served, serde_json::to_value(doc_passages_svc::openapi()).unwrap());
    let paths: Vec<&str> = served["paths"].as_object().unwrap().keys().map(String::as_str).collect();
    let mut want = vec!["/nt_survey_rg_passages/{lang_code}", "/ot_survey_rg1_passages/{lang_code}", "/ot_survey_rg2_passages/{lang_code}", "/ot_survey_rg3_passages/{lang_code}", "/ot_survey_rg4_passages/{lang_code}", "/passages/document_docx", "/passages/stet_verse_list/{lang_code}", "/passages/task_status/{task_id}"];
    want.sort_unstable();
    let mut got = paths.clone();
    got.sort_unstable();
    assert_eq!(got, want);
    // the checked-in contract is what the code generates (regenerate with `doc-jobd print-passages-openapi > contract/passages-openapi.json`)
    let file = std::fs::read_to_string(repo_root().join("platform-rs/contract/passages-openapi.json")).expect("platform-rs/contract/passages-openapi.json");
    let on_disk: Value = serde_json::from_str(&file).unwrap();
    assert_eq!(on_disk, served, "contract/passages-openapi.json is stale: regenerate it with `doc-jobd print-passages-openapi`");
}

#[tokio::test]
async fn the_languages_without_a_bible_are_the_ones_the_catalog_lists_with_no_usfm_type() {
    // pmy has tn, tq and tw but no Bible: the Passages document is still made (empty cells), and the page warns at selection; en and vi have a Bible
    let s = serve_with_catalog(NoBibleCatalog, repo_root().join("backend/passages/data"), doc_contract::Mode::AsBuilt, Compat::as_built()).await;
    let r = get(&s, "/passages/languages_without_bible").await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers().get("cache-control").and_then(|v| v.to_str().ok()), Some("public, max-age=300"));
    let v: Value = r.json().await.unwrap();
    let list: Vec<&str> = v["lang_codes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    assert!(list.contains(&"pmy"), "{list:?}");
    assert!(!list.contains(&"en") && !list.contains(&"vi"), "a language with a Bible is not listed: {list:?}");
    // the catalogue whose only language has a Bible lists none of them
    let s = serve().await;
    let v: Value = get(&s, "/passages/languages_without_bible").await.json().await.unwrap();
    assert!(!v["lang_codes"].as_array().unwrap().iter().any(|c| c == "es-419"), "{v}");
}

#[tokio::test]
async fn the_findings_of_a_document_are_summarised_per_code_and_language_and_a_missing_file_is_a_404() {
    let s = serve().await;
    // no file: the setting is off, the document is gone or the key is not ours: nothing for the page to show
    for key in ["gu_en_passages_0123456789abcdef", "..%2Fx", "a..b"] {
        assert_eq!(get(&s, &format!("/passages/findings/{key}")).await.status(), 404, "{key}");
    }
    // 60 verses missing in gu, one in en, a glued number of the source text and an empty-row note
    let mut list: Vec<Value> = (1..=60).map(|v| json!({"code": "verse_missing", "severity": "warning", "message": format!("Luke 3:{v} is not in the book"), "lang": "gu", "reference": format!("Luke 3:{v}")})).collect();
    list.push(json!({"code": "verse_missing", "severity": "warning", "message": "Luke 9:1 is not in the book", "lang": "en", "reference": "Luke 9:1"}));
    list.push(json!({"code": "verse-number-glued", "severity": "warning", "origin": "source", "count": 2, "book": "jud", "message": "m", "samples": []}));
    std::fs::write(s._dir.path().join("gu_en_passages_0123456789abcdef.findings.json"), serde_json::to_vec(&list).unwrap()).unwrap();
    let r = get(&s, "/passages/findings/gu_en_passages_0123456789abcdef").await;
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
    assert_eq!(get(&s, "/passages/findings/broken").await.status(), 404);
}
