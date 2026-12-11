//! doc-stet-svc: the STET web service. The routes of DOC's FastAPI STET router (`backend/stet/entrypoints/routes.py`), with the same paths, request and response shapes
//! and status codes, over the Rust platform:
//!
//! | route | what |
//! |---|---|
//! | `GET /stet/source_languages` | the languages that have a source Word file (`stet_<code>.docx`); on the production domain (header `x-is-production: true`, which the browser sets when its host is the production domain) only `en`, `es-419` and `pt-br`, and only those whose file has a fourth column |
//! | `GET /stet/target_languages/{lang0_code}` | every language with USFM except the source language |
//! | `GET /stet/languages_without_bible` | the codes of the languages the catalog lists with no USFM resource type (no Bible text): a STET document cannot be made with one (`no_usfm_resource`); the page asks once and warns at selection. Not part of DOC's Python API, and not in the OpenAPI document (a plain `{"lang_codes": [...]}`) |
//! | `GET /stet/findings/{key}` | the summary of the document's findings file (`<key>.findings.json`): one entry per code and language with a count and a few examples, for the note under the download link; `404` when there is no file (`DOC_FINDINGS` off). Not in the OpenAPI document (a plain list, one function for STET and Passages: `doc_jobs::api::findings_summary`) |
//! | `POST /stet/documents_docx` | validates the request like DOC's pydantic model, queues the job `stet.docx`, answers `{"task_id"}` |
//! | `GET /stet/task_status/{task_id}` | the job's state (`PENDING`, the progress strings, `SUCCESS` with the key as `result`, `FAILURE`), as DOC's task status |
//!
//! Both language lists are DOC's language list (the one `GET /language_codes_and_names` serves, from the catalog) less the languages STET filters out as having no NT USFM
//! (`LANG_CODES_WITH_NO_NT_USFM`: `ru`), in the same order (sorted by display name). The source list reads the Word files once (and again when a file changes).
//!
//! A shell crate: the api process of `doc-jobd` merges [`routes`] into its router; [`openapi`] is the service's own OpenAPI document (`contract/stet-openapi.json`, served at
//! `/stet/openapi.json`; DOC's own document is unchanged).

pub mod sources;
pub mod validate;
pub mod wire;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json, Router};
use doc_app::{App, AppError};
use doc_contract::error::{ErrorKind, UnavailableBody, ValidationBody};
use doc_contract::jobs::{ApiProblem, TaskCreated, TaskStatusBody};
use doc_contract::wire::LanguageEntry;
use doc_contract::Mode;
use doc_jobs::api::{new_task_id, RequestId};
use doc_jobs::model::JobView;
use doc_jobs::output::Dirs;
use doc_jobs::store::{JobStore, NewJob};
use doc_ports::{Acquirer, Catalog};
use doc_stet::{stet_key, Compat};
use serde_json::{json, Value};
use tracing::{info, warn};
use utoipa::OpenApi;

use crate::sources::Sources;
use crate::wire::StetDocumentRequestBody;

/// The job kind of the STET document (the worker's `doc_stet_handler::KIND_STET`).
pub const KIND_STET: &str = "stet.docx";

/// DOC's `_PRODUCTION_LANG_CODES`: the languages the production site offers as source.
pub const PRODUCTION_LANG_CODES: [&str; 3] = ["en", "es-419", "pt-br"];

/// DOC's `LANG_CODES_WITH_NO_NT_USFM`: languages with OT but no NT USFM, left out of both lists so a document is never made with no scripture.
pub const LANG_CODES_WITH_NO_NT_USFM: [&str; 1] = ["ru"];

/// Largest request body (bytes): a request is a few hundred bytes; DOC's service limit is 64 KiB.
pub const MAX_BODY_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug)]
pub struct StetSvcConfig {
    /// DOC's `STET_DIR` (`DOC_STET_DIR`): where `stet_<lang>.docx` lives.
    pub stet_dir: PathBuf,
    /// The flag set (`DOC_STET_MODE`, `DOC_STET_COMPAT`): the key of the request depends on it, as the worker's does.
    pub compat: Compat,
    /// The mode of the DOC shell (`DOC_SHELL_MODE`), which the language list follows.
    pub mode: Mode,
    /// How long an identical request in flight is joined instead of queued again (the job store's in-flight window).
    pub in_flight_ttl: Duration,
    pub output_dir: PathBuf,
    /// Free space the output filesystem must keep; below it new jobs get a typed 503 (DOC's own guard).
    pub min_free_bytes: u64,
}

