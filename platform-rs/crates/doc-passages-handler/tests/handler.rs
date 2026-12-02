#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The `passages.docx` handler end to end over a fake catalog and a fake acquirer: the Word document, the job JSON and the findings file it leaves, the cache
//! (the document's freshness), the flag set, and the email (a fake SMTP server).

use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use doc_app::{App, AppConfig};
use doc_jobs::clock::Clock;
use doc_jobs::email::{EmailConfig, SmtpTls};
use doc_jobs::mem_store::MemStore;
use doc_jobs::model::Progress;
use doc_jobs::output::Dirs;
use doc_lookup::catalog::Query;
use doc_lookup::reader::MemRepo;
use doc_model::model::BookCode;
use doc_model::names::{NameProvider, ProvidedName};
use doc_passages::Compat;
use doc_passages_handler::{docx_path, job_path, PassagesConfig, PassagesHandler, RunInfo};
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

fn handler_with(dir: &std::path::Path, compat: Compat, git: FakeGit, email: Option<EmailConfig>) -> PassagesHandler<FakeCatalog, FakeGit, MemStore> {
    let app = Arc::new(App::new(FakeCatalog, git, Arc::new(NoNames), AppConfig::default()));
    PassagesHandler {
        app,
        store: Arc::new(MemStore::new()),
        cfg: PassagesConfig { dirs: Dirs::new(dir.to_path_buf()), fresh_for: Duration::from_secs(3600), locate: Duration::from_secs(20), provision: Duration::from_secs(20), compat, clock: Clock::fixed(1_700_000_000), email, email_body_template: None },
    }
}

fn handler(dir: &std::path::Path, compat: Compat, git: FakeGit) -> PassagesHandler<FakeCatalog, FakeGit, MemStore> {
    handler_with(dir, compat, git, None)
}

fn run() -> RunInfo {
    RunInfo::once("task-1")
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
    let key = h.make(noop, &body, &run()).await.unwrap();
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
    assert_eq!(h.make(noop, &body, &run()).await.unwrap(), key);
    assert_eq!(git.0.load(Ordering::SeqCst), before, "a fresh job file means no clone");
}

#[tokio::test]
async fn another_flag_set_is_another_file() {
    let dir = tempfile::tempdir().unwrap();
    let body = payload(&[("en", "1"), ("es-419", "1")]);
    let a = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0)))).make(noop, &body, &run()).await.unwrap();
    let b = handler(dir.path(), Compat::fixed(), FakeGit(Arc::new(AtomicUsize::new(0)))).make(noop, &body, &run()).await.unwrap();
    assert_ne!(a, b);
    assert!(b.starts_with(&a[..a.rfind('_').unwrap()]), "{a} {b}");
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&Dirs::new(dir.path().to_path_buf()), &b)).unwrap()).unwrap();
    assert!(job["compat"].as_array().unwrap().len() > 1, "the resolved flag set is in the job");
}

#[tokio::test]
async fn a_request_that_is_not_json_for_passages_fails_permanently() {
    let dir = tempfile::tempdir().unwrap();
    let e = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0)))).make(noop, "{}", &run()).await.unwrap_err();
    assert!(!e.retryable(), "{e}");
}

// ---------------------------------------------------------------------------------------------------------------------------------------------
// The document: the docx next to the job JSON, the cache on its freshness, the email as DOC's Python does it.
// ---------------------------------------------------------------------------------------------------------------------------------------------

fn docx_parts(path: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    doc_docx::package::read_parts(&std::fs::read(path).unwrap()).unwrap()
}

