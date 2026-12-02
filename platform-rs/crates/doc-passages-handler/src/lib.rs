//! The handler of the job kind `passages.docx`. The flow is DOC's `generate_docx_document` for Passages, as stages with the legacy progress strings:
//! parse the request, answer from the cache when the job file is fresh, locate the USFM repositories in the catalog, clone them, read and repair the USFM,
//! build the passages with the core (`doc-passages`), write the job JSON and the findings file.
//!
//! **Output at this stage**: `<key>.job.json` (the [`PassagesDocJob`]: paragraphs, runs, keep-together plan, the resolved flag set) and
//! `<key>.findings.json`, both in the worker's output directory. The job's result string is the key, as for DOC's documents. There is no docx yet and no
//! email (the email step belongs to the document, so it arrives with the writer).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use doc_app::App;
use doc_contract::Mode;
use doc_jobs::clock::Clock;
use doc_jobs::model::{JobError, Progress};
use doc_jobs::output::{write_atomic, Dirs};
use doc_jobs::pipeline::{find_usfm, UsfmFound};
use doc_jobs::runner::{Handler, JobCtx};
use doc_lookup::locator::{self, RepoRef};
use doc_lookup::reader::{RepoReader, Workspace};
use doc_passages::model::BibleReferenceWithAvailability;
use doc_passages::{build, build_job, passages_key, plan_language, Compat, Finding, LangInput, NowParts, PassagesRequest, Severity};
use doc_ports::{Acquirer, Catalog, Deadline, RepoRequest};
use doc_verse::BookVerses;
use serde_json::{json, Value};
use tracing::info;

pub const KIND_PASSAGES: &str = "passages.docx";

#[derive(Clone, Debug)]
pub struct PassagesConfig {
    pub dirs: Dirs,
    /// `ASSET_CACHING_PERIOD`: a job file younger than this is served again, not rebuilt.
    pub fresh_for: Duration,
    pub locate: Duration,
    pub provision: Duration,
    /// The resolved flag set (`DOC_PASSAGES_MODE`, `DOC_PASSAGES_COMPAT`); `as_built` unless the operator says otherwise.
    pub compat: Compat,
    pub clock: Clock,
}

pub struct PassagesHandler<C: Catalog, A: Acquirer> {
    pub app: Arc<App<C, A>>,
    pub cfg: PassagesConfig,
}

