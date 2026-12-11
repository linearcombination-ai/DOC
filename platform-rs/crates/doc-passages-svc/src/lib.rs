//! doc-passages-svc: the Passages web service. The routes of DOC's FastAPI Passages router (`backend/passages/entrypoints/routes.py`), with the same paths, request
//! and response shapes and status codes, over the Rust platform:
//!
//! | route | what |
//! |---|---|
//! | `POST /passages/document_docx` | validates the request like DOC's pydantic model, queues the job `passages.docx`, answers `{"task_id"}` |
//! | `GET /passages/task_status/{task_id}` | the job's state (`PENDING`, the progress strings, `SUCCESS` with the key as `result`, `FAILURE`), as DOC's task status |
//! | `GET /nt_survey_rg_passages/{lang_code}`, `GET /ot_survey_rg{1..4}_passages/{lang_code}` | the Reviewer's Guide passages with the language's book names |
//! | `GET /passages/stet_verse_list/{lang_code}` | the exhaustive verse list, localised |
//! | `GET /passages/languages_without_bible` | the codes of the languages the catalog lists with no Bible text, for the page's early warning (not in the OpenAPI contract, like STET's; one function for both: `doc_jobs::api::languages_without_bible`) |
//! | `GET /passages/findings/{key}` | the summary of the document's findings file (`<key>.findings.json`): one entry per code and language (not per passage) with a count and a few examples, for the note under the download link; `404` when there is no file (`DOC_FINDINGS` off). Not in the OpenAPI contract; one function for STET and Passages (`doc_jobs::api::findings_summary`) |
//!
//! The language list, the book list for a language and the chapter counts the Passages page uses are DOC's own read routes (`doc-shell`); this service does not
//! repeat them. The five survey routes and the verse list are fast reads: the bundled files are parsed once (and again when they change), no clone and no worker.
//!
//! A shell crate: the api process of `doc-jobd` merges [`routes`] into its router; [`openapi`] is the service's own OpenAPI document (`contract/passages-openapi.json`,
//! served at `/passages/openapi.json`; DOC's own document is unchanged).

pub mod data;
pub mod validate;
pub mod wire;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json, Router};
use doc_app::{App, AppError};
use doc_contract::error::{DetailBody, ErrorKind, UnavailableBody, ValidationBody};
use doc_contract::jobs::{ApiProblem, TaskCreated, TaskStatusBody};
use doc_contract::validate::LangCode;
use doc_contract::Mode;
use doc_jobs::api::{new_task_id, RequestId};
use doc_jobs::model::JobView;
use doc_jobs::output::Dirs;
use doc_jobs::store::{JobStore, NewJob};
use doc_passages::model::BibleReference;
use doc_passages::verse_list::exhaustive_verse_list;
use doc_passages::{passages_key, Compat};
use doc_ports::{Acquirer, Catalog};
use serde_json::{json, Value};
use tracing::{info, warn};
use utoipa::OpenApi;

use crate::data::Data;
use crate::wire::{BibleReferenceBody, BibleReferenceWithAvailabilityBody, PassagesDocumentRequestBody};

/// The job kind of the Passages document (the worker's `doc_passages_handler::KIND_PASSAGES`).
pub const KIND_PASSAGES: &str = "passages.docx";

/// Largest request body (bytes). A request carries up to a few hundred passages of about 250 bytes each; DOC's FastAPI reads any size, the service's own
/// document-request limit (64 KiB) would refuse the whole New Testament survey (about 270 passages with their availability flags).
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug)]
pub struct PassagesSvcConfig {
    /// `DOC_PASSAGES_DIR`: holds `en_rg/` (the five surveys) and the exhaustive verse list.
    pub data_dir: PathBuf,
    /// The flag set (`DOC_PASSAGES_MODE`, `DOC_PASSAGES_COMPAT`): the key of the request and the verse list's sort depend on it, as the worker's do.
    pub compat: Compat,
    /// The mode of the DOC shell (`DOC_SHELL_MODE`): `as_built` takes any language code, `fixed` validates it.
    pub mode: Mode,
    /// How long an identical request in flight is joined instead of queued again (the job store's in-flight window).
    pub in_flight_ttl: Duration,
    pub output_dir: PathBuf,
    /// Free space the output filesystem must keep; below it new jobs get a typed 503 (DOC's own guard).
    pub min_free_bytes: u64,
}

