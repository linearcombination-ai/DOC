//! The handler of the job kind `stet.docx`. The flow is DOC's `generate_docx_document` for STET as stages with the legacy progress strings: parse the request, answer
//! from the cache when the document is fresh, read the language's Word file (`stet_<lang0>.docx` in `STET_DIR`) with the doc-wordread reader, read both languages' book
//! lists from the catalog, decide the USFM types, locate and clone the repositories of the books the references name, read the USFM (not repaired: its defects are findings), build the entries with
//! the core (`doc-stet`), make the job, write the Word document (`docx`, over `doc-wordtable`) and send it by email when the request has an address.
//!
//! **Output**: `<key>.docx` (the name DOC's Python gives it: `docx_filepath(key)`, the key itself holds `_stet_`; DOC's UI links `<key>.docx` and its e2e test reads it) with `<key>.job.json` (the [`StetDocJob`]: entries with definition blocks, passages and badges, the
//! strings of the source language, the resolved flag set) and `<key>.findings.json`, all in the worker's output directory. The job's result string is the key, as for
//! DOC's documents; the key is DOC's in `as_built`, with `_c<8 hex>` of the flag differences otherwise (the product's set has eight).
//! **Cache**: a document younger than the caching period is served again, not rebuilt. **Email** (the captain's call, round 5 and 8): sent whenever the request has an
//! address, whether the document is made or served from the cache. It is DOC's task-idempotent step (`doc_jobs::email`), exactly as Passages does it: at most once per
//! *task*, so a retry or a redelivery of one job never sends twice, while another request for the same cached document (another task) sends again. A retry after a
//! refused send finds the document (fresh) and goes through the same step; a failed send is the finding `email_not_sent` and the document is still delivered.
//! **Failures**: a language without STET strings, a missing source file, and a language with no USFM resource in a document that has passages (DOC's `KeyError`)
//! fail the job permanently; an unreachable catalog or repository is a retry.

pub mod docx;
pub mod header_fit;
mod header_metrics_gen;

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
use doc_lookup::booklist;
use doc_lookup::locator::{self, RepoRef};
use doc_lookup::reader::{RepoReader, Workspace};
use doc_ports::{Acquirer, Catalog, Deadline, RepoRequest};
use doc_stet::{build_entries, build_job_named, labels_for, plan, read_source, reader_findings, stet_key_with, BuildInput, BuildError, Compat, Finding, LoadedBook, NowParts, RefContext, Severity, StetRequest};
use doc_verse::BookVerses;
use serde_json::{json, Value};
use tracing::info;

pub const KIND_STET: &str = "stet.docx";
const DOCX_MIME: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

#[derive(Clone, Debug)]
pub struct StetConfig {
    pub dirs: Dirs,
    /// DOC's `STET_DIR`: where `stet_<lang>.docx` lives.
    pub stet_dir: PathBuf,
    /// `ASSET_CACHING_PERIOD`: a document younger than this is served again, not rebuilt.
    pub fresh_for: Duration,
    pub locate: Duration,
    pub provision: Duration,
    /// The resolved flag set (`DOC_STET_MODE`, `DOC_STET_COMPAT`); [`Compat::product`] (the six text corrections, the bridge text, the bullet styles and the four reading corrections) unless the operator says otherwise.
    pub compat: Compat,
    pub clock: Clock,
    /// DOC's `SEND_EMAIL` and SMTP settings; `None` sends nothing.
    pub email: Option<EmailConfig>,
    pub email_body_template: Option<PathBuf>,
    /// What resolves the label language of a document: the shipped catalogs in every process; a test gives one with a fixture language.
    pub labeler: doc_l10n::Labeler,
    /// The findings setting (`DOC_FINDINGS`, on by default): off writes no `<key>.findings.json` (the documents are the same either way: Passages and STET documents carry no
    /// in-document note about their sources; the in-document notes are for DOC's Bible documents).
    pub findings: bool,
}

