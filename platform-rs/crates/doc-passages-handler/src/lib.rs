//! The handler of the job kind `passages.docx`. The flow is DOC's `generate_docx_document` for Passages, as stages with the legacy progress strings:
//! parse the request, answer from the cache when the document is fresh, locate the USFM repositories in the catalog, clone them, read the USFM (not repaired: its defects are findings),
//! build the passages with the core (`doc-passages`), write the Word document (`docx`, over `doc-wordtable`) and send it by email when the request has an address.
//!
//! **Output**: `passages_<key>.docx` (the name DOC's Python gives it) with `<key>.job.json` (the [`PassagesDocJob`]: paragraphs, runs, keep-together plan, the
//! resolved flag set) and `<key>.findings.json`, all in the worker's output directory. The job's result string is the key, as for DOC's documents.
//! **Cache**: a document younger than the caching period is served again, not rebuilt. **Email** (stage 3b, the captain's call; Python sent none on a cache hit):
//! it is sent whenever the request has an address, whether the document is made or served from the cache. It is DOC's task-idempotent step
//! (`doc_jobs::email`): at most once per *task*, so a retry or a redelivery of one job never sends twice, while another request for the same cached document
//! (another task) sends again, which is what the person asked for. A retry after a refused send finds the document (fresh) and goes through the same step.

pub mod docx;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use doc_app::App;
use doc_contract::Mode;
use doc_jobs::clock::Clock;
use doc_jobs::email::{self, Delivery, EmailConfig, Mail};
use doc_jobs::model::{JobError, Progress};
use doc_jobs::output::{write_atomic, Dirs};
use doc_jobs::pipeline::{find_usfm, UsfmFound};
use doc_jobs::runner::{Handler, JobCtx};
use doc_jobs::scheme_findings;
use doc_jobs::seam::validate_docx_file;
use doc_jobs::store::JobStore;
use doc_lookup::locator::{self, RepoRef};
use doc_lookup::reader::{RepoReader, Workspace};
use doc_passages::model::BibleReferenceWithAvailability;
use doc_passages::{build, build_job_with, passages_key_with, plan_language, Compat, Finding, LangInput, NowParts, PassagesRequest, Severity};
use doc_ports::{Acquirer, Catalog, Deadline, RepoRequest};
use doc_verse::BookVerses;
use serde_json::{json, Value};
use tracing::info;

pub const KIND_PASSAGES: &str = "passages.docx";
const DOCX_MIME: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

#[derive(Clone, Debug)]
pub struct PassagesConfig {
    pub dirs: Dirs,
    /// `ASSET_CACHING_PERIOD`: a job file younger than this is served again, not rebuilt.
    pub fresh_for: Duration,
    pub locate: Duration,
    pub provision: Duration,
    /// The resolved flag set (`DOC_PASSAGES_MODE`, `DOC_PASSAGES_COMPAT`); `fixed` (the product's set) unless the operator says otherwise.
    pub compat: Compat,
    pub clock: Clock,
    /// DOC's `SEND_EMAIL` and SMTP settings; `None` sends nothing.
    pub email: Option<EmailConfig>,
    pub email_body_template: Option<PathBuf>,
    /// What resolves the label language of each language of a request: the shipped catalogs in every process; a test gives one with a fixture language.
    pub labeler: doc_l10n::Labeler,
    /// The findings setting (`DOC_FINDINGS`, on by default): off writes no `<key>.findings.json` (the documents are the same either way: Passages and STET documents carry no
    /// in-document note about their sources; the in-document notes are for DOC's Bible documents).
    pub findings: bool,
}

pub struct PassagesHandler<C: Catalog, A: Acquirer, S: JobStore> {
    pub app: Arc<App<C, A>>,
    /// The job store: the email step claims its once-per-task record there.
    pub store: Arc<S>,
    pub cfg: PassagesConfig,
}

/// What of the running job the email step needs (the task's identity makes the email once per task).
#[derive(Clone, Debug)]
pub struct RunInfo {
    pub task_id: String,
    pub attempt: u32,
    pub max_attempts: u32,
}

impl RunInfo {
    /// A job that is run once, outside a worker (tests, tools).
    pub fn once(task_id: &str) -> RunInfo {
        RunInfo { task_id: task_id.to_string(), attempt: 1, max_attempts: 1 }
    }
}

