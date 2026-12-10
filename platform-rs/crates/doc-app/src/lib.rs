//! The use cases. Generic over the ports, so the fault-injection tests substitute fakes or the real
//! adapters pointed at mock servers, and the shell wires the production adapters.
//!
//! In a build with the Cargo feature `python-parity` (the comparison with DOC's Python in CI and the tests; no product build has it) `AsBuilt` additionally emulates two
//! behaviours of DOC's process-wide state that are defects, reproduced exactly for that comparison:
//! * a data-API failure is turned into an empty catalog and remembered for the cache TTL (180 s),
//!   so a transient failure is served as `[]` for three minutes;
//! * every book-list request appends DOC's six augmentation entries to the *cached* catalog list,
//!   so the language list changes after the first book-list request within a TTL window.
//!
//! The augmentation itself (the six repositories and the `bg` language row) comes from `doc_lookup::augment`: a query by repository URL for DOC's short wanted list, the
//! committed snapshot standing in (with a finding) when that query fails. Two deliberate differences from DOC hold in both modes: a failed small query never empties the
//! language list, and Indonesian's national name is the API's ("Bahasa Indonesia"), not DOC's literal "Bahasa Indonesian".

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use doc_contract::wire::{BookEntry, ChaptersInBooks, LanguageEntry, ResourceTypeEntry};
use doc_contract::{Finding, Mode};
use doc_lookup::booklist;
#[cfg(feature = "python-parity")]
use doc_lookup::catalog::AsBuilt;
use doc_lookup::catalog::{Query, RepoEntry};
use doc_lookup::locator::{self, RepoRef};
use doc_lookup::reader::Workspace;
use doc_lookup::restypes;
use doc_lookup::tables_gen::{BOOK_NAMES, GATEWAY_LANGUAGES};
use doc_lookup::{Abort, Outcome};
use doc_model::names::NameProvider;
use doc_ports::{Acquirer, Catalog, CatalogError, CatalogSnapshot, Deadline, RepoRequest};
use thiserror::Error;
use tracing::{debug, info, warn};

#[derive(Clone, Debug)]
pub struct AppConfig {
    /// The default mode of a request that does not choose one.
    pub default_mode: Mode,
    /// A request's whole budget (data API, clones, parsing). DOC's gunicorn timeout is 120 s; the
    /// work continues in the background past a request's deadline, so a generous value costs little.
    pub request_deadline: Duration,
    /// How long as_built remembers a data-API failure (DOC: the 180 s TTL cache). Only a `python-parity` build has the emulation.
    #[cfg(feature = "python-parity")]
    pub as_built_failure_memory: Duration,
    /// The most a request waits for the augmented-repositories query before the committed snapshot stands in (the query keeps running for the next request).
    pub augmented_wait: Duration,
    /// How long a failed augmented query is remembered (the snapshot is served meanwhile, so a broken small query costs a request no waiting).
    pub augmented_failure_memory: Duration,
    /// How the book list treats the book names translators wrote: kept as written (default) or normalised the way DOC does.
    pub name_rule: booklist::NameRule,
    /// The offer list of resource types hides a USFM type whose cloned files have no verse text (the deliberate difference from DOC, `restypes::TextCheck`). `false`: DOC's rule, a type is offered when its files exist.
    pub offer_needs_verse_text: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig { default_mode: Mode::Fixed, request_deadline: Duration::from_secs(300), #[cfg(feature = "python-parity")] as_built_failure_memory: Duration::from_secs(180), augmented_wait: Duration::from_secs(20), augmented_failure_memory: Duration::from_secs(60), name_rule: booklist::NameRule::Written, offer_needs_verse_text: true }
    }
}

#[derive(Debug, Error)]
pub enum AppError {
    /// The data API could not give an answer within the budget (fixed mode only; as_built answers `[]`).
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// DOC's own code would raise an unhandled exception (a 500).
    #[error("internal error: {0}")]
    Internal(String),
}