pub struct StetHandler<C: Catalog, A: Acquirer, S: JobStore> {
    pub app: Arc<App<C, A>>,
    /// The job store: the email step claims its once-per-task record there.
    pub store: Arc<S>,
    pub cfg: StetConfig,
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

/// Where the document of a request lives: `<key>.docx`, the name DOC's Python gives it (`docx_filepath(key)`; the key holds `_stet_`).
pub fn docx_path(dirs: &Dirs, key: &str) -> PathBuf {
    dirs.output.join(format!("{key}.docx"))
}

fn finding_json(f: &Finding) -> Value {
    serde_json::to_value(f).unwrap_or(Value::Null)
}

fn info_finding(code: &str, message: String, lang: Option<&str>) -> Value {
    json!({"code": code, "severity": "info", "message": message, "lang": lang})
}

/// DOC's Python names (its normaliser) for a book's name when the comparison with DOC's Python runs the Python text (`DOC_STET_MODE=as_built`, every text flag off); a product build
/// shows the name as the source writes it.
#[cfg(feature = "python-parity")]
fn python_names(compat: &Compat) -> bool {
    compat.python_text()
}
#[cfg(not(feature = "python-parity"))]
fn python_names(_compat: &Compat) -> bool {
    false
}

/// Read one wanted book of a repository into a [`LoadedBook`]: its USFM text, the name the language gives it and its verses. `None` (with a `usfm_not_found` finding) when the
/// repository has no file for the book, or when the repository was not acquired.
fn read_book(item: &(String, String, RepoRef), readers: &HashMap<String, Arc<dyn RepoReader>>, type_code: &str, compat: &Compat, findings: &mut Vec<Value>) -> Result<Option<LoadedBook>, JobError> {
    let (lang, book, repo) = item;
    let Some(reader) = readers.get(&repo.segment) else { return Ok(None) };
    let ws = Workspace::new(vec![(repo.segment.clone(), reader.clone())]);
    let text = match find_usfm(&ws, reader.as_ref(), &repo.segment, book)? {
        UsfmFound::None => {
            findings.push(json!({"code": "usfm_not_found", "severity": "warning", "lang": lang, "book": book, "message": doc_l10n::fmt("finding_usfm_not_found_passages", &[("repo", repo.url.to_string().as_str().into()), ("book", book.to_string().as_str().into())])}));
            return Ok(None);
        }
        UsfmFound::Single(path) => match ws.read(&path) {
            Ok(Some(s)) => s,
            Ok(None) => return Err(JobError::transient("repo_unavailable", format!("{path} vanished from {}", repo.url))),
            Err(e) => return Err(JobError::permanent("usfm_unreadable", format!("{path}: {e}"))),
        },
        UsfmFound::Writer(files) => doc_canon::stitch::stitch_writer_book(&files, book, ""),
    };
    let text = doc_lookup::pytext::remove_xml_incompatible_chars(&text);
    let text = doc_canon::chapter_labels::remove_chapter_labels(&text);
    // the name the language gives the book (DOC's usfm_book_content): its markers, the manifest, front/title.txt, else the English name
    let (national, name_findings) = booklist::usfm_book_name(&ws, repo, lang, book, &text, python_names(compat), &doc_canon::KitchenCanon::new());
    findings.extend(name_findings.iter().map(|f| serde_json::to_value(f).unwrap_or(Value::Null)));
    let national_book_name = if national.is_empty() { booklist::english_name(book).unwrap_or(book).to_string() } else { national };
    let text = doc_verse::source::for_compat(&text, &compat.verse()).into_owned();
    // DOC does not repair USFM (captain, 2026-12-08): the book is parsed as the source has it; what is wrong with it is a finding
    let model = doc_usfm::usfm::parse_book(&text);
    let ctx = doc_canon::source_findings::Context { lang, resource: &repo.resource_type, repo: Some(repo.url.as_str()), book };
    findings.extend(doc_canon::source_findings::findings_json(&text, &model, &ctx));
    let resource_type_name = doc_l10n::resource_type_name(type_code).map(str::to_string).unwrap_or_default();
    Ok(Some(LoadedBook { lang: lang.clone(), resource_type_name, national_book_name, verses: BookVerses::from_usfm(&model) }))
}

impl<C: Catalog, A: Acquirer, S: JobStore> StetHandler<C, A, S> {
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