/// Where the job JSON of a request lives.
pub fn job_path(dirs: &Dirs, key: &str) -> PathBuf {
    dirs.output.join(format!("{key}.job.json"))
}

/// Where the document of a request lives: `passages_<key>.docx`, the name DOC's Python gives it (`docx_filepath(key, "passages_")`).
pub fn docx_path(dirs: &Dirs, key: &str) -> PathBuf {
    dirs.output.join(format!("passages_{key}.docx"))
}

fn books_of(refs: &[BibleReferenceWithAvailability]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in refs {
        if !out.contains(&r.reference.book_code) {
            out.push(r.reference.book_code.clone());
        }
    }
    out
}

fn finding_json(f: &Finding) -> Value {
    serde_json::to_value(f).unwrap_or(Value::Null)
}

fn info_finding(code: &str, message: String, lang: Option<&str>) -> Value {
    json!({"code": code, "severity": "info", "message": message, "lang": lang})
}

/// The type a language ended with and why (the `resource_type_chosen` finding).
struct Chosen {
    usfm_type: String,
    how: &'static str,
}

/// Read and parse the USFM book of each wanted (language, book, repository), in order. `findings` gets `usfm_not_found` for a book the repository lacks.
fn parse_wanted(wanted: &[(String, String, RepoRef)], readers: &HashMap<String, Arc<dyn RepoReader>>, compat: &Compat, findings: &mut Vec<Value>) -> Result<Vec<(String, BookVerses)>, JobError> {
    let mut out = Vec::new();
    for (lang, book, repo) in wanted {
        let Some(reader) = readers.get(&repo.segment) else { continue };
        let ws = Workspace::new(vec![(repo.segment.clone(), reader.clone())]);
        let source = match find_usfm(&ws, reader.as_ref(), &repo.segment, book)? {
            UsfmFound::None => {
                findings.push(json!({"code": "usfm_not_found", "severity": "warning", "lang": lang, "book": book, "message": doc_l10n::fmt("finding_usfm_not_found_passages", &[("repo", repo.url.to_string().as_str().into()), ("book", book.to_string().as_str().into())])}));
                continue;
            }
            UsfmFound::Single(path) => match ws.read(&path) {
                Ok(Some(s)) => s,
                Ok(None) => return Err(JobError::transient("repo_unavailable", format!("{path} vanished from {}", repo.url))),
                Err(e) => return Err(JobError::permanent("usfm_unreadable", format!("{path}: {e}"))),
            },
            UsfmFound::Writer(files) => doc_canon::stitch::stitch_writer_book(&files, book, ""),
        };
        let source = doc_lookup::pytext::remove_xml_incompatible_chars(&source);
        let source = doc_canon::chapter_labels::remove_chapter_labels(&source);
        let source = doc_verse::source::for_compat(&source, &compat.verse()).into_owned();
        // DOC does not repair USFM (captain, 2026-12-08): the book is parsed as the source has it; what is wrong with it is a finding
        let model = doc_usfm::usfm::parse_book(&source);
        let ctx = doc_canon::source_findings::Context { lang, resource: &repo.resource_type, repo: Some(repo.url.as_str()), book };
        findings.extend(doc_canon::source_findings::findings_json(&source, &model, &ctx));
        out.push((lang.clone(), BookVerses::from_usfm(&model)));
    }
    Ok(out)
}

/// One language of the request: its type decision and the USFM book of each book code it needs.
struct Language {
    usfm_type: String,
    books: Vec<BookVerses>,
    /// The numbering scheme of the language's Bible (sniffed from all of its books, or declared), when one is known: a cross-chapter range ends a chapter at its last verse.
    scheme: Option<doc_verse::SchemeId>,
}

impl<C: Catalog, A: Acquirer, S: JobStore> PassagesHandler<C, A, S> {
    /// DOC's `file_needs_update`, tightened as the DOC pipeline's: the document must exist, be younger than the caching period and be a whole zip.
    async fn fresh(&self, key: &str) -> bool {
        let path = docx_path(&self.cfg.dirs, key);
        let Ok(meta) = tokio::fs::metadata(&path).await else { return false };
        meta.modified().ok().and_then(|m| m.elapsed().ok()).is_some_and(|age| age < self.cfg.fresh_for) && validate_docx_file(&path).await.is_ok()
    }