pub struct PassagesSvc<C: Catalog, A: Acquirer, S: JobStore> {
    pub app: Arc<App<C, A>>,
    pub store: Arc<S>,
    pub cfg: PassagesSvcConfig,
    data: Arc<Data>,
}

impl<C: Catalog, A: Acquirer, S: JobStore> PassagesSvc<C, A, S> {
    pub fn new(app: Arc<App<C, A>>, store: Arc<S>, cfg: PassagesSvcConfig) -> PassagesSvc<C, A, S> {
        let data = Arc::new(Data::new(cfg.data_dir.clone()));
        PassagesSvc { app, store, cfg, data }
    }
}

// ------------------------------------------------------------------ the responses

fn validation_response(message: String) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY, Json(ValidationBody::new(message))).into_response()
}

fn detail(status: StatusCode, msg: &str, code: &str, retryable: bool) -> Response {
    let mut r = (status, Json(json!({"detail": msg, "code": code, "retryable": retryable}))).into_response();
    if retryable {
        r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
    }
    r
}

/// Starlette's body for an unhandled exception.
fn internal_error() -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Json(DetailBody { detail: "Not Found".into() })).into_response()
}

fn app_error(e: AppError) -> Response {
    match e {
        AppError::Catalog(c) => {
            let kind = match &c {
                doc_ports::CatalogError::Malformed { .. } => ErrorKind::CatalogMalformed,
                doc_ports::CatalogError::DeadlineExceeded { .. } => ErrorKind::DeadlineExceeded,
                doc_ports::CatalogError::Unavailable { .. } => ErrorKind::CatalogUnavailable,
            };
            let mut resp = (StatusCode::SERVICE_UNAVAILABLE, Json(UnavailableBody { kind, message: c.to_string(), retryable: c.retryable() })).into_response();
            resp.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
            resp
        }
        AppError::Internal(_) => internal_error(),
    }
}

// ------------------------------------------------------------------ POST /passages/document_docx

/// Queue the Passages Word document.
#[utoipa::path(post, path = "/passages/document_docx", tag = "passages",
    request_body = PassagesDocumentRequestBody,
    responses(
        (status = 200, description = "the job was queued (or joined a job already running for the same request: header `X-Doc-Coalesced: true`); poll `/passages/task_status/{task_id}`", body = TaskCreated),
        (status = 422, description = "the body is not a Passages document request", body = ValidationBody),
        (status = 503, description = "the queue is down or the disk is full (retryable)", body = ApiProblem)))]
async fn document_docx<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Extension(rid): Extension<RequestId>, body: Bytes) -> Response {
    let raw: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => {
            let p = validate::Problem { kind: "json_invalid", loc: vec![validate::Loc::Key("body".into()), validate::Loc::Index(e.column().saturating_sub(1))], msg: "JSON decode error".into(), input: json!({}) };
            return validation_response(validate::message(&[p]));
        }
    };
    let validated = match validate::validate(&raw) {
        Ok(v) => v,
        Err(problems) => return validation_response(validate::message(&problems)),
    };
    let key = passages_key(&validated.request, &svc.cfg.compat);
    // the job's payload: the request as the worker reads it, with the address beside it (the address is not part of the model or of the key)
    let mut payload = match serde_json::to_value(&validated.request) {
        Ok(v) => v,
        Err(_) => return internal_error(),
    };
    if let Some(map) = payload.as_object_mut() {
        map.insert("email_address".to_string(), validated.email.as_ref().map_or(Value::Null, |e| Value::String(e.clone())));
    }
    // Disk guard: refuse new work, with a retryable answer, while the output filesystem is nearly full.
    let free = Dirs::new(svc.cfg.output_dir.clone()).free_bytes();
    if free.is_some_and(|f| f < svc.cfg.min_free_bytes) {
        warn!(request_id = %rid.0, free_mb = free.unwrap_or(0) / 1_048_576, "refusing a request: the output filesystem is nearly full");
        return detail(StatusCode::SERVICE_UNAVAILABLE, "The server is short of disk space for new documents; please try again shortly.", "disk_space_low", true);
    }
    // Two requests for the same document coalesce while one is running; a different address is a different job (each person asked to be mailed).
    let dedup_key = format!("{KIND_PASSAGES}:{key}:{}", validated.email.as_deref().unwrap_or(""));
    let job = NewJob { task_id: new_task_id(), dedup_key, kind: KIND_PASSAGES.to_string(), payload: payload.to_string(), request_id: rid.0.clone() };
    match svc.store.enqueue(job, svc.cfg.in_flight_ttl).await {
        Ok(e) => {
            info!(request_id = %rid.0, task_id = %e.task_id, key = %key, kind = KIND_PASSAGES, coalesced = e.coalesced, "passages document request accepted");
            let mut r = Json(TaskCreated { task_id: e.task_id }).into_response();
            if e.coalesced {
                r.headers_mut().insert("x-doc-coalesced", HeaderValue::from_static("true"));
            }
            r
        }
        Err(e) => {
            warn!(request_id = %rid.0, error = %e, "queue unavailable at enqueue");
            detail(StatusCode::SERVICE_UNAVAILABLE, "The job queue is unavailable; please try again in a moment.", "queue_unavailable", true)
        }
    }
}