    /// The email of a request, for a document just made and for one served from the cache alike. The document is the file on disk (the cache's own); the result of
    /// the step is kept in the findings file under `email_*` codes, replacing an earlier run's (a cache hit after a failed send that now succeeds clears it). An `Err`
    /// is a retry of the job (relay down on a non-final attempt, store down): the document stays, and the retry finds it fresh and comes back here.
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

    /// One language's `(code, name)` book list, USFM resources only (`book_codes_for_lang_from_usfm_only`), in the platform's corrected mode (`Mode::Fixed`, the
    /// captain's call, as for the rest of the platform): one repository or book code that cannot be used is a finding and the language still gets its list
    /// (DOC's Python returns an empty list for the whole language, and STET then prints the source language's book names). An empty list is still a finding. The names are
    /// as the source writes them (captain, 2026-12-08, K5), the names the document shows: a reference of the source file resolves to a book by that name. Only a Python-parity
    /// build (the comparison with DOC's Python) reads them by DOC's rule (`NameRule::Doc`, `1 Juan`).
    async fn book_list(&self, lang: &str, findings: &mut Vec<Value>) -> Result<Vec<(String, String)>, JobError> {
        #[cfg(feature = "python-parity")]
        let rule = booklist::NameRule::Doc;
        #[cfg(not(feature = "python-parity"))]
        let rule = booklist::NameRule::Written;
        let out = self.app.book_codes_for_lang_rule(lang, true, Mode::Fixed, rule).await.map_err(|e| JobError::transient("catalog_unavailable", e.to_string()))?;
        findings.extend(out.findings.iter().map(|f| serde_json::to_value(f).unwrap_or(Value::Null)));
        if out.value.is_empty() {
            findings.push(json!({"code": "book_list_empty", "severity": "warning", "lang": lang, "message": doc_l10n::fmt("finding_book_list_empty", &[("lang", lang.to_string().as_str().into())])}));
        }
        Ok(out.value.into_iter().map(|b| (b.0, b.1)).collect())
    }