pub struct StetSvc<C: Catalog, A: Acquirer, S: JobStore> {
    pub app: Arc<App<C, A>>,
    pub store: Arc<S>,
    pub cfg: StetSvcConfig,
    sources: Arc<Sources>,
}

impl<C: Catalog, A: Acquirer, S: JobStore> StetSvc<C, A, S> {
    pub fn new(app: Arc<App<C, A>>, store: Arc<S>, cfg: StetSvcConfig) -> StetSvc<C, A, S> {
        let sources = Arc::new(Sources::new(cfg.stet_dir.clone()));
        StetSvc { app, store, cfg, sources }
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

/// DOC's `lang_codes_and_names_having_usfm`: the language list without the languages that have no NT USFM.
async fn languages_having_usfm<C: Catalog, A: Acquirer, S: JobStore>(svc: &StetSvc<C, A, S>) -> Result<Vec<LanguageEntry>, Response> {
    match svc.app.languages(svc.cfg.mode).await {
        Ok(o) => Ok(o.value.into_iter().filter(|l| !LANG_CODES_WITH_NO_NT_USFM.contains(&l.0.as_str())).collect()),
        Err(e) => Err(app_error(e)),
    }
}

// ------------------------------------------------------------------ GET /stet/source_languages

/// The source languages.
#[utoipa::path(get, path = "/stet/source_languages", tag = "stet",
    params(("x-is-production" = Option<String>, Header, description = "`true` on the production site: only `en`, `es-419` and `pt-br`, and only those whose source file has a fourth column")),
    responses(
        (status = 200, description = "`[code, \"national (english)\", is_gateway]` for each language that has a source file (and, in production, passes the filter), sorted by display name", body = Vec<LanguageEntry>),
        (status = 503, description = "data API unavailable", body = UnavailableBody)))]
async fn source_languages<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<StetSvc<C, A, S>>>, headers: HeaderMap) -> Response {
    let is_production = headers.get("x-is-production").and_then(|v| v.to_str().ok()) == Some("true");
    let sources = svc.sources.clone();
    let found = match tokio::task::spawn_blocking(move || sources.scan(is_production)).await {
        Ok(Ok(f)) => f,
        Ok(Err(e)) => {
            tracing::error!(error = %e, "cannot read the STET source files");
            return internal_error();
        }
        Err(_) => return internal_error(),
    };
    let all = match languages_having_usfm(&svc).await {
        Ok(l) => l,
        Err(r) => return r,
    };
    let languages: Vec<LanguageEntry> = all
        .into_iter()
        .filter(|l| {
            if is_production {
                PRODUCTION_LANG_CODES.contains(&l.0.as_str()) && found.iter().any(|s| s.ietf_code == l.0 && s.has_fourth_column)
            } else {
                found.iter().any(|s| s.ietf_code == l.0)
            }
        })
        .collect();
    Json(languages).into_response()
}

// ------------------------------------------------------------------ GET /stet/languages_without_bible

/// The languages with no Bible text in the catalog, for the page's early warning: `{"lang_codes": ["pmy", ...]}` (sorted). One implementation for STET and Passages: `doc_jobs::api::languages_without_bible`.
async fn languages_without_bible<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<StetSvc<C, A, S>>>) -> Response {
    match doc_jobs::api::languages_without_bible(&svc.app).await {
        Ok(r) => r,
        Err(e) => app_error(e),
    }
}

// ------------------------------------------------------------------ GET /stet/findings/{key}

/// The summary of a document's findings, for the page's note: the same list the file holds with the per-occurrence records merged into one entry per code and language (a count
/// and up to ten places). One implementation for STET and Passages: `doc_jobs::api::findings_summary`.
async fn findings<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<StetSvc<C, A, S>>>, Path(key): Path<String>) -> Response {
    doc_jobs::api::findings_summary(&svc.cfg.output_dir, &key).await
}

// ------------------------------------------------------------------ GET /stet/target_languages/{lang0_code}

/// The target languages for a source language.
#[utoipa::path(get, path = "/stet/target_languages/{lang0_code}", tag = "stet",
    params(("lang0_code" = String, Path, description = "the source language, left out of the list")),
    responses(
        (status = 200, description = "`[code, \"national (english)\", is_gateway]` for every language with USFM except the source language, sorted by display name", body = Vec<LanguageEntry>),
        (status = 503, description = "data API unavailable", body = UnavailableBody)))]