    /// The email step, as DOC's pipeline has it: once per task, a failure is a finding (the document is still delivered), a store that is down is a retry.
    async fn send_email(&self, run: &RunInfo, to: &str, key: &str, path: &std::path::Path) -> Result<Option<Value>, JobError> {
        let Some(cfg) = self.cfg.email.as_ref().filter(|c| c.enabled) else { return Ok(None) };
        let body = email::email_body(self.cfg.email_body_template.as_deref(), key);
        let mail = Mail { to, message_id: format!("{}.{key}", run.task_id), body, attachment: Some((path, DOCX_MIME)) };
        let owner = format!("{}#a{}", run.task_id, run.attempt);
        match email::deliver(&*self.store, cfg, &run.task_id, &owner, &mail, run.attempt >= run.max_attempts).await {
            Delivery::RetryLater(m) => Err(JobError::transient("email_retry", m)),
            Delivery::InDoubt => Ok(Some(json!({"code": "email_in_doubt", "severity": "warning", "message": doc_l10n::text("finding_email_in_doubt")}))),
            Delivery::Failed(m) => Ok(Some(json!({"code": "email_not_sent", "severity": "warning", "message": m}))),
            Delivery::Sent | Delivery::AlreadySent | Delivery::Skipped => Ok(None),
        }
    }

    /// The email of a request, for a document just made and for one served from the cache alike. The document is the file on disk (the cache's own); the result
    /// of the step is kept in the findings file under `email_*` codes, replacing an earlier run's (a cache hit after a failed send that now succeeds clears it).
    /// An `Err` is a retry of the job (relay down on a non-final attempt, store down): the document stays, and the retry finds it fresh and comes back here.
    async fn email_step(&self, run: &RunInfo, to: &str, key: &str) -> Result<(), JobError> {
        let finding = self.send_email(run, to, key, &docx_path(&self.cfg.dirs, key)).await?;
        let path = self.cfg.dirs.findings_path(key);
        let Ok(bytes) = tokio::fs::read(&path).await else { return Ok(()) };
        let Ok(mut findings) = serde_json::from_slice::<Vec<Value>>(&bytes) else { return Ok(()) };
        let before = findings.len();
        findings.retain(|f| !f["code"].as_str().is_some_and(|c| c.starts_with("email_")));
        let changed = findings.len() != before || finding.is_some();
        findings.extend(finding);
        if changed {
            let b = serde_json::to_vec_pretty(&findings).map_err(|e| JobError::permanent("job_serialize", e.to_string()))?;
            write_atomic(&path, &b).await?;
        }
        Ok(())
    }

