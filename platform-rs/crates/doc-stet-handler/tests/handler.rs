#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The `stet.docx` handler end to end over a fake catalog and a fake acquirer, with the crafted STET source of the core experiment (`stet_en.docx`: the two
//! shapes of the fourth column, a reference to a chapter that does not exist, a book name that is neither language's): the job JSON and the findings file it
//! leaves, the key (DOC's in `as_built`, with `_c<8 hex>` for another flag set), the cache, and the permanent failures.

use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use doc_app::{App, AppConfig};
use doc_jobs::clock::Clock;
use doc_jobs::model::Progress;
use doc_jobs::output::Dirs;
use doc_lookup::catalog::Query;
use doc_lookup::reader::MemRepo;
use doc_model::model::BookCode;
use doc_model::names::{NameProvider, ProvidedName};
use doc_ports::{Acquired, Acquisition, Acquirer, Catalog, CatalogError, CatalogSnapshot, Deadline, Freshness, RepoRequest};
use doc_stet::Compat;
use doc_stet_handler::{job_path, StetConfig, StetHandler};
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

struct FakeCatalog;

impl Catalog for FakeCatalog {
    fn snapshot(&self, query: Query, _deadline: Deadline) -> impl Future<Output = Result<Arc<CatalogSnapshot>, CatalogError>> + Send {
        let body = match query {
            Query::Primary => {
                let row = |url: &str, rt: &str, lang: &str, name: &str| format!(r#"{{"repo_url":"{url}","content":{{"resource_type":"{rt}","language":{{"english_name":"{name}","ietf_code":"{lang}","national_name":"{name}","direction":"ltr"}}}}}}"#);
                let rows = [row("https://content.example.org/WycliffeAssociates/en_ulb", "ulb", "en", "English"), row("https://content.example.org/WycliffeAssociates/es-419_ulb", "ulb", "es-419", "Spanish")];
                format!(r#"{{"data":{{"git_repo":[{}]}}}}"#, rows.join(","))
            }
            Query::NonPrimary => r#"{"data":{"git_repo":[]}}"#.to_string(),
        };
        std::future::ready(Ok(Arc::new(CatalogSnapshot::new(1, query, Arc::new(body.into_bytes()), false, 0))))
    }
}

/// `(file, code, name, chapter, verses)` of the books the crafted source refers to.
const BOOKS: &[(&str, &str, &str, u32, u32)] = &[("41-MRK", "MRK", "Mark", 9, 46), ("42-LUK", "LUK", "Luke", 1, 48), ("43-JHN", "JHN", "John", 3, 18), ("45-ROM", "ROM", "Romans", 8, 16), ("49-EPH", "EPH", "Ephesians", 2, 9), ("58-HEB", "HEB", "Hebrews", 11, 1)];

fn usfm(tag: &str, code: &str, name: &str, chapter: u32, verses: u32) -> String {
    let mut s = format!("\\id {code}\n\\h {name}\n\\c {chapter}\n\\p\n");
    for v in 1..=verses {
        s.push_str(&format!("\\v {v} {tag} {code} {chapter}:{v}\n"));
    }
    s
}

#[derive(Clone)]
struct FakeGit(Arc<AtomicUsize>);

impl Acquirer for FakeGit {
    fn acquire(&self, repos: &[RepoRequest], _deadline: Deadline) -> impl Future<Output = Acquisition> + Send {
        self.0.fetch_add(1, Ordering::SeqCst);
        let acquired = repos
            .iter()
            .map(|r| {
                let tag = if r.segment.starts_with("es-419") { "es" } else { "en" };
                let mut repo = MemRepo::new();
                for (file, code, name, chapter, verses) in BOOKS {
                    repo = repo.with(&format!("{file}.usfm"), &usfm(tag, code, name, *chapter, *verses));
                }
                Acquired { url: r.url.clone(), segment: r.segment.clone(), reader: Arc::new(repo), freshness: Freshness::Fetched, age_secs: 0, refresh_error: None, root: None }
            })
            .collect();
        std::future::ready(Acquisition { acquired, failed: Vec::new() })
    }
}

fn stet_dir(dir: &std::path::Path) -> std::path::PathBuf {
    let src = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stet-passages/stet_crafted/stet_en.docx");
    let to = dir.join("data");
    std::fs::create_dir_all(&to).unwrap();
    std::fs::copy(src, to.join("stet_en.docx")).unwrap();
    to
}

fn handler(dir: &std::path::Path, compat: Compat, git: FakeGit) -> StetHandler<FakeCatalog, FakeGit> {
    let app = Arc::new(App::new(FakeCatalog, git, Arc::new(NoNames), AppConfig::default()));
    StetHandler {
        app,
        cfg: StetConfig { dirs: Dirs::new(dir.join("out")), stet_dir: stet_dir(dir), fresh_for: Duration::from_secs(3600), locate: Duration::from_secs(20), provision: Duration::from_secs(20), compat, clock: Clock::fixed(1_700_000_000) },
    }
}

fn payload(lang0: &str, lang1: &str) -> String {
    json!({"lang0_code": lang0, "lang1_code": lang1, "use_increased_line_spacing": false}).to_string()
}

fn noop(_: Progress) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(async {})
}

fn read(dir: &std::path::Path, key: &str) -> (Value, Vec<Value>) {
    let dirs = Dirs::new(dir.join("out"));
    let job = serde_json::from_slice(&std::fs::read(job_path(&dirs, key)).unwrap()).unwrap();
    let findings = serde_json::from_slice(&std::fs::read(dirs.findings_path(key)).unwrap()).unwrap();
    (job, findings)
}

#[tokio::test]
async fn the_job_and_the_findings_are_written_under_docs_key_and_the_second_request_is_a_cache_hit() {
    let dir = tempfile::tempdir().unwrap();
    let git = FakeGit(Arc::new(AtomicUsize::new(0)));
    let h = handler(dir.path(), Compat::as_built(), git.clone());
    let key = h.make(noop, &payload("en", "es-419")).await.unwrap();
    assert_eq!(key, "en-es-419_stet_b2e30a4169c2", "DOC's key (the f4_en_es419 oracle's), no suffix in as_built");
    let (job, findings) = read(dir.path(), &key);
    assert_eq!(job["lang0_code"], "en");
    assert_eq!(job["column_headers"].as_array().unwrap().len(), 4);
    let entries = job["entries"].as_array().unwrap();
    assert!(entries.len() >= 8, "{} entries", entries.len());
    // a bold-list row and a marked-up row, in the one document
    let passages = |words: &str| -> Vec<Value> { entries.iter().find(|e| e["words"].as_array().unwrap().iter().any(|w| w == words)).unwrap()["passage_entries"].as_array().unwrap().clone() };
    let love = passages("love");
    assert!(love[0]["source_text"].as_str().unwrap().contains("en JHN 3:16") && love[0]["target_text"].as_str().unwrap().contains("es JHN 3:16"), "{}", love[0]);
    let bold = passages("bold form");
    assert!(bold[0]["source_text_with_bolding"].as_str().unwrap().contains("<b>God</b>"), "{}", bold[0]);
    let codes: Vec<&str> = findings.iter().map(|f| f["code"].as_str().unwrap()).collect();
    assert!(codes.contains(&"compat_flags"), "{codes:?}");
    assert!(codes.contains(&"book_name_unresolved"), "a book name that is neither language's is a finding (Jonas): {codes:?}");
    assert!(codes.contains(&"chapter_missing"), "John 99:1 has no chapter: {codes:?}");
    // the same request again: served from the job file, nothing cloned
    let before = git.0.load(Ordering::SeqCst);
    assert_eq!(h.make(noop, &payload("en", "es-419")).await.unwrap(), key);
    assert_eq!(git.0.load(Ordering::SeqCst), before, "a fresh job file means no clone");
}

#[tokio::test]
async fn another_flag_set_is_another_file_and_the_bullet_flag_is_one_of_them() {
    let dir = tempfile::tempdir().unwrap();
    let a = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0)))).make(noop, &payload("en", "es-419")).await.unwrap();
    let on = Compat::as_built().with_overrides("bullet_styles").unwrap();
    let b = handler(dir.path(), on, FakeGit(Arc::new(AtomicUsize::new(0)))).make(noop, &payload("en", "es-419")).await.unwrap();
    assert_ne!(a, b);
    assert!(b.starts_with(&format!("{a}_c")), "{a} {b}");
    let (job, findings) = read(dir.path(), &b);
    assert!(job["compat"].as_array().unwrap().iter().any(|f| f == "bullet_styles"), "the resolved flag set is in the job: {}", job["compat"]);
    assert!(findings.iter().any(|f| f["code"] == "definition_style_read_as_bullet"), "the flag says which styles it read as list items");
}

#[tokio::test]
async fn a_language_with_no_strings_no_source_file_or_no_usfm_resource_fails_permanently() {
    let dir = tempfile::tempdir().unwrap();
    let h = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))));
    let not_json = h.make(noop, "{}").await.unwrap_err();
    assert!(!not_json.retryable(), "{not_json}");
    let no_strings = h.make(noop, &payload("xx", "en")).await.unwrap_err();
    assert!(!no_strings.retryable(), "{no_strings}");
    // `fr` has strings but its source file is not in this directory
    let no_file = h.make(noop, &payload("fr", "en")).await.unwrap_err();
    assert!(!no_file.retryable() && no_file.to_string().contains("stet_fr.docx"), "{no_file}");
    // the target has no USFM resource in the catalog: DOC's KeyError at the first passage
    let no_usfm = h.make(noop, &payload("en", "sw")).await.unwrap_err();
    assert!(!no_usfm.retryable(), "{no_usfm}");
}