async fn target_languages<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<StetSvc<C, A, S>>>, Path(lang0): Path<String>) -> Response {
    match languages_having_usfm(&svc).await {
        Ok(all) => Json(all.into_iter().filter(|l| l.0 != lang0).collect::<Vec<_>>()).into_response(),
        Err(r) => r,
    }
}

// ------------------------------------------------------------------ POST /stet/documents_docx

/// Queue the STET Word document.
#[utoipa::path(post, path = "/stet/documents_docx", tag = "stet",
    request_body = StetDocumentRequestBody,
    responses(
        (status = 200, description = "the job was queued (or joined a job already running for the same request: header `X-Doc-Coalesced: true`); poll `/stet/task_status/{task_id}`", body = TaskCreated),
        (status = 422, description = "the body is not a STET document request", body = ValidationBody),
        (status = 503, description = "the queue is down or the disk is full (retryable)", body = ApiProblem)))]
async fn documents_docx<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<StetSvc<C, A, S>>>, Extension(rid): Extension<RequestId>, body: Bytes) -> Response {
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
    let key = stet_key(&validated.request, &svc.cfg.compat);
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
    let dedup_key = format!("{KIND_STET}:{key}:{}", validated.email.as_deref().unwrap_or(""));
    let job = NewJob { task_id: new_task_id(), dedup_key, kind: KIND_STET.to_string(), payload: payload.to_string(), request_id: rid.0.clone() };
    match svc.store.enqueue(job, svc.cfg.in_flight_ttl).await {
        Ok(e) => {
            info!(request_id = %rid.0, task_id = %e.task_id, key = %key, kind = KIND_STET, coalesced = e.coalesced, "stet document request accepted");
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

// ------------------------------------------------------------------ GET /stet/task_status/{task_id}

/// The state of a STET document job.
#[utoipa::path(get, path = "/stet/task_status/{task_id}", tag = "stet",
    params(("task_id" = String, Path, description = "the id `POST /stet/documents_docx` answered")),
    responses(
        (status = 200, description = "`PENDING` (also for an id nobody knows), then the progress strings, then `SUCCESS` with the document key as `result` (the file is `<key>.docx`) or `FAILURE`", body = TaskStatusBody),
        (status = 503, description = "the queue is down; keep polling", body = ApiProblem)))]
async fn task_status<C: Catalog, A: Acquirer, S: JobStore>(State(svc): State<Arc<StetSvc<C, A, S>>>, Path(id): Path<String>) -> Response {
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

// ------------------------------------------------------------------ the router and the document

/// The service's OpenAPI document (served at `/stet/openapi.json`; checked in as `contract/stet-openapi.json`).
#[derive(OpenApi)]
#[openapi(
    info(title = "DOC STET", version = "0.0.4", description = "The STET service: the source and target language lists, the document request and its status. The language list of the DOC service (`/language_codes_and_names`) is the source of both lists."),
    paths(source_languages, target_languages, documents_docx, task_status),
    components(schemas(StetDocumentRequestBody, LanguageEntry, TaskCreated, TaskStatusBody, ApiProblem, ValidationBody, UnavailableBody, ErrorKind)),
    tags((name = "stet", description = "STET"))
)]
pub struct StetApiDoc;

pub fn openapi() -> utoipa::openapi::OpenApi {
    StetApiDoc::openapi()
}

/// The routes, for the api process to merge into its router (inside its CORS, tracing and request-id layers).
pub fn routes<C: Catalog, A: Acquirer, S: JobStore>(svc: Arc<StetSvc<C, A, S>>) -> Router {
    let doc = openapi();
    Router::new()
        .route("/stet/source_languages", get(source_languages::<C, A, S>))
        .route("/stet/target_languages/{lang0_code}", get(target_languages::<C, A, S>))
        .route("/stet/languages_without_bible", get(languages_without_bible::<C, A, S>))
        .route("/stet/findings/{key}", get(findings::<C, A, S>))
        .route("/stet/documents_docx", axum::routing::post(documents_docx::<C, A, S>).layer(DefaultBodyLimit::max(MAX_BODY_BYTES)))
        .route("/stet/task_status/{task_id}", get(task_status::<C, A, S>))
        .route("/stet/openapi.json", get(move || {
            let doc = doc.clone();
            async move { Json(doc) }
        }))
        .with_state(svc)
}

