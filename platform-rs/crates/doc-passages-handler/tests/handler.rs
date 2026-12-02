#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The `passages.docx` handler end to end over a fake catalog and a fake acquirer: the job JSON and the findings file it leaves, the cache, the flag set.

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
use doc_passages::Compat;
use doc_passages_handler::{job_path, PassagesConfig, PassagesHandler};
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

fn jude(tag: &str) -> String {
    format!("\\id JUD\n\\h Jude\n\\c 1\n\\p\n\\v 1 {tag} one\n\\v 2 {tag} two\n\\v 3-4 {tag} three and four\n\\v 5 {tag} five\n")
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
                Acquired { url: r.url.clone(), segment: r.segment.clone(), reader: Arc::new(MemRepo::new().with("66-JUD.usfm", &jude(tag))), freshness: Freshness::Fetched, age_secs: 0, refresh_error: None, root: None }
            })
            .collect();
        std::future::ready(Acquisition { acquired, failed: Vec::new() })
    }
}

fn handler(dir: &std::path::Path, compat: Compat, git: FakeGit) -> PassagesHandler<FakeCatalog, FakeGit> {
    let app = Arc::new(App::new(FakeCatalog, git, Arc::new(NoNames), AppConfig::default()));
    PassagesHandler { app, cfg: PassagesConfig { dirs: Dirs::new(dir.to_path_buf()), fresh_for: Duration::from_secs(3600), locate: Duration::from_secs(20), provision: Duration::from_secs(20), compat, clock: Clock::fixed(1_700_000_000) } }
}

fn payload(refs: &[(&str, &str)]) -> String {
    let list: Vec<Value> = refs
        .iter()
        .map(|(lang, verses)| json!({"is_available": true, "reference": {"book_code": "jud", "book_name": "Jude", "end_chapter": null, "end_chapter_verse_ref": null, "lang_code": lang, "start_chapter": 1, "start_chapter_verse_ref": verses}}))
        .collect();
    json!({"bible_references": list, "lang0_code": "en", "lang0_name": "English", "lang1_code": "es-419", "lang1_name": "Español"}).to_string()
}

fn noop(_: Progress) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(async {})
}

#[tokio::test]
async fn the_job_json_and_the_findings_are_written_and_the_second_request_is_a_cache_hit() {
    let dir = tempfile::tempdir().unwrap();
    let git = FakeGit(Arc::new(AtomicUsize::new(0)));
    let h = handler(dir.path(), Compat::as_built(), git.clone());
    let body = payload(&[("en", "1-2"), ("es-419", "1-2"), ("en", "4"), ("es-419", "3")]);
    let key = h.make(noop, &body).await.unwrap();
    assert!(key.ends_with("passages") || key.contains("passages_"), "{key}");
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&Dirs::new(dir.path().to_path_buf()), &key)).unwrap()).unwrap();
    assert_eq!(job["has_lang1"], true);
    assert_eq!(job["header_text"], "Passages: English/Español");
    assert_eq!(job["footer_text"], "Generated on 2023-11-14 22:13:20");
    // 1-2 beside 1-2; en 4 (inside the bridge 3-4) beside es 3 (inside the same bridge in es): different verses, two rows (nothing dropped)
    let rows = job["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{rows:?}");
    let text = |cell: &Value| cell["paragraphs"].as_array().unwrap().iter().flat_map(|p| p["runs"].as_array().unwrap()).filter(|r| r["kind"] != "marker").map(|r| r["text"].as_str().unwrap().to_string()).collect::<Vec<_>>().join("");
    assert!(text(&rows[0]["cells"][0]).contains("en one") && text(&rows[0]["cells"][1]).contains("es one"));
    assert!(text(&rows[1]["cells"][0]).contains("en three and four") && text(&rows[1]["cells"][0]).contains("this text covers verses 3-4"));
    assert!(rows[1]["cells"][1].is_null());
    assert!(rows[2]["cells"][0].is_null() && text(&rows[2]["cells"][1]).contains("es three and four"));
    // the findings file: the flag set, the bridge notes, the unpaired passages
    let findings: Vec<Value> = serde_json::from_slice(&std::fs::read(Dirs::new(dir.path().to_path_buf()).findings_path(&key)).unwrap()).unwrap();
    let codes: Vec<&str> = findings.iter().map(|f| f["code"].as_str().unwrap()).collect();
    assert!(codes.contains(&"compat_flags") && codes.contains(&"bridge_text_under_member") && codes.contains(&"passage_unpaired"), "{codes:?}");
    // the same request again: served from the job file, nothing cloned
    let before = git.0.load(Ordering::SeqCst);
    assert_eq!(h.make(noop, &body).await.unwrap(), key);
    assert_eq!(git.0.load(Ordering::SeqCst), before, "a fresh job file means no clone");
}

#[tokio::test]
async fn another_flag_set_is_another_file() {
    let dir = tempfile::tempdir().unwrap();
    let body = payload(&[("en", "1"), ("es-419", "1")]);
    let a = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0)))).make(noop, &body).await.unwrap();
    let b = handler(dir.path(), Compat::fixed(), FakeGit(Arc::new(AtomicUsize::new(0)))).make(noop, &body).await.unwrap();
    assert_ne!(a, b);
    assert!(b.starts_with(&a[..a.rfind('_').unwrap()]), "{a} {b}");
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&Dirs::new(dir.path().to_path_buf()), &b)).unwrap()).unwrap();
    assert!(job["compat"].as_array().unwrap().len() > 1, "the resolved flag set is in the job");
}

#[tokio::test]
async fn a_request_that_is_not_json_for_passages_fails_permanently() {
    let dir = tempfile::tempdir().unwrap();
    let e = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0)))).make(noop, "{}").await.unwrap_err();
    assert!(!e.retryable(), "{e}");
}