// ------------------------------------------------------------------ GET /passages/task_status/{task_id}

/// The state of a Passages document job.
#[utoipa::path(get, path = "/passages/task_status/{task_id}", tag = "passages",
    params(("task_id" = String, Path, description = "the id `POST /passages/document_docx` answered")),
    responses(
        (status = 200, description = "`PENDING` (also for an id nobody knows), then the progress strings, then `SUCCESS` with the document key as `result` (the file is `passages_<key>.docx`) or `FAILURE`", body = TaskStatusBody),
        (status = 503, description = "the queue is down; keep polling", body = ApiProblem)))]
async fn task_status<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Path(id): Path<String>) -> Response {
    match svc.store.status(&id).await {
        // Celery reports PENDING for an id it has never heard of; so does this.
        Ok(None) => Json(json!({"state": doc_jobs::model::PENDING})).into_response(),
        Ok(Some(view)) => Json(JobView::body(&view)).into_response(),
        Err(e) => {
            warn!(error = %e, "queue unavailable at status");
            detail(StatusCode::SERVICE_UNAVAILABLE, "The job queue is unavailable; please keep polling.", "queue_unavailable", true)
        }
    }
}

// ------------------------------------------------------------------ the fast reads

/// The language code of a path, as the DOC shell takes it: `as_built` takes any, `fixed` validates (422).
#[allow(clippy::result_large_err)] // the Err is the ready-made HTTP response, returned at once by the handler
fn lang_param(raw: &str, mode: Mode) -> Result<String, Response> {
    if raw.contains('/') {
        return Err(not_found());
    }
    match mode {
        #[cfg(feature = "python-parity")]
        Mode::AsBuilt => Ok(raw.to_string()),
        Mode::Fixed => LangCode::parse(raw, "lang_code").map(|l| l.as_str().to_string()).map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, Json(e.body())).into_response()),
    }
}

/// The language's book names from its USFM sources (`book_codes_for_lang_from_usfm_only`), the localisation of every list.
async fn usfm_books<C: Catalog, A: Acquirer, S: JobStore>(svc: &PassagesSvc<C, A, S>, lang: &str) -> Result<Vec<(String, String)>, Response> {
    match svc.app.book_codes_for_lang(lang, true, svc.cfg.mode).await {
        Ok(o) => Ok(o.value.into_iter().map(|b| (b.0, b.1)).collect()),
        Err(e) => Err(app_error(e)),
    }
}

async fn survey<C: Catalog, A: Acquirer, S: JobStore>(svc: Arc<PassagesSvc<C, A, S>>, key: &'static str, lang: String) -> Response {
    let lang = match lang_param(&lang, svc.cfg.mode) {
        Ok(l) => l,
        Err(r) => return r,
    };
    let data = svc.data.clone();
    let refs = match tokio::task::spawn_blocking(move || data.survey(key)).await {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => {
            tracing::error!(survey = key, error = %e, "cannot read the Reviewer's Guide");
            return internal_error();
        }
        Err(e) => {
            tracing::error!(survey = key, error = %e, "the survey task failed");
            return internal_error();
        }
    };
    let books = match usfm_books(&svc, &lang).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let localized: Vec<BibleReference> = doc_passages::rg::localize((*refs).clone(), &lang, &books);
    Json(localized).into_response()
}