    /// The whole job. `progress` publishes the legacy status strings (the runner's context, or nothing in a test).
    pub async fn make(&self, progress: impl Fn(Progress) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>, payload: &str, run: &RunInfo) -> Result<String, JobError> {
        progress(Progress::ReceivingRequest).await;
        let req: StetRequest = serde_json::from_str(payload).map_err(|e| JobError::permanent("invalid_request", e.to_string()))?;
        // the address is not part of the request model or of the cache key (DOC's `email_address` is a separate argument of the task)
        let email_to: Option<String> = serde_json::from_str::<Value>(payload).ok().and_then(|v| v.get("email_address").and_then(Value::as_str).map(str::to_string)).filter(|a| !a.is_empty());
        let compat = &self.cfg.compat;
        let key = stet_key_with(&self.cfg.labeler, &req, compat);
        if self.fresh(&key).await {
            info!(key = %key, "cache hit: a fresh document exists");
            if let Some(to) = &email_to {
                progress(Progress::SendingEmail).await;
                self.email_step(run, to, &key).await?;
            }
            return Ok(key);
        }
        tokio::fs::create_dir_all(&self.cfg.dirs.output).await.map_err(|e| JobError::transient("output_io", e.to_string()))?;
        // fail at once, before any network, for a language with no STET strings (DOC: a KeyError at the end of the build)
        let labels = labels_for(&self.cfg.labeler, doc_stet::label_language(&req)).map_err(|e| JobError::permanent("invalid_request", e.to_string()))?;

        let mut findings: Vec<Value> = vec![info_finding("compat_flags", doc_l10n::fmt("finding_compat_flags_stet", &[("flags", compat.differences_from_as_built().join(", ").as_str().into())]), None)];
        // the labels fell back (to a parent, a gateway or English): an info finding names the language and the step
        // (and, with the approval switch on `draft`, that some of its words are machine drafts)
        findings.extend(labels.set.findings(doc_l10n::Group::Stet));
        // each note is in the language of its column (`note_language_in_context`): the notes that are machine drafts say so, once per language, as a label set's draft does
        if compat.note_language_in_context {
            let said: Vec<&str> = labels.set.draft.then_some(labels.set.language.as_str()).into_iter().collect();
            findings.extend(doc_stet::document_notes(&self.cfg.labeler, &req).findings(&said));
        }

        // the source file
        let file = self.cfg.stet_dir.join(format!("stet_{}.docx", req.lang0_code));
        let bytes = tokio::fs::read(&file).await.map_err(|e| JobError::permanent("stet_source_missing", format!("{}: {e}", file.display())))?;
        let read = doc_wordread::read_stet(&bytes).map_err(|e| JobError::permanent("stet_source_unreadable", format!("{}: {e}", file.display())))?;

        progress(Progress::LocatingAssets).await;
        let rows = self.app.catalog_rows(Deadline::after(self.cfg.locate)).await.map_err(|e| JobError::transient("catalog_unavailable", e.to_string()))?;
        let lang0_books = self.book_list(&req.lang0_code, &mut findings).await?;
        let lang1_books = self.book_list(&req.lang1_code, &mut findings).await?;
        let english: Vec<(String, String)> = doc_model::tables::english_names_read().into_iter().map(|(c, n)| (c.to_string(), n.to_string())).collect();
        let ctx = RefContext { lang0_code: &req.lang0_code, lang1_code: &req.lang1_code, lang0_books: &lang0_books, lang1_books: &lang1_books, english: &english };
        let source = read_source(&read.value, &ctx, compat);
        findings.extend(reader_findings(&read.value, &read.findings, compat, &req.lang0_code).iter().map(finding_json));
        findings.extend(source.findings.iter().map(finding_json));

        // the type of each language, from the books the references name
        let books_csv = source.lang0_book_codes_and_names.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>().join(",");
        let mut types: HashMap<String, Vec<String>> = HashMap::new();
        for lang in [&req.lang0_code, &req.lang1_code] {
            let t = self.app.resource_types(lang, &books_csv, Mode::Fixed).await.map_err(|e| JobError::transient("catalog_unavailable", e.to_string()))?;
            findings.extend(t.findings.iter().map(|f| serde_json::to_value(f).unwrap_or(Value::Null)));
            types.insert(lang.clone(), t.value.into_iter().map(|t| t.0).collect());
        }
        let empty = Vec::new();
        let acquisition = plan(&req.lang0_code, &req.lang1_code, types.get(&req.lang0_code).unwrap_or(&empty), types.get(&req.lang1_code).unwrap_or(&empty), &source.lang0_book_codes_and_names);
        findings.extend(acquisition.findings.iter().map(finding_json));

        // the repository of each book, in each language
        let mut wanted: Vec<(String, String, RepoRef)> = Vec::new();
        for (lang, usfm_type) in [(&req.lang0_code, &acquisition.lang0_type), (&req.lang1_code, &acquisition.lang1_type)] {
            for book in &acquisition.books {
                if usfm_type.is_empty() {
                    break;
                }
                match locator::resource_lookup(lang, usfm_type, book, &rows) {
                    Some(r) => wanted.push((lang.clone(), book.clone(), r)),
                    None => findings.push(json!({"code": "resource_not_in_catalog", "severity": "warning", "lang": lang, "book": book, "message": doc_l10n::fmt("finding_resource_not_in_catalog_stet", &[("resource_type", usfm_type.to_string().as_str().into()), ("lang", lang.to_string().as_str().into()), ("book", book.to_string().as_str().into())])})),
                }
            }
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
        let mut source_books: Vec<LoadedBook> = Vec::new();
        let mut target_books: Vec<LoadedBook> = Vec::new();
        for item in &wanted {
            let type_code = if item.0 == req.lang0_code { &acquisition.lang0_type } else { &acquisition.lang1_type };
            if let Some(loaded) = read_book(item, &readers, type_code, compat, &mut findings)? {
                if item.0 == req.lang0_code {
                    source_books.push(loaded);
                } else {
                    target_books.push(loaded);
                }
            }
        }

        // where each language's Bible is read from (the repositories of its chosen type): the numbering of the Bible is sniffed from all of its books (findings only)
        let mut sources: scheme_findings::Sources = HashMap::new();
        for lang in [&req.lang0_code, &req.lang1_code] {
            sources.insert(lang.clone(), (wanted.iter().filter(|(l, ..)| l == lang).cloned().collect(), readers.clone()));
        }
        // a type whose requested books have no verse text at all gives way to the next type the language offers (`usfm_candidates`); a type with text is kept as it is
        let mut lang0_type = acquisition.lang0_type.clone();
        let mut lang1_type = acquisition.lang1_type.clone();
        for (lang, is_source) in [(&req.lang0_code, true), (&req.lang1_code, false)] {
            let current = if is_source { lang0_type.clone() } else { lang1_type.clone() };
            if current.is_empty() {
                continue;
            }
            let mut how = "docs_choice";
            let have_text = if is_source { &source_books } else { &target_books }.iter().any(|b| b.verses.has_text());
            if !have_text {
                for next in doc_lookup::usfm_candidates(lang, types.get(lang).unwrap_or(&empty)).iter().filter(|c| **c != current) {
                    let mut wanted_next: Vec<(String, String, RepoRef)> = Vec::new();
                    for book in &acquisition.books {
                        if let Some(r) = locator::resource_lookup(lang, next, book, &rows) {
                            wanted_next.push((lang.clone(), book.clone(), r));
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
                    let mut books_next: Vec<LoadedBook> = Vec::new();
                    for item in &wanted_next {
                        if let Some(loaded) = read_book(item, &readers_next, next, compat, &mut next_findings)? {
                            books_next.push(loaded);
                        }
                    }
                    if books_next.iter().any(|b| b.verses.has_text()) {
                        // the first attempt's reasons (no repository, no USFM file, a book not read) are about a type no longer used
                        findings.retain(|f| !(f["lang"] == lang.as_str() && matches!(f["code"].as_str(), Some("resource_not_in_catalog" | "usfm_not_found"))));
                        findings.extend(next_findings);
                        sources.insert(lang.clone(), (wanted_next.clone(), readers_next.clone()));
                        if is_source {
                            source_books = books_next;
                            lang0_type = next.clone();
                        } else {
                            target_books = books_next;
                            lang1_type = next.clone();
                        }
                        how = "fell_back_no_verse_text";
                        break;
                    }
                }
            }
            let chosen = if is_source { &lang0_type } else { &lang1_type };
            let how = match how {
                "docs_choice" => "DOC's choice (the language's preferred type, else the first ULB-like type, else the first USFM type)",
                _ => "the next type the language offers that has verse text; the type DOC would pick has none for these books",
            };
            findings.push(json!({"code": "resource_type_chosen", "severity": "info", "lang": lang, "message": doc_l10n::fmt("finding_resource_type_chosen", &[("lang", lang.as_str().into()), ("resource_type", chosen.as_str().into()), ("how", how.into())])}));
        }

        // the numbering scheme of each Bible, sniffed from all of its books and read against the declared table: findings only, no cell changes (`doc_jobs::scheme_findings`)
        if self.cfg.findings {
            let mut bibles = Vec::new();
            let mut done: Vec<(String, String)> = Vec::new();
            for (lang, usfm_type) in [(&req.lang0_code, &lang0_type), (&req.lang1_code, &lang1_type)] {
                if usfm_type.is_empty() || done.contains(&(lang.clone(), usfm_type.clone())) {
                    continue;
                }
                done.push((lang.clone(), usfm_type.clone()));
                let Some((w, r)) = sources.get(lang) else { continue };
                let repos = scheme_findings::bible_repos(lang, usfm_type, w, r);
                if repos.repos.is_empty() {
                    continue;
                }
                match scheme_findings::standing_blocking(repos).await {
                    Ok(b) => bibles.push(b),
                    Err(e) => tracing::warn!(lang = %lang, "the numbering of the Bible could not be sniffed: {e}"),
                }
            }
            findings.extend(scheme_findings::findings(&bibles));
        }

        progress(Progress::AssemblingContent).await;
        let input = BuildInput { lang0: &req.lang0_code, lang1: &req.lang1_code, lang0_type: &lang0_type, lang1_type: &lang1_type, dtos: &source.dtos, source_books: &source_books, target_books: &target_books };
        let built = build_entries(&input, compat).map_err(|e| match e {
            BuildError::NoUsfmResource { lang } => JobError::permanent("no_usfm_resource", format!("{lang} has no USFM resource type for these books; DOC fails this document with a KeyError")),
            BuildError::UnknownResourceType(t) => JobError::permanent("unknown_resource_type", t),
        })?;
        findings.extend(built.findings.iter().map(finding_json));
        let warnings = findings.iter().filter(|f| f["severity"] == "warning").count();
        let errors = built.findings.iter().filter(|f| f.severity == Severity::Error).count();
        let (year, month, day, hour, minute, second) = self.cfg.clock.parts();
        let entries = built.entries.len();
        // the name a language with no verse text is called in the notice: the catalog's English name for its code
        let name_of = |code: &str| rows.iter().find(|r| r.language.ietf_code.eq_ignore_ascii_case(code)).map(|r| r.language.english_name.clone());
        let mut job = build_job_named(&self.cfg.labeler, &req, built, &NowParts { year, month, day, hour, minute, second }, compat, &name_of).map_err(|e| JobError::permanent("invalid_request", e.to_string()))?;
        // right to left: the catalog's direction of each language and the language of the document's own words (nothing is set, and nothing changes, for a document with none)
        // (the language API's direction and the reviewed override list: `doc_jobs::direction::content_direction`)
        let rtl_of = |code: &str| doc_jobs::direction::content_direction(code, doc_lookup::direction::api_direction(&rows, code)).is_rtl();
        let columns = [(req.lang0_code.as_str(), rtl_of(&req.lang0_code)), (req.lang1_code.as_str(), rtl_of(&req.lang1_code))];
        job.rtl = docx::rtl_layout(&labels.set.language, &columns);
        // a verse column with no text anywhere: the document says so under its header; the findings file records that the notice was shown (the cells it covers, the
        // reasons are the findings above: resource_not_in_catalog, usfm_not_found, book_not_loaded, chapter_missing, verse_missing, verse_text_empty)
        for (lang, cells) in doc_stet::empty_verse_columns(&job.entries, &req.lang0_code, &req.lang1_code) {
            findings.push(json!({"code": "no_verse_text_notice", "severity": "info", "lang": lang, "cells": cells, "message": doc_l10n::fmt("finding_no_verse_text_notice", &[("language", lang.as_str().into()), ("cells", cells.to_string().as_str().into())])}));
        }

        progress(Progress::ConvertingToDocx).await;
        let docx_bytes = docx::stet_docx(&job).map_err(|e| JobError::permanent("docx_render", e.to_string()))?;
        let job_bytes = serde_json::to_vec_pretty(&job).map_err(|e| JobError::permanent("job_serialize", e.to_string()))?;
        let findings_bytes = serde_json::to_vec_pretty(&findings).map_err(|e| JobError::permanent("job_serialize", e.to_string()))?;
        // the findings and the job first: the document's freshness is the cache's answer, so it is written last
        if self.cfg.findings {
            write_atomic(&self.cfg.dirs.findings_path(&key), &findings_bytes).await?;
        }
        write_atomic(&job_path(&self.cfg.dirs, &key), &job_bytes).await?;
        write_atomic(&docx_path(&self.cfg.dirs, &key), &docx_bytes).await?;
        info!(key = %key, entries, findings = findings.len(), warnings, errors, bytes = docx_bytes.len(), "stet document written");
        if let Some(to) = &email_to {
            progress(Progress::SendingEmail).await;
            // the findings of this run are already written; the step adds its own to the file (and takes an earlier run's email finding out)
            self.email_step(run, to, &key).await?;
        }
        Ok(key)
    }
}

impl<C: Catalog, A: Acquirer, S: JobStore> Handler for StetHandler<C, A, S> {
    async fn run(&self, ctx: JobCtx) -> Result<String, JobError> {
        let progress = |p: Progress| -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
            let ctx = ctx.clone();
            Box::pin(async move { ctx.progress(p).await })
        };
        let run = RunInfo { task_id: ctx.task_id.clone(), attempt: ctx.attempt, max_attempts: ctx.max_attempts };
        self.make(progress, &ctx.payload, &run).await
    }
}