#[derive(Default)]
struct AsBuiltState {
    /// Query -> until when a failure is remembered (`as_built` only).
    #[cfg(feature = "python-parity")]
    failed_until: HashMap<Query, Instant>,
    /// The augmentation DOC appended to the cached primary list: (snapshot id, extras) (`as_built` only).
    #[cfg(feature = "python-parity")]
    polluted: Option<(u64, Vec<RepoEntry>)>,
    /// Until when a failed augmented query is remembered.
    augmented_failed_until: Option<Instant>,
}

pub struct App<C: Catalog, A: Acquirer> {
    catalog: C,
    acquirer: A,
    names: Arc<dyn NameProvider + Send + Sync>,
    cfg: AppConfig,
    state: Mutex<AsBuiltState>,
    /// What reading a cloned version's files for text found, by the version's directory and what was looked at (the offer list's check).
    text_probes: Mutex<HashMap<String, HashMap<restypes::Scope, restypes::Probe>>>,
}

/// A catalog as a use case sees it.
struct Repos {
    repos: Vec<RepoEntry>,
    /// The catalog the rows came from: the key of the `as_built` cache-pollution emulation.
    #[cfg(feature = "python-parity")]
    snapshot_id: u64,
    findings: Vec<Finding>,
}

impl<C: Catalog, A: Acquirer> App<C, A> {
    pub fn new(catalog: C, acquirer: A, names: Arc<dyn NameProvider + Send + Sync>, cfg: AppConfig) -> App<C, A> {
        App { catalog, acquirer, names, cfg, state: Mutex::new(AsBuiltState::default()), text_probes: Mutex::new(HashMap::new()) }
    }

    pub fn config(&self) -> &AppConfig {
        &self.cfg
    }

    fn deadline(&self) -> Deadline {
        Deadline::after(self.cfg.request_deadline)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, AsBuiltState> {
        match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        }
    }