/// Where the job JSON of a request lives.
pub fn job_path(dirs: &Dirs, key: &str) -> PathBuf {
    dirs.output.join(format!("{key}.job.json"))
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

/// One language of the request: its type decision and the USFM book of each book code it needs.
struct Language {
    usfm_type: String,
    books: Vec<BookVerses>,
}

impl<C: Catalog, A: Acquirer> PassagesHandler<C, A> {
    async fn fresh(&self, key: &str) -> bool {
        let Ok(meta) = tokio::fs::metadata(job_path(&self.cfg.dirs, key)).await else { return false };
        meta.modified().ok().and_then(|m| m.elapsed().ok()).is_some_and(|age| age < self.cfg.fresh_for)
    }

    /// The whole job. `progress` publishes the legacy status strings (the runner's context, or nothing in a test).
    pub async fn make(&self, progress: impl Fn(Progress) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>, payload: &str) -> Result<String, JobError> {
        progress(Progress::ReceivingRequest).await;
        let req: PassagesRequest = serde_json::from_str(payload).map_err(|e| JobError::permanent("invalid_request", e.to_string()))?;
        let compat = &self.cfg.compat;
        let key = passages_key(&req, compat);
        if self.fresh(&key).await {
            info!(key = %key, "cache hit: a fresh job file exists");
            return Ok(key);
        }
        tokio::fs::create_dir_all(&self.cfg.dirs.output).await.map_err(|e| JobError::transient("output_io", e.to_string()))?;

        progress(Progress::LocatingAssets).await;
        let rows = self.app.catalog_rows(Deadline::after(self.cfg.locate)).await.map_err(|e| JobError::transient("catalog_unavailable", e.to_string()))?;
        let lang1_code = req.lang1_code.clone().filter(|c| !c.is_empty());
        let mut langs: Vec<String> = vec![req.lang0_code.clone()];
        langs.extend(lang1_code.iter().cloned());
        let mut findings: Vec<Value> = vec![info_finding("compat_flags", format!("passages flag set: [{}] (differences from as_built)", compat.differences_from_as_built().join(", ")), None)];
        // per language: the type decision, then the repository of each of its books
        let mut plans = Vec::new();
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
            for f in &plan.findings {
                findings.push(finding_json(f));
            }
            for b in &plan.books {
                if plan.usfm_type.is_empty() {
                    break;
                }
                match locator::resource_lookup(lang, &plan.usfm_type, b, &rows) {
                    Some(r) => wanted.push((lang.clone(), b.clone(), r)),
                    None => findings.push(json!({"code": "resource_not_in_catalog", "severity": "warning", "lang": lang, "book": b, "message": format!("{} has no repository in the catalog for {lang}; its passages are empty", plan.usfm_type)})),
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
            loaded.insert(lang.clone(), Language { usfm_type: plan.usfm_type.clone(), books: Vec::new() });
        }
        for (lang, book, repo) in &wanted {
            let Some(reader) = readers.get(&repo.segment) else { continue };
            let ws = Workspace::new(vec![(repo.segment.clone(), reader.clone())]);
            let source = match find_usfm(&ws, reader.as_ref(), &repo.segment, book)? {
                UsfmFound::None => {
                    findings.push(json!({"code": "usfm_not_found", "severity": "warning", "lang": lang, "book": book, "message": format!("{} has no USFM file for {book}; its passages are empty", repo.url)}));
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
            let source = doc_canon::usfm_fixes::remove_chapter_labels(&source);
            let source = doc_verse::source::for_compat(&source, &compat.verse()).into_owned();
            let source = if doc_canon::usfm_fixes::needs_fixing(lang, &repo.resource_type, book, true) { doc_canon::usfm_fixes::fix_book(&source) } else { source };
            let model = doc_usfm::usfm::parse_book(&source);
            if let Some(l) = loaded.get_mut(lang) {
                l.books.push(BookVerses::from_usfm(&model));
            }
        }

        progress(Progress::AssemblingContent).await;
        let empty = Language { usfm_type: String::new(), books: Vec::new() };
        let l0 = loaded.get(&req.lang0_code).unwrap_or(&empty);
        let l1 = lang1_code.as_ref().and_then(|c| loaded.get(c)).unwrap_or(&empty);
        let built = build(&req, &LangInput { usfm_type: &l0.usfm_type, books: &l0.books }, &LangInput { usfm_type: &l1.usfm_type, books: &l1.books }, compat).map_err(|e| JobError::permanent("invalid_request", format!("{e:?}")))?;
        findings.extend(built.findings.iter().map(finding_json));
        let (year, month, day, hour, minute, second) = self.cfg.clock.parts();
        let job = build_job(&req, &built, &NowParts { year, month, day, hour, minute, second }, compat);

        let job_bytes = serde_json::to_vec_pretty(&job).map_err(|e| JobError::permanent("job_serialize", e.to_string()))?;
        let findings_bytes = serde_json::to_vec_pretty(&findings).map_err(|e| JobError::permanent("job_serialize", e.to_string()))?;
        // the findings first: the job file's freshness is the cache's answer, so it is written last
        write_atomic(&self.cfg.dirs.findings_path(&key), &findings_bytes).await?;
        write_atomic(&job_path(&self.cfg.dirs, &key), &job_bytes).await?;
        let warnings = built.findings.iter().filter(|f| f.severity == Severity::Warning).count();
        info!(key = %key, rows = job.rows.len(), findings = findings.len(), warnings, "passages job written");
        Ok(key)
    }
}

impl<C: Catalog, A: Acquirer> Handler for PassagesHandler<C, A> {
    async fn run(&self, ctx: JobCtx) -> Result<String, JobError> {
        let progress = |p: Progress| -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
            let ctx = ctx.clone();
            Box::pin(async move { ctx.progress(p).await })
        };
        self.make(progress, &ctx.payload).await
    }
}