/// The passages of the New Testament Survey Reviewer's Guide, with the language's book names.
#[utoipa::path(get, path = "/nt_survey_rg_passages/{lang_code}", tag = "passages",
    params(("lang_code" = String, Path, description = "language code")),
    responses(
        (status = 200, description = "the passages of the New Testament Survey Reviewer's Guide, with the language's book names", body = Vec<BibleReferenceBody>),
        (status = 422, description = "invalid language code (fixed mode)", body = ValidationBody),
        (status = 503, description = "data API unavailable (fixed mode)", body = UnavailableBody)))]
async fn nt_survey_rg_passages<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Path(lang): Path<String>) -> Response {
    survey(svc, "nt", lang).await
}

/// The passages of the OT Survey Reviewer's Guide 1 (Genesis to Deuteronomy).
#[utoipa::path(get, path = "/ot_survey_rg1_passages/{lang_code}", tag = "passages",
    params(("lang_code" = String, Path, description = "language code")),
    responses(
        (status = 200, description = "the passages of the OT Survey Reviewer's Guide 1 (Genesis to Deuteronomy)", body = Vec<BibleReferenceBody>),
        (status = 422, description = "invalid language code (fixed mode)", body = ValidationBody),
        (status = 503, description = "data API unavailable (fixed mode)", body = UnavailableBody)))]
async fn ot_survey_rg1_passages<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Path(lang): Path<String>) -> Response {
    survey(svc, "ot_rg1", lang).await
}

/// The passages of the OT Survey Reviewer's Guide 2 (Joshua to Esther).
#[utoipa::path(get, path = "/ot_survey_rg2_passages/{lang_code}", tag = "passages",
    params(("lang_code" = String, Path, description = "language code")),
    responses(
        (status = 200, description = "the passages of the OT Survey Reviewer's Guide 2 (Joshua to Esther)", body = Vec<BibleReferenceBody>),
        (status = 422, description = "invalid language code (fixed mode)", body = ValidationBody),
        (status = 503, description = "data API unavailable (fixed mode)", body = UnavailableBody)))]
async fn ot_survey_rg2_passages<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Path(lang): Path<String>) -> Response {
    survey(svc, "ot_rg2", lang).await
}

/// The passages of the OT Survey Reviewer's Guide 3 (Job to Song of Songs).
#[utoipa::path(get, path = "/ot_survey_rg3_passages/{lang_code}", tag = "passages",
    params(("lang_code" = String, Path, description = "language code")),
    responses(
        (status = 200, description = "the passages of the OT Survey Reviewer's Guide 3 (Job to Song of Songs)", body = Vec<BibleReferenceBody>),
        (status = 422, description = "invalid language code (fixed mode)", body = ValidationBody),
        (status = 503, description = "data API unavailable (fixed mode)", body = UnavailableBody)))]
async fn ot_survey_rg3_passages<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Path(lang): Path<String>) -> Response {
    survey(svc, "ot_rg3", lang).await
}

/// The passages of the OT Survey Reviewer's Guide 4 (Isaiah to Malachi).
#[utoipa::path(get, path = "/ot_survey_rg4_passages/{lang_code}", tag = "passages",
    params(("lang_code" = String, Path, description = "language code")),
    responses(
        (status = 200, description = "the passages of the OT Survey Reviewer's Guide 4 (Isaiah to Malachi)", body = Vec<BibleReferenceBody>),
        (status = 422, description = "invalid language code (fixed mode)", body = ValidationBody),
        (status = 503, description = "data API unavailable (fixed mode)", body = UnavailableBody)))]
async fn ot_survey_rg4_passages<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Path(lang): Path<String>) -> Response {
    survey(svc, "ot_rg4", lang).await
}

/// The languages with no Bible text in the catalog, for the page's early warning: `{"lang_codes": ["pmy", ...]}` (sorted). Not a block: Passages still builds the document for such a language (empty
/// cells, a note at the top, a warning in the file). One implementation for STET and Passages: `doc_jobs::api::languages_without_bible`. Not in the OpenAPI contract (STET's is not either).
async fn languages_without_bible<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>) -> Response {
    match doc_jobs::api::languages_without_bible(&svc.app).await {
        Ok(r) => r,
        Err(e) => app_error(e),
    }
}

/// The summary of a document's findings, for the page's note: the list the file holds with the per-occurrence records merged into one entry per code and language (not per passage),
/// each with a count and up to ten places. One implementation for STET and Passages: `doc_jobs::api::findings_summary`. Not in the OpenAPI contract.
async fn findings<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Path(key): Path<String>) -> Response {
    doc_jobs::api::findings_summary(&svc.cfg.output_dir, &key).await
}