    /// The catalog rows for a query, or `None` where DOC would have answered with an empty list.
    async fn repos(&self, query: Query, mode: Mode, deadline: Deadline) -> Result<Option<Repos>, AppError> {
        #[cfg(feature = "python-parity")]
        {
            if mode == Mode::AsBuilt {
                if let Some(until) = self.lock().failed_until.get(&query) {
                    if Instant::now() < *until {
                        debug!(?query, "as_built: serving the remembered data-API failure as an empty catalog");
                        return Ok(None);
                    }
                }
            }
        }
        let snapshot: Arc<CatalogSnapshot> = match self.catalog.snapshot(query, deadline).await {
            Ok(s) => s,
            Err(e) => {
                return match mode {
                    Mode::Fixed => Err(AppError::Catalog(e)),
                    #[cfg(feature = "python-parity")]
                    Mode::AsBuilt => {
                        warn!(?query, error = %e, "as_built: the data API failed; answering with an empty catalog and remembering it, as DOC does");
                        self.lock().failed_until.insert(query, Instant::now() + self.cfg.as_built_failure_memory);
                        Ok(None)
                    }
                }
            }
        };
        // Normalising a 5 MB catalog (parse, index, clone 20k rows) is CPU work of tens of milliseconds: it
        // runs on the blocking pool so the runtime threads that answer `/health/status` stay responsive.
        let work = move || -> Result<Option<Repos>, AppError> {
            match mode {
                #[cfg(feature = "python-parity")]
                Mode::AsBuilt => match snapshot.as_built() {
                    AsBuilt::Repos(r) => Ok(Some(Repos { repos: r.clone(), #[cfg(feature = "python-parity")] snapshot_id: snapshot.id, findings: Vec::new() })),
                    AsBuilt::EmptyCached(reason) => {
                        warn!(?query, reason = %reason, "as_built: the catalog answer is discarded, as DOC does");
                        Ok(None)
                    }
                    AsBuilt::Crash(reason) => Err(AppError::Internal(reason.clone())),
                },
                Mode::Fixed => match snapshot.fixed() {
                    Ok((r, findings)) => {
                        let mut findings = findings.clone();
                        findings.extend(snapshot.stale_finding());
                        Ok(Some(Repos { repos: r.clone(), #[cfg(feature = "python-parity")] snapshot_id: snapshot.id, findings }))
                    }
                    Err(m) => Err(AppError::Catalog(CatalogError::Malformed { attempts: 1, detail: m.to_string() })),
                },
            }
        };
        match tokio::task::spawn_blocking(work).await {
            Ok(r) => r,
            Err(e) => Err(AppError::Internal(format!("catalog normalisation task failed: {e}"))),
        }
    }

    /// DOC's augmented rows (`doc_lookup::augment`): one per wanted URL, the API's metadata, or the committed snapshot where the query failed or the API
    /// was silent (never an error, never fewer rows). The findings say which; `AsBuilt` callers log them and leave them out of the response.
    async fn augmented(&self, deadline: Deadline) -> (Vec<RepoEntry>, Vec<Finding>) {
        let remembered = self.lock().augmented_failed_until.is_some_and(|until| Instant::now() < until);
        let (rows, findings) = if remembered {
            doc_lookup::augment::fallback("a recent attempt failed")
        } else {
            let wait = Deadline::after(self.cfg.augmented_wait.min(deadline.remaining()));
            match self.catalog.snapshot(Query::Augmented, wait).await {
                Ok(snapshot) => {
                    let age_finding = snapshot.stale_finding();
                    let id = snapshot.id;
                    match tokio::task::spawn_blocking(move || match snapshot.fixed() {
                        Ok((rows, f)) => Ok((doc_lookup::augment::resolve(rows), f.clone())),
                        Err(m) => Err(m.to_string()),
                    })
                    .await
                    {
                        Ok(Ok(((rows, mut findings), mut row_findings))) => {
                            findings.append(&mut row_findings);
                            findings.extend(age_finding);
                            debug!(snapshot = id, rows = rows.len(), "augmented repositories resolved");
                            (rows, findings)
                        }
                        Ok(Err(reason)) => self.augmented_failed(&reason),
                        Err(e) => self.augmented_failed(&format!("normalisation task failed: {e}")),
                    }
                }
                Err(e) => self.augmented_failed(&e.to_string()),
            }
        };
        for f in &findings {
            warn!(code = ?f.code, detail = %f.detail, "augmented repositories finding");
        }
        (rows, findings)
    }

    fn augmented_failed(&self, reason: &str) -> (Vec<RepoEntry>, Vec<Finding>) {
        self.lock().augmented_failed_until = Some(Instant::now() + self.cfg.augmented_failure_memory);
        doc_lookup::augment::fallback(reason)
    }

    pub fn chapters_in_books(&self) -> ChaptersInBooks {
        ChaptersInBooks(
            doc_model::tables::BOOKS.iter().map(|(code, _, n)| ((*code).to_string(), (1..=*n).collect())).collect(),
        )
    }

    pub async fn languages(&self, mode: Mode) -> Result<Outcome<Vec<LanguageEntry>>, AppError> {
        let deadline = self.deadline();
        let (primary, (augmented, augmented_findings)) = tokio::join!(self.repos(Query::Primary, mode, deadline), self.augmented(deadline));
        let primary = primary?;
        let mut findings = Vec::new();
        if mode == Mode::Fixed {
            findings.extend(augmented_findings);
        }
        let mut p: Vec<RepoEntry> = Vec::new();
        if let Some(r) = primary {
            findings.extend(r.findings.clone());
            p = r.repos;
            #[cfg(feature = "python-parity")]
            {
                if mode == Mode::AsBuilt {
                    // DOC's cached list may carry the augmentation of an earlier book-list request
                    if let Some((id, extras)) = &self.lock().polluted {
                        if *id == r.snapshot_id {
                            p.extend(extras.iter().cloned());
                        }
                    }
                }
            }
        }
        let np = doc_lookup::augment::language_rows(&augmented);
        let value = doc_lookup::languages::lang_codes_and_names(&p, &np, GATEWAY_LANGUAGES, mode);
        Ok(Outcome { value, findings })
    }

    /// The repositories of `lang` and the primary catalog's augmentation, as DOC's list path sees them.
    #[cfg_attr(not(feature = "python-parity"), allow(unused_variables))] // `mutate_cache` is the as_built emulation's
    async fn locate(&self, lang: &str, mode: Mode, deadline: Deadline, mutate_cache: bool, filter_excluded: bool) -> Result<Option<(Vec<RepoRef>, Vec<Finding>)>, AppError> {
        let Some(r) = self.repos(Query::Primary, mode, deadline).await? else {
            return Ok(None);
        };
        let mut findings = r.findings;
        let (extras, extra_findings) = self.augmented(deadline).await;
        if mode == Mode::Fixed {
            findings.extend(extra_findings);
        }
        let mut repos = r.repos;
        if filter_excluded {
            repos = locator::filter_excluded(repos);
        }
        match mode {
            #[cfg(feature = "python-parity")]
            Mode::AsBuilt if mutate_cache => {
                // `add_data_not_supplied_by_data_api(data.git_repo)` appends to the cached list
                let mut st = self.lock();
                let appended = match &st.polluted {
                    Some((id, earlier)) if *id == r.snapshot_id => earlier.clone(),
                    _ => {
                        let added = locator::augmentation(&repos, &extras);
                        st.polluted = Some((r.snapshot_id, added.clone()));
                        added
                    }
                };
                repos.extend(appended);
            }
            #[cfg(feature = "python-parity")]
            Mode::AsBuilt => {
                // resource_types works on a filtered copy: the cached list is not touched, but a
                // pollution an earlier book-list request left is visible
                let st = self.lock();
                if let Some((id, earlier)) = &st.polluted {
                    if *id == r.snapshot_id {
                        repos.extend(earlier.iter().cloned());
                    }
                }
                drop(st);
                let more = locator::augmentation(&repos, &extras);
                repos.extend(more);
            }
            Mode::Fixed => repos = locator::augmented(&repos, &extras),
        }
        let (refs, f) = locator::repos_to_clone(lang, &repos, mode);
        findings.extend(f);
        Ok(Some((refs, findings)))
    }

    /// P5: the repositories of `lang` as the catalog lists them (fixed mode), not yet acquired.
    /// `Ok(None)` is not reachable in fixed mode; kept for the shared `locate` signature.
    pub async fn locate_for_job(&self, lang: &str, deadline: Deadline) -> Result<Option<(Vec<RepoRef>, Vec<Finding>)>, AppError> {
        self.locate(lang, Mode::Fixed, deadline, false, false).await
    }

    /// The primary catalog rows plus DOC's augmentation, in catalog order: what DOC's `resource_lookup_dto` walks (fixed mode).
    pub async fn catalog_rows(&self, deadline: Deadline) -> Result<Vec<RepoEntry>, AppError> {
        match self.repos(Query::Primary, Mode::Fixed, deadline).await? {
            Some(r) => {
                let (extras, _) = self.augmented(deadline).await;
                Ok(locator::augmented(&r.repos, &extras))
            }
            None => Ok(Vec::new()),
        }
    }

    /// The codes of the languages the catalog lists (with DOC's augmentation, fixed mode) that have **no USFM resource type** (no Bible text): a document that needs the
    /// Bible text of such a language fails (STET: `no_usfm_resource`). Sorted. It reads the catalog only (no clone, no file), so a page can ask once when it opens
    /// and tell a person at selection time. A language with a Bible type whose books or verses are missing is not in the list; its document fails later, with the same code.
    pub async fn language_codes_without_usfm(&self) -> Result<Vec<String>, AppError> {
        let rows = self.catalog_rows(self.deadline()).await?;
        let mut all: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        let mut with_usfm: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for row in &rows {
            all.insert(row.language.ietf_code.as_str());
            if booklist::is_usfm_type(&row.resource_type) {
                with_usfm.insert(row.language.ietf_code.as_str());
            }
        }
        Ok(all.difference(&with_usfm).map(|c| (*c).to_string()).collect())
    }

    /// P5: the acquirer, so a job can fetch exactly the repositories it needs and see each failure.
    pub fn acquirer(&self) -> &A {
        &self.acquirer
    }

    async fn workspace(&self, refs: &[RepoRef], deadline: Deadline, findings: &mut Vec<Finding>) -> (Workspace, HashMap<String, String>) {
        let requests: Vec<RepoRequest> = refs
            .iter()
            .filter(|r| r.resource_type != "rg")
            .map(|r| RepoRequest { url: r.url.clone(), segment: r.segment.clone() })
            .collect();
        let acquisition = self.acquirer.acquire(&requests, deadline).await;
        let report = acquisition.findings();
        for f in &report {
            warn!(repo = ?f.repo, code = ?f.code, detail = %f.detail, "acquisition finding");
        }
        findings.extend(report);
        // keep the catalog order, as DOC iterates `repo_clone_list`
        let mut entries = Vec::with_capacity(acquisition.acquired.len());
        // the directory of the cloned version, by segment: a new revision is a new directory, which is what the verse-text probes are cached by
        let mut versions: HashMap<String, String> = HashMap::new();
        for r in refs {
            if let Some(a) = acquisition.acquired.iter().find(|a| a.url == r.url) {
                entries.push((r.segment.clone(), a.reader.clone()));
                if let Some(root) = &a.root {
                    versions.entry(r.segment.clone()).or_insert_with(|| root.display().to_string());
                }
            }
        }
        (Workspace::new(entries), versions)
    }

    pub async fn book_codes_for_lang(&self, lang: &str, usfm_only: bool, mode: Mode) -> Result<Outcome<Vec<BookEntry>>, AppError> {
        self.book_codes_for_lang_rule(lang, usfm_only, mode, self.cfg.name_rule).await
    }

    /// [`App::book_codes_for_lang`] with the book-name rule given instead of the deployment's (STET reads the list in DOC's form, whatever the deployment keeps in the lists it serves).
    pub async fn book_codes_for_lang_rule(&self, lang: &str, usfm_only: bool, mode: Mode, rule: booklist::NameRule) -> Result<Outcome<Vec<BookEntry>>, AppError> {
        let deadline = self.deadline();
        let started = Instant::now();
        let Some((refs, mut findings)) = self.locate(lang, mode, deadline, true, false).await? else {
            return Ok(Outcome::default());
        };
        let (ws, _) = self.workspace(&refs, deadline, &mut findings).await;
        let (lang_s, names) = (lang.to_string(), self.names.clone());
        let joined = tokio::task::spawn_blocking(move || booklist::book_codes_for_lang(&lang_s, &refs, &ws, usfm_only, mode, names.as_ref(), rule)).await;
        let result = joined.map_err(|e| AppError::Internal(format!("book list task: {e}")))?;
        let outcome = match result {
            Ok(mut o) => {
                findings.append(&mut o.findings);
                Outcome { value: o.value, findings }
            }
            Err(Abort(reason)) => {
                warn!(lang, reason = %reason, "the list could not be made; answering with an empty list");
                Outcome { value: Vec::new(), findings }
            }
        };
        info!(lang, usfm_only, ?mode, books = outcome.value.len(), findings = outcome.findings.len(), elapsed_ms = started.elapsed().as_millis() as u64, "book list");
        Ok(outcome)
    }

    pub async fn shared_book_codes(&self, lang0: &str, lang1: &str, mode: Mode) -> Result<Outcome<Vec<BookEntry>>, AppError> {
        let (a, b) = tokio::join!(self.book_codes_for_lang(lang0, false, mode), self.book_codes_for_lang(lang1, false, mode));
        let (a, b) = (a?, b?);
        let value = a.value.into_iter().filter(|BookEntry(code, _)| b.value.iter().any(|BookEntry(c, _)| c == code)).collect();
        let mut findings = a.findings;
        findings.extend(b.findings);
        Ok(Outcome { value, findings })
    }

    /// The resource types a language offers: a USFM type whose files hold no verse text anywhere is left out (the language-wide offer; Passages and STET ask for this one).
    pub async fn resource_types(&self, lang: &str, book_codes: &str, mode: Mode) -> Result<Outcome<Vec<ResourceTypeEntry>>, AppError> {
        self.resource_types_checked(lang, book_codes, mode, false).await
    }

    /// The same offer judged by the chosen books (DOC's wizard, step 3): a type is offered only if it has real text for at least one of `book_codes`; Translation Words
    /// (no book) only if the language's repository has an entry. What cannot be judged stays offered (`restypes::TextCheck`).
    pub async fn resource_types_for_books(&self, lang: &str, book_codes: &str, mode: Mode) -> Result<Outcome<Vec<ResourceTypeEntry>>, AppError> {
        self.resource_types_checked(lang, book_codes, mode, true).await
    }

    async fn resource_types_checked(&self, lang: &str, book_codes: &str, mode: Mode, by_books: bool) -> Result<Outcome<Vec<ResourceTypeEntry>>, AppError> {
        let deadline = self.deadline();
        let codes = restypes::split_book_codes(book_codes);
        let _ = BOOK_NAMES;
        let Some((refs, mut findings)) = self.locate(lang, mode, deadline, false, true).await? else {
            return Ok(Outcome::default());
        };
        let (ws, versions) = self.workspace(&refs, deadline, &mut findings).await;
        // the offer hides a USFM type whose cloned files have no verse text (a deliberate difference from DOC; `restypes::TextCheck`); probes are remembered per cloned version
        let mut check = restypes::TextCheck { by_books, ..restypes::TextCheck::default() };
        let checking = self.cfg.offer_needs_verse_text;
        {
            let cache = self.text_probes.lock().unwrap_or_else(|e| e.into_inner());
            for (segment, version) in &versions {
                for (scope, p) in cache.get(version).into_iter().flatten() {
                    check.known.insert((segment.clone(), scope.clone()), p.clone());
                }
            }
        }
        let (refs_c, mode_c) = (refs.clone(), mode);
        let started = Instant::now();
        let joined = tokio::task::spawn_blocking(move || restypes::get_resource_types_checked(&refs_c, &codes, &ws, mode_c, checking.then_some(&check))).await;
        let result = joined.map_err(|e| AppError::Internal(format!("resource types task: {e}")))?;
        match result {
            Ok(checked) => {
                {
                    let mut cache = self.text_probes.lock().unwrap_or_else(|e| e.into_inner());
                    if cache.len() > 4096 {
                        cache.clear();
                    }
                    for ((segment, scope), probe) in &checked.probed {
                        if let (Some(version), false) = (versions.get(segment), matches!(probe, restypes::Probe::Unchecked(_))) {
                            cache.entry(version.clone()).or_default().insert(scope.clone(), probe.clone());
                        }
                    }
                }
                if !checked.kept.is_empty() {
                    // the deliberate fail-open: a type that could not be judged is offered; one line per request, the reasons counted (the first repository of each reason is named)
                    let mut reasons: Vec<(String, usize, String)> = Vec::new();
                    for (repo, why) in &checked.kept {
                        match reasons.iter_mut().find(|(w, _, _)| w == why) {
                            Some(r) => r.1 += 1,
                            None => reasons.push((why.clone(), 1, repo.clone())),
                        }
                    }
                    let reasons: Vec<String> = reasons.iter().map(|(why, n, first)| format!("{n} x {why} (first: {first})")).collect();
                    warn!(lang, by_books, kept = checked.kept.len(), reasons = ?reasons, "offer list: not judged, the types stay offered");
                }
                info!(lang, by_books, hidden = ?checked.hidden, kept = checked.kept.len(), probes = checked.probed.len(), files_read = checked.files_read, bytes_read = checked.bytes_read, elapsed_ms = started.elapsed().as_millis() as u64, "resource types: verse-text check");
                let mut o = checked.outcome;
                if mode == Mode::Fixed {
                    // as_built answers without findings (the log line above still says it)
                    findings.append(&mut o.findings);
                }
                Ok(Outcome { value: o.value, findings })
            }
            Err(Abort(reason)) => {
                warn!(lang, reason = %reason, "the list could not be made; answering with an empty list");
                Ok(Outcome { value: Vec::new(), findings })
            }
        }
    }
}