    /// The whole job. `progress` publishes the legacy status strings (the runner's context, or nothing in a test).
    pub async fn make(&self, progress: impl Fn(Progress) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>, payload: &str, run: &RunInfo) -> Result<String, JobError> {
        progress(Progress::ReceivingRequest).await;
        let req: PassagesRequest = serde_json::from_str(payload).map_err(|e| JobError::permanent("invalid_request", e.to_string()))?;
        // the address is not part of the request model or of the cache key (DOC's `email_address` is a separate argument of the task)
        let email_to: Option<String> = serde_json::from_str::<Value>(payload).ok().and_then(|v| v.get("email_address").and_then(Value::as_str).map(str::to_string)).filter(|a| !a.is_empty());
        let compat = &self.cfg.compat;
        let key = passages_key_with(&self.cfg.labeler, &req, compat);
        if self.fresh(&key).await {
            info!(key = %key, "cache hit: a fresh document exists");
            if let Some(to) = &email_to {
                progress(Progress::SendingEmail).await;
                self.email_step(run, to, &key).await?;
            }
            return Ok(key);
        }
        tokio::fs::create_dir_all(&self.cfg.dirs.output).await.map_err(|e| JobError::transient("output_io", e.to_string()))?;

        progress(Progress::LocatingAssets).await;
        let rows = self.app.catalog_rows(Deadline::after(self.cfg.locate)).await.map_err(|e| JobError::transient("catalog_unavailable", e.to_string()))?;
        let lang1_code = req.lang1_code.clone().filter(|c| !c.is_empty());
        let mut langs: Vec<String> = vec![req.lang0_code.clone()];
        langs.extend(lang1_code.iter().cloned());
        let mut findings: Vec<Value> = vec![info_finding("compat_flags", doc_l10n::fmt("finding_compat_flags_passages", &[("flags", compat.differences_from_as_built().join(", ").as_str().into())]), None)];
        // the labels of a language fell back (to a parent, a gateway or English): an info finding names the language and the step
        findings.extend(doc_passages::DocLabels::resolve_with(&self.cfg.labeler, &req, compat).findings());
        // per language: the type decision, then the repository of each of its books
        let mut plans = Vec::new();
        let mut candidates_by_lang: HashMap<String, Vec<String>> = HashMap::new();
        let mut wanted: Vec<(String, String, RepoRef)> = Vec::new(); // (lang, book, repository)
        for lang in &langs {
            let refs: Vec<BibleReferenceWithAvailability> = req.bible_references.iter().filter(|b| b.reference.lang_code.as_deref() == Some(lang.as_str())).cloned().collect();
            let books = books_of(&refs);
            let types: Vec<String> = self
                .app
                .resource_types(lang, &books.join(","), Mode::Fixed)
                .await
                .map_err(|e| JobError::transient("catalog_unavailable", e.to_string()))?
                .value
                .into_iter()
                .map(|t| t.0)
                .collect();
            let plan = plan_language(lang, &refs, &types);
            candidates_by_lang.insert(lang.clone(), doc_lookup::usfm_candidates(lang, &types));
            for f in &plan.findings {
                findings.push(finding_json(f));
            }
            for b in &plan.books {
                if plan.usfm_type.is_empty() {
                    break;
                }
                match locator::resource_lookup(lang, &plan.usfm_type, b, &rows) {
                    Some(r) => wanted.push((lang.clone(), b.clone(), r)),
                    None => findings.push(json!({"code": "resource_not_in_catalog", "severity": "warning", "lang": lang, "book": b, "message": doc_l10n::fmt("finding_resource_not_in_catalog_passages", &[("resource_type", plan.usfm_type.to_string().as_str().into()), ("lang", lang.to_string().as_str().into())])})),
                }
            }
            plans.push((lang.clone(), plan));
        }

        progress(Progress::ProvisioningAssetFiles).await;
        let mut unique: Vec<RepoRequest> = Vec::new();
        for (_, _, r) in &wanted {
            if !unique.iter().any(|u| u.url == r.url) {
                unique.push(RepoRequest { url: r.url.clone(), segment: r.segment.clone() });
            }
        }
        let acq = self.app.acquirer().acquire(&unique, Deadline::after(self.cfg.provision)).await;
        if let Some(f) = acq.failed.first() {
            return Err(JobError::transient("repo_unavailable", format!("{}: {:?} after {} attempt(s): {}", f.url, f.kind, f.attempts, f.message)));
        }
        let readers: HashMap<String, Arc<dyn RepoReader>> = acq.acquired.iter().map(|a| (a.segment.clone(), a.reader.clone())).collect();

        progress(Progress::ParsingAssetFiles).await;
        let mut loaded: HashMap<String, Language> = HashMap::new();
        for (lang, plan) in &plans {
            loaded.insert(lang.clone(), Language { usfm_type: plan.usfm_type.clone(), books: Vec::new(), scheme: None });
        }
        for (lang, book) in parse_wanted(&wanted, &readers, compat, &mut findings)? {
            if let Some(l) = loaded.get_mut(&lang) {
                l.books.push(book);
            }
        }

        // where each language's Bible is read from (the repositories of its chosen type): the numbering of the Bible is sniffed from all of its books
        let mut sources: scheme_findings::Sources = HashMap::new();
        for lang in &langs {
            sources.insert(lang.clone(), (wanted.iter().filter(|(l, ..)| l == lang).cloned().collect(), readers.clone()));
        }
        // a type whose requested books have no verse text at all gives way to the next type the language offers (`usfm_candidates`); a type with text is kept as it is
        for (lang, plan) in &plans {
            if let Some(l) = loaded.get_mut(lang) {
                let mut chosen = Chosen { usfm_type: l.usfm_type.clone(), how: if l.usfm_type.is_empty() { "none" } else { "docs_choice" } };
                if !l.usfm_type.is_empty() && !l.books.iter().any(BookVerses::has_text) {
                    let candidates = candidates_by_lang.get(lang).cloned().unwrap_or_default();
                    for next in candidates.iter().filter(|c| **c != l.usfm_type) {
                        let mut wanted_next: Vec<(String, String, RepoRef)> = Vec::new();
                        for b in &plan.books {
                            if let Some(r) = locator::resource_lookup(lang, next, b, &rows) {
                                wanted_next.push((lang.clone(), b.clone(), r));
                            }
                        }
                        let mut unique_next: Vec<RepoRequest> = Vec::new();
                        for (_, _, r) in &wanted_next {
                            if !unique_next.iter().any(|u| u.url == r.url) {
                                unique_next.push(RepoRequest { url: r.url.clone(), segment: r.segment.clone() });
                            }
                        }
                        if unique_next.is_empty() {
                            continue;
                        }
                        let acq_next = self.app.acquirer().acquire(&unique_next, Deadline::after(self.cfg.provision)).await;
                        if !acq_next.failed.is_empty() {
                            continue;
                        }
                        let readers_next: HashMap<String, Arc<dyn RepoReader>> = acq_next.acquired.iter().map(|a| (a.segment.clone(), a.reader.clone())).collect();
                        let mut next_findings: Vec<Value> = Vec::new();
                        let books_next: Vec<BookVerses> = parse_wanted(&wanted_next, &readers_next, compat, &mut next_findings)?.into_iter().map(|(_, b)| b).collect();
                        if books_next.iter().any(BookVerses::has_text) {
                            // the first attempt's reasons (no repository, no USFM file) are about a type no longer used
                            findings.retain(|f| !(f["lang"] == lang.as_str() && matches!(f["code"].as_str(), Some("resource_not_in_catalog" | "usfm_not_found"))));
                            findings.extend(next_findings);
                            sources.insert(lang.clone(), (wanted_next.clone(), readers_next.clone()));
                            chosen = Chosen { usfm_type: next.clone(), how: "fell_back_no_verse_text" };
                            l.usfm_type = next.clone();
                            l.books = books_next;
                            break;
                        }
                    }
                }
                if !chosen.usfm_type.is_empty() {
                    let how = match chosen.how {
                        "docs_choice" => "DOC's choice (the language's preferred type, else the first ULB-like type, else the first USFM type)",
                        _ => "the next type the language offers that has verse text; the type DOC would pick has none for these books",
                    };
                    findings.push(info_finding("resource_type_chosen", doc_l10n::fmt("finding_resource_type_chosen", &[("lang", lang.as_str().into()), ("resource_type", chosen.usfm_type.as_str().into()), ("how", how.into())]), Some(lang)));
                }
            }
        }

        // the numbering scheme of each Bible, sniffed from all of its books and read against the declared table (`doc_jobs::scheme_findings`): the findings, and the scheme the
        // cross-chapter ranges read their last verses from. No cell changes. Skipped when neither is wanted (the flag off and no findings file).
        if compat.scheme_verse_counts || self.cfg.findings {
            let mut bibles = Vec::new();
            for lang in &langs {
                let Some(l) = loaded.get_mut(lang) else { continue };
                if l.usfm_type.is_empty() {
                    continue;
                }
                let Some((w, r)) = sources.get(lang) else { continue };
                let repos = scheme_findings::bible_repos(lang, &l.usfm_type, w, r);
                if repos.repos.is_empty() {
                    continue;
                }
                match scheme_findings::standing_blocking(repos).await {
                    Ok(b) => {
                        l.scheme = b.0.scheme;
                        bibles.push(b);
                    }
                    Err(e) => tracing::warn!(lang = %lang, "the numbering of the Bible could not be sniffed: {e}"),
                }
            }
            if self.cfg.findings {
                findings.extend(scheme_findings::findings(&bibles));
            }
        }

        progress(Progress::AssemblingContent).await;
        let empty = Language { usfm_type: String::new(), books: Vec::new(), scheme: None };
        let l0 = loaded.get(&req.lang0_code).unwrap_or(&empty);
        let l1 = lang1_code.as_ref().and_then(|c| loaded.get(c)).unwrap_or(&empty);
        let built = build(&req, &LangInput { usfm_type: &l0.usfm_type, books: &l0.books, scheme: l0.scheme }, &LangInput { usfm_type: &l1.usfm_type, books: &l1.books, scheme: l1.scheme }, compat).map_err(|e| JobError::permanent("invalid_request", format!("{e:?}")))?;
        findings.extend(built.findings.iter().map(finding_json));
        let (year, month, day, hour, minute, second) = self.cfg.clock.parts();
        let mut job = build_job_with(&self.cfg.labeler, &req, &built, &NowParts { year, month, day, hour, minute, second }, compat);
        // right to left: the catalog's direction of each language and the language of the first set's words (nothing is set, and nothing changes, for a document with none)
        // (the language API's direction and the reviewed override list: `doc_jobs::direction::content_direction`)
        let rtl_of = |code: &str| doc_jobs::direction::content_direction(code, doc_lookup::direction::api_direction(&rows, code)).is_rtl();
        let mut columns: Vec<(&str, bool)> = vec![(req.lang0_code.as_str(), rtl_of(&req.lang0_code))];
        if let Some(c) = lang1_code.as_deref().filter(|_| job.has_lang1) {
            columns.push((c, rtl_of(c)));
        }
        job.rtl = docx::rtl_layout(&self.cfg.labeler.resolve(doc_l10n::Group::Passages, &req.lang0_code).language, &columns);

        // a column with no verse text anywhere: the document says so above its table; the findings file records that the notice was shown (the cells it covers; the
        // reasons are the findings above: resource_not_in_catalog, usfm_not_found, verse_text_empty, ...)
        let mut named: Vec<&str> = Vec::new();
        for (col, cells) in doc_passages::empty_verse_columns(&job.rows, if job.has_lang1 { 2 } else { 1 }) {
            let lang = if col == 0 { req.lang0_code.as_str() } else { lang1_code.as_deref().unwrap_or("") };
            if !named.contains(&lang) {
                named.push(lang);
                findings.push(json!({"code": "no_verse_text_notice", "severity": "info", "lang": lang, "cells": cells, "message": doc_l10n::fmt("finding_no_verse_text_notice", &[("language", lang.into()), ("cells", cells.to_string().as_str().into())])}));
            }
        }

        progress(Progress::ConvertingToDocx).await;
        let docx_bytes = docx::passages_docx(&job).map_err(|e| JobError::permanent("docx_render", e.to_string()))?;
        let job_bytes = serde_json::to_vec_pretty(&job).map_err(|e| JobError::permanent("job_serialize", e.to_string()))?;
        let findings_bytes = serde_json::to_vec_pretty(&findings).map_err(|e| JobError::permanent("job_serialize", e.to_string()))?;
        let warnings = built.findings.iter().filter(|f| f.severity == Severity::Warning).count();
        // the findings and the job first: the document's freshness is the cache's answer, so it is written last
        write_atomic(&job_path(&self.cfg.dirs, &key), &job_bytes).await?;
        if self.cfg.findings {
            write_atomic(&self.cfg.dirs.findings_path(&key), &findings_bytes).await?;
        }
        let path = docx_path(&self.cfg.dirs, &key);
        write_atomic(&path, &docx_bytes).await?;
        info!(key = %key, rows = job.rows.len(), findings = findings.len(), warnings, bytes = docx_bytes.len(), "passages document written");
        if let Some(to) = &email_to {
            progress(Progress::SendingEmail).await;
            // the findings of this run are already written; the step adds its own to the file (and takes an earlier run's email finding out)
            self.email_step(run, to, &key).await?;
        }
        Ok(key)
    }
}

impl<C: Catalog, A: Acquirer, S: JobStore> Handler for PassagesHandler<C, A, S> {
    async fn run(&self, ctx: JobCtx) -> Result<String, JobError> {
        let progress = |p: Progress| -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
            let ctx = ctx.clone();
            Box::pin(async move { ctx.progress(p).await })
        };
        let run = RunInfo { task_id: ctx.task_id.clone(), attempt: ctx.attempt, max_attempts: ctx.max_attempts };
        self.make(progress, &ctx.payload, &run).await
    }
}