/// The exhaustive verse list (the STET passages), with the language's book names.
#[utoipa::path(get, path = "/passages/stet_verse_list/{lang_code}", tag = "passages",
    params(("lang_code" = String, Path, description = "language code")),
    responses(
        (status = 200, description = "the unique passages of the list, sorted by book, chapter and verse, with the language's book names", body = Vec<BibleReferenceBody>),
        (status = 422, description = "invalid language code (fixed mode)", body = ValidationBody),
        (status = 503, description = "data API unavailable (fixed mode)", body = UnavailableBody)))]
async fn stet_verse_list<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<PassagesSvc<C, A, S>>>, Path(lang): Path<String>) -> Response {
    let lang = match lang_param(&lang, svc.cfg.mode) {
        Ok(l) => l,
        Err(r) => return r,
    };
    let data = svc.data.clone();
    let text = match tokio::task::spawn_blocking(move || data.verse_list_text()).await {
        Ok(Ok(t)) => t,
        Ok(Err(e)) => {
            tracing::error!(error = %e, "cannot read the exhaustive verse list");
            return internal_error();
        }
        Err(_) => return internal_error(),
    };
    let books = match usfm_books(&svc, &lang).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let compat = svc.cfg.compat;
    let lang2 = lang.clone();
    match tokio::task::spawn_blocking(move || exhaustive_verse_list(&text, &lang2, &books, &compat)).await {
        Ok(Ok(list)) => Json(list).into_response(),
        Ok(Err(e)) => {
            tracing::error!(error = e.0, "the exhaustive verse list could not be parsed");
            internal_error()
        }
        Err(_) => internal_error(),
    }
}

// ------------------------------------------------------------------ the router and the document

/// The service's OpenAPI document (served at `/passages/openapi.json`; checked in as `contract/passages-openapi.json`).
#[derive(OpenApi)]
#[openapi(
    info(title = "DOC Passages", version = "0.0.4", description = "The Passages service: the document request and its status, the Reviewer's Guide passages and the exhaustive verse list. The language list, the books of a language and the chapter counts are DOC's own routes (openapi.json of the DOC service)."),
    paths(document_docx, task_status, nt_survey_rg_passages, ot_survey_rg1_passages, ot_survey_rg2_passages, ot_survey_rg3_passages, ot_survey_rg4_passages, stet_verse_list),
    components(schemas(PassagesDocumentRequestBody, BibleReferenceWithAvailabilityBody, BibleReferenceBody, TaskCreated, TaskStatusBody, ApiProblem, ValidationBody, UnavailableBody, ErrorKind)),
    tags((name = "passages", description = "Passages"))
)]
pub struct PassagesApiDoc;

pub fn openapi() -> utoipa::openapi::OpenApi {
    PassagesApiDoc::openapi()
}

/// The routes, for the api process to merge into its router (inside its CORS, tracing and request-id layers).
pub fn routes<C: Catalog, A: Acquirer, S: JobStore>(svc: Arc<PassagesSvc<C, A, S>>) -> Router {
    let doc = openapi();
    Router::new()
        .route("/passages/document_docx", axum::routing::post(document_docx::<C, A, S>).layer(DefaultBodyLimit::max(MAX_BODY_BYTES)))
        .route("/passages/task_status/{task_id}", get(task_status::<C, A, S>))
        .route("/passages/stet_verse_list/{lang_code}", get(stet_verse_list::<C, A, S>))
        .route("/passages/languages_without_bible", get(languages_without_bible::<C, A, S>))
        .route("/passages/findings/{key}", get(findings::<C, A, S>))
        .route("/nt_survey_rg_passages/{lang_code}", get(nt_survey_rg_passages::<C, A, S>))
        .route("/ot_survey_rg1_passages/{lang_code}", get(ot_survey_rg1_passages::<C, A, S>))
        .route("/ot_survey_rg2_passages/{lang_code}", get(ot_survey_rg2_passages::<C, A, S>))
        .route("/ot_survey_rg3_passages/{lang_code}", get(ot_survey_rg3_passages::<C, A, S>))
        .route("/ot_survey_rg4_passages/{lang_code}", get(ot_survey_rg4_passages::<C, A, S>))
        .route("/passages/openapi.json", get(move || {
            let doc = doc.clone();
            async move { Json(doc) }
        }))
        .with_state(svc)
}