#[tokio::test]
async fn the_word_document_is_written_a_whole_well_formed_docx_with_the_passages_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let dirs = Dirs::new(dir.path().to_path_buf());
    let h = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))));
    let key = h.make(noop, &payload(&[("en", "1-2"), ("es-419", "1-2")]), &run()).await.unwrap();
    let path = docx_path(&dirs, &key);
    assert!(path.file_name().unwrap().to_string_lossy().starts_with("passages_"), "the name DOC's Python gives it: {}", path.display());
    let parts = docx_parts(&path);
    for (name, bytes) in &parts {
        roxmltree::Document::parse(std::str::from_utf8(bytes).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    let body = String::from_utf8(parts.iter().find(|(n, _)| n == "word/document.xml").unwrap().1.clone()).unwrap();
    assert!(body.contains("Jude 1:1-2"), "{body}");
    assert!(body.contains("en one") && body.contains("es one") && body.contains("en two"), "{body}");
    let footer = String::from_utf8(parts.iter().find(|(n, _)| n == "word/footer1.xml").unwrap().1.clone()).unwrap();
    assert!(footer.contains("Generated on 2023-11-14 22:13:20"), "the clock of the job: {footer}");
    let header = String::from_utf8(parts.iter().find(|(n, _)| n == "word/header1.xml").unwrap().1.clone()).unwrap();
    assert!(header.contains("Passages: English/Español"), "{header}");
    // the job JSON and the findings are still there
    assert!(job_path(&dirs, &key).exists() && dirs.findings_path(&key).exists());
}

#[tokio::test]
async fn the_cache_is_the_documents_freshness_a_missing_document_is_made_again() {
    let dir = tempfile::tempdir().unwrap();
    let dirs = Dirs::new(dir.path().to_path_buf());
    let git = FakeGit(Arc::new(AtomicUsize::new(0)));
    let h = handler(dir.path(), Compat::as_built(), git.clone());
    let body = payload(&[("en", "1"), ("es-419", "1")]);
    let key = h.make(noop, &body, &run()).await.unwrap();
    let n = git.0.load(Ordering::SeqCst);
    h.make(noop, &body, &run()).await.unwrap();
    assert_eq!(git.0.load(Ordering::SeqCst), n, "a fresh document: no clone");
    // the job JSON alone is not the cache: without the document the request is made again
    std::fs::remove_file(docx_path(&dirs, &key)).unwrap();
    h.make(noop, &body, &run()).await.unwrap();
    assert!(git.0.load(Ordering::SeqCst) > n && docx_path(&dirs, &key).exists());
    // a torn file (not a whole zip) is not served either
    std::fs::write(docx_path(&dirs, &key), b"PK").unwrap();
    let m = git.0.load(Ordering::SeqCst);
    h.make(noop, &body, &run()).await.unwrap();
    assert!(git.0.load(Ordering::SeqCst) > m);
    doc_docx::package::read_parts(&std::fs::read(docx_path(&dirs, &key)).unwrap()).unwrap();
}

/// A one-connection-at-a-time SMTP server that accepts everything and keeps the messages it was given.
async fn fake_smtp() -> (u16, Arc<std::sync::Mutex<Vec<String>>>) {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let got = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = got.clone();
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = listener.accept().await else { return };
            let sink = sink.clone();
            tokio::spawn(async move {
                let (r, mut w) = sock.into_split();
                let mut r = BufReader::new(r);
                let _ = w.write_all(b"220 fake ready\r\n").await;
                let mut line = String::new();
                let mut data = String::new();
                let mut in_data = false;
                loop {
                    line.clear();
                    if r.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    if in_data {
                        if line == ".\r\n" {
                            in_data = false;
                            sink.lock().unwrap().push(std::mem::take(&mut data));
                            let _ = w.write_all(b"250 queued\r\n").await;
                        } else {
                            data.push_str(&line);
                        }
                        continue;
                    }
                    let up = line.to_ascii_uppercase();
                    let reply: &[u8] = if up.starts_with("DATA") {
                        in_data = true;
                        b"354 go on\r\n"
                    } else if up.starts_with("QUIT") {
                        let _ = w.write_all(b"221 bye\r\n").await;
                        return;
                    } else {
                        b"250 ok\r\n"
                    };
                    let _ = w.write_all(reply).await;
                }
            });
        }
    });
    (port, got)
}

fn email_cfg(port: u16) -> EmailConfig {
    EmailConfig {
        enabled: true,
        host: "127.0.0.1".into(),
        port,
        tls: SmtpTls::None,
        username: None,
        password: None,
        from: "doc@example.org".into(),
        subject: "Your document".into(),
        ca_file: None,
        timeout: Duration::from_secs(10),
        body_template: None,
        record_ttl: Duration::from_secs(3600),
    }
}

fn with_address(body: &str, to: &str) -> String {
    let mut v: Value = serde_json::from_str(body).unwrap();
    v["email_address"] = json!(to);
    v.to_string()
}

#[tokio::test]
async fn the_email_is_sent_when_the_document_is_made_with_the_docx_attached_and_not_again_when_it_is_served() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = fake_smtp().await;
    let h = handler_with(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))), Some(email_cfg(port)));
    let body = with_address(&payload(&[("en", "1"), ("es-419", "1")]), "reader@example.org");
    let key = h.make(noop, &body, &RunInfo::once("task-a")).await.unwrap();
    {
        let sent = got.lock().unwrap();
        assert_eq!(sent.len(), 1, "one message");
        assert!(sent[0].contains("To: reader@example.org") && sent[0].contains(&format!("passages_{key}.docx")) && sent[0].contains("wordprocessingml.document"), "{}", sent[0]);
    }
    // as DOC's Python: a document that is served again from the cache is not mailed again (the Python sends inside the `file_needs_update` branch)
    h.make(noop, &body, &RunInfo::once("task-b")).await.unwrap();
    assert_eq!(got.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn no_address_no_email_and_an_unreachable_relay_is_a_finding_not_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = fake_smtp().await;
    let h = handler_with(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))), Some(email_cfg(port)));
    h.make(noop, &payload(&[("en", "1"), ("es-419", "1")]), &run()).await.unwrap();
    assert!(got.lock().unwrap().is_empty(), "a request with no address sends nothing");
    // a relay nobody listens on: the document is still delivered; the findings say the mail was not sent (the last attempt is final)
    let dir2 = tempfile::tempdir().unwrap();
    let dead = { tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port() };
    let h2 = handler_with(dir2.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))), Some(email_cfg(dead)));
    let key = h2.make(noop, &with_address(&payload(&[("en", "2"), ("es-419", "2")]), "reader@example.org"), &run()).await.unwrap();
    assert!(docx_path(&Dirs::new(dir2.path().to_path_buf()), &key).exists());
    let findings: Vec<Value> = serde_json::from_slice(&std::fs::read(Dirs::new(dir2.path().to_path_buf()).findings_path(&key)).unwrap()).unwrap();
    assert!(findings.iter().any(|f| f["code"] == "email_not_sent"), "{findings:?}");
}
