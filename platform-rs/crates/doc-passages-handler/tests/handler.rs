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
                let rows = [row("https://content.example.org/WycliffeAssociates/en_ulb", "ulb", "en", "English"), row("https://content.example.org/WycliffeAssociates/es-419_ulb", "ulb", "es-419", "Spanish"),
                    // gu: a ULB repository whose books have no verse text, and a regular (per-book) one that has it; hi: both have it
                    row("https://content.example.org/WA-Catalog/gu_ulb", "ulb", "gu", "Gujarati"), row("https://content.example.org/Someone/gu_jud_text_reg", "reg", "gu", "Gujarati"),
                    row("https://content.example.org/WA-Catalog/hi_ulb", "ulb", "hi", "Hindi"), row("https://content.example.org/Someone/hi_jud_text_reg", "reg", "hi", "Hindi"),
                    // qxr: a made-up language the catalog says reads right to left; pes: flagged left to right by the catalog, right to left by the reviewed override list
                    row("https://content.example.org/WA-Catalog/qxr_ulb", "ulb", "qxr", "Qxr").replace(r#""direction":"ltr""#, r#""direction":"rtl""#), row("https://content.example.org/WA-Catalog/pes_ulb", "ulb", "pes", "Pes"),
                    // zh: only notes and questions are Primary (its Bible text, WA-Catalog/zh_cuv, is the Rust-only augmented row of the snapshot); my: a ULB; zq: notes only, no Bible text anywhere
                    row("https://content.example.org/WA-Catalog/zh_tn", "tn", "zh", "Chinese"), row("https://content.example.org/WA-Catalog/zh_tq", "tq", "zh", "Chinese"),
                    row("https://content.example.org/WA-Catalog/my_ulb", "ulb", "my", "Burmese"), row("https://content.example.org/WA-Catalog/zq_tn", "tn", "zq", "Zq"),
                    // qxs: a ULB whose book has a defect in the source (markup in the text of verse 2): DOC shows it as it is and says where it is
                    row("https://content.example.org/WA-Catalog/qxs_ulb", "ulb", "qxs", "Qxs")];
                format!(r#"{{"data":{{"git_repo":[{}]}}}}"#, rows.join(","))
            }
            Query::Augmented => r#"{"data":{"git_repo":[]}}"#.to_string(),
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
                let usfm = match r.segment.as_str() {
                    "gu_ulb" => "\\id JUD\n\\h Jude\n\\c 1\n\\p\n\\v 1\n\\v 2\n\\v 3\n".to_string(),
                    "gu_jud_text_reg" => jude("gu-reg"),
                    "hi_ulb" => jude("hi-ulb"),
                    "hi_jud_text_reg" => jude("hi-reg"),
                    "zh_cuv" => jude("zh-cuv"),
                    "my_ulb" => jude("my-ulb"),
                    "qxs_ulb" => "\\id JUD\n\\h Jude\n\\c 1\n\\p\n\\v 1 qxs one\n\\v 2 qxs <b>two</b>\n\\v 3 qxs three\n".to_string(),
                    _ => jude(tag),
                };
                Acquired { url: r.url.clone(), segment: r.segment.clone(), reader: Arc::new(MemRepo::new().with("66-JUD.usfm", &usfm)), freshness: Freshness::Fetched, age_secs: 0, refresh_error: None, root: None }
            })
            .collect();
        std::future::ready(Acquisition { acquired, failed: Vec::new() })
    }
}

/// The tests of the handler's own fallback (a type with no verse text gives way to the next) run with the offer list as DOC has it (`offer_needs_verse_text: false`): that is the case the fallback is the safety net for.
fn handler_with(dir: &std::path::Path, compat: Compat, git: FakeGit, email: Option<EmailConfig>) -> PassagesHandler<FakeCatalog, FakeGit, MemStore> {
    handler_offering(dir, compat, git, email, false)
}

fn handler_offering(dir: &std::path::Path, compat: Compat, git: FakeGit, email: Option<EmailConfig>, offer_needs_verse_text: bool) -> PassagesHandler<FakeCatalog, FakeGit, MemStore> {
    let app = Arc::new(App::new(FakeCatalog, git, Arc::new(NoNames), AppConfig { offer_needs_verse_text, ..AppConfig::default() }));
    PassagesHandler {
        app,
        store: Arc::new(MemStore::new()),
        cfg: PassagesConfig { dirs: Dirs::new(dir.to_path_buf()), fresh_for: Duration::from_secs(3600), locate: Duration::from_secs(20), provision: Duration::from_secs(20), compat, clock: Clock::fixed(1_700_000_000), email, email_body_template: None, labeler: doc_l10n::Labeler::shipped(), findings: true },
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
    assert!(text(&rows[1]["cells"][0]).contains("en three and four") && text(&rows[1]["cells"][0]).contains("Text of the bridge 3-4."));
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
    fake_smtp_on(0).await
}

/// The same on a given port (0: any), for a relay that comes up after the first attempt of a job.
async fn fake_smtp_on(port: u16) -> (u16, Arc<std::sync::Mutex<Vec<String>>>) {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.unwrap();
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
async fn the_email_is_sent_when_the_document_is_made_and_again_for_each_request_served_from_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = fake_smtp().await;
    let git = FakeGit(Arc::new(AtomicUsize::new(0)));
    let h = handler_with(dir.path(), Compat::as_built(), git.clone(), Some(email_cfg(port)));
    let body = with_address(&payload(&[("en", "1"), ("es-419", "1")]), "reader@example.org");
    let key = h.make(noop, &body, &RunInfo::once("task-a")).await.unwrap();
    {
        let sent = got.lock().unwrap();
        assert_eq!(sent.len(), 1, "one message for the fresh document");
        assert!(sent[0].contains("To: reader@example.org") && sent[0].contains(&format!("passages_{key}.docx")) && sent[0].contains("wordprocessingml.document"), "{}", sent[0]);
    }
    // stage 3b: the same request again is served from the cache (nothing cloned) and the person who asked for the email gets it (Python sent none here)
    let clones = git.0.load(Ordering::SeqCst);
    assert_eq!(h.make(noop, &body, &RunInfo::once("task-b")).await.unwrap(), key);
    assert_eq!(git.0.load(Ordering::SeqCst), clones, "a cache hit clones nothing");
    {
        let sent = got.lock().unwrap();
        assert_eq!(sent.len(), 2, "one more message for the cache hit");
        assert!(sent[1].contains("To: reader@example.org") && sent[1].contains(&format!("passages_{key}.docx")), "{}", sent[1]);
    }
    // another address on a cached document: that address gets it; a cached request with no address sends nothing
    h.make(noop, &with_address(&payload(&[("en", "1"), ("es-419", "1")]), "other@example.org"), &RunInfo::once("task-c")).await.unwrap();
    assert!(got.lock().unwrap()[2].contains("To: other@example.org"));
    h.make(noop, &payload(&[("en", "1"), ("es-419", "1")]), &RunInfo::once("task-d")).await.unwrap();
    assert_eq!(got.lock().unwrap().len(), 3, "no address, no email, cached or not");
}

#[tokio::test]
async fn one_job_sends_one_email_however_often_it_is_run_again_fresh_or_cached() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = fake_smtp().await;
    let h = handler_with(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))), Some(email_cfg(port)));
    let body = with_address(&payload(&[("en", "1"), ("es-419", "1")]), "reader@example.org");
    // a redelivery of the job that sent (same task id): the document is cached now, the email step finds its record and does not send again
    let first = RunInfo { task_id: "task-x".into(), attempt: 1, max_attempts: 3 };
    let key = h.make(noop, &body, &first).await.unwrap();
    for attempt in 2..=3 {
        let again = RunInfo { task_id: "task-x".into(), attempt, max_attempts: 3 };
        assert_eq!(h.make(noop, &body, &again).await.unwrap(), key);
    }
    assert_eq!(got.lock().unwrap().len(), 1, "one job, one email");
    // the same for a job whose document was already cached when it came: its first run sends, its retries do not
    let second = RunInfo { task_id: "task-y".into(), attempt: 1, max_attempts: 3 };
    h.make(noop, &body, &second).await.unwrap();
    h.make(noop, &body, &RunInfo { attempt: 2, ..second.clone() }).await.unwrap();
    assert_eq!(got.lock().unwrap().len(), 2, "task-y sent once, on its cache hit");
}

#[tokio::test]
async fn a_refused_send_is_a_retry_of_the_job_and_the_retry_sends_once_when_the_relay_is_back() {
    let dir = tempfile::tempdir().unwrap();
    // a relay nobody listens on yet: a transient refusal on a non-final attempt fails the job for a retry; the document is kept (fresh)
    let port = { tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port() };
    let h = handler_with(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))), Some(email_cfg(port)));
    let body = with_address(&payload(&[("en", "1"), ("es-419", "1")]), "reader@example.org");
    let run = |attempt| RunInfo { task_id: "task-r".into(), attempt, max_attempts: 3 };
    let err = h.make(noop, &body, &run(1)).await.unwrap_err();
    assert!(format!("{err:?}").contains("email_retry"), "{err:?}");
    // the relay comes up on the same port: the retry finds the fresh document, serves it and sends the email
    let (_, got) = fake_smtp_on(port).await;
    let key = h.make(noop, &body, &run(2)).await.unwrap();
    assert!(docx_path(&Dirs::new(dir.path().to_path_buf()), &key).exists());
    assert_eq!(got.lock().unwrap().len(), 1, "the retry sent it");
    h.make(noop, &body, &run(3)).await.unwrap();
    assert_eq!(got.lock().unwrap().len(), 1, "and a further retry does not send it again");
}

#[tokio::test]
async fn a_failed_send_on_a_cache_hit_is_a_finding_and_a_later_success_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let body = with_address(&payload(&[("en", "1"), ("es-419", "1")]), "reader@example.org");
    // the document is made with no email asked for
    let (port, got) = fake_smtp().await;
    let dead = { tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port() };
    let git = FakeGit(Arc::new(AtomicUsize::new(0)));
    let key = handler_with(dir.path(), Compat::as_built(), git.clone(), Some(email_cfg(port))).make(noop, &payload(&[("en", "1"), ("es-419", "1")]), &RunInfo::once("t0")).await.unwrap();
    let findings_path = Dirs::new(dir.path().to_path_buf()).findings_path(&key);
    let codes = || -> Vec<String> { serde_json::from_slice::<Vec<Value>>(&std::fs::read(&findings_path).unwrap()).unwrap().iter().map(|f| f["code"].as_str().unwrap().to_string()).collect() };
    assert!(!codes().iter().any(|c| c.starts_with("email_")));
    // a request for the email, served from the cache, with a relay that is down: the document is delivered, the findings say the mail was not sent
    let down = handler_with(dir.path(), Compat::as_built(), git.clone(), Some(email_cfg(dead)));
    assert_eq!(down.make(noop, &body, &RunInfo::once("t1")).await.unwrap(), key);
    assert_eq!(codes().iter().filter(|c| *c == "email_not_sent").count(), 1, "{:?}", codes());
    // and the next request, relay up: sent, and the stale finding is gone
    let up = handler_with(dir.path(), Compat::as_built(), git, Some(email_cfg(port)));
    up.make(noop, &body, &RunInfo::once("t2")).await.unwrap();
    assert_eq!(got.lock().unwrap().len(), 1);
    assert!(!codes().iter().any(|c| c.starts_with("email_")), "{:?}", codes());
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

fn two_lang_payload(lang0: &str, lang1: &str) -> String {
    let list: Vec<Value> = [lang0, lang1]
        .iter()
        .map(|lang| json!({"is_available": true, "reference": {"book_code": "jud", "book_name": "Jude", "end_chapter": null, "end_chapter_verse_ref": null, "lang_code": lang, "start_chapter": 1, "start_chapter_verse_ref": "1-2"}}))
        .collect();
    json!({"bible_references": list, "lang0_code": lang0, "lang0_name": lang0, "lang1_code": lang1, "lang1_name": lang1}).to_string()
}

fn cell_text(cell: &Value) -> String {
    if cell.is_null() {
        return String::new();
    }
    cell["paragraphs"].as_array().unwrap().iter().flat_map(|p| p["runs"].as_array().unwrap()).filter(|r| r["kind"] != "marker").map(|r| r["text"].as_str().unwrap().to_string()).collect::<Vec<_>>().join("")
}

/// gu offers ULB (no verse text in any book) and Regular (text); hi offers both with text. DOC's own choice is ULB for both. gu is read from Regular and its text is filled; hi stays on ULB.
#[tokio::test]
async fn a_ulb_with_no_verse_text_gives_way_to_the_regular_resource_and_a_ulb_with_text_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let h = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))));
    let key = h.make(noop, &two_lang_payload("gu", "hi"), &run()).await.unwrap();
    let dirs = Dirs::new(dir.path().to_path_buf());
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&dirs, &key)).unwrap()).unwrap();
    let rows = job["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(cell_text(&rows[0]["cells"][0]).contains("gu-reg one"), "gu is filled from the regular resource: {}", cell_text(&rows[0]["cells"][0]));
    assert!(cell_text(&rows[0]["cells"][1]).contains("hi-ulb one"), "hi has text in its ULB, so it is read from the ULB: {}", cell_text(&rows[0]["cells"][1]));
    let findings: Vec<Value> = serde_json::from_slice(&std::fs::read(dirs.findings_path(&key)).unwrap()).unwrap();
    let chosen = |lang: &str| findings.iter().find(|f| f["code"] == "resource_type_chosen" && f["lang"] == lang).unwrap_or_else(|| panic!("{findings:?}"))["message"].as_str().unwrap().to_string();
    assert!(chosen("gu").contains("reg resource") && chosen("gu").contains("has none"), "{}", chosen("gu"));
    assert!(chosen("hi").contains("ulb resource") && chosen("hi").contains("DOC's choice"), "{}", chosen("hi"));
    assert!(!findings.iter().any(|f| f["code"] == "usfm_not_found"), "the abandoned type's reasons are not reported: {findings:?}");
}

/// The language whose first type has text is read once: no second acquisition for it.
#[tokio::test]
async fn a_language_whose_choice_has_text_is_acquired_once() {
    let dir = tempfile::tempdir().unwrap();
    let git = FakeGit(Arc::new(AtomicUsize::new(0)));
    let h = handler(dir.path(), Compat::as_built(), git.clone());
    // the types of each language are asked (the app clones to find them): count only the handler's own acquisition calls by comparing with a gu run
    h.make(noop, &two_lang_payload("hi", "es-419"), &run()).await.unwrap();
    let plain = git.0.load(Ordering::SeqCst);
    let dir2 = tempfile::tempdir().unwrap();
    let git2 = FakeGit(Arc::new(AtomicUsize::new(0)));
    handler(dir2.path(), Compat::as_built(), git2.clone()).make(noop, &two_lang_payload("gu", "es-419"), &run()).await.unwrap();
    assert_eq!(git2.0.load(Ordering::SeqCst), plain + 1, "only the language with no text costs one more acquisition");
}

/// With the offer list as the platform has it (a USFM type whose files have no verse text is not offered), gu offers only the Regular resource: it is DOC's choice over that
/// offer, read at once, with no second acquisition and no fallback finding; hi keeps its ULB.
#[tokio::test]
async fn an_empty_ulb_is_not_offered_so_the_regular_resource_is_the_choice_from_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let h = handler_offering(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))), None, true);
    let key = h.make(noop, &two_lang_payload("gu", "hi"), &run()).await.unwrap();
    let dirs = Dirs::new(dir.path().to_path_buf());
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&dirs, &key)).unwrap()).unwrap();
    let rows = job["rows"].as_array().unwrap();
    assert!(cell_text(&rows[0]["cells"][0]).contains("gu-reg one"), "{}", cell_text(&rows[0]["cells"][0]));
    assert!(cell_text(&rows[0]["cells"][1]).contains("hi-ulb one"), "{}", cell_text(&rows[0]["cells"][1]));
    let findings: Vec<Value> = serde_json::from_slice(&std::fs::read(dirs.findings_path(&key)).unwrap()).unwrap();
    let chosen = |lang: &str| findings.iter().find(|f| f["code"] == "resource_type_chosen" && f["lang"] == lang).unwrap_or_else(|| panic!("{findings:?}"))["message"].as_str().unwrap().to_string();
    assert!(chosen("gu").contains("reg resource") && chosen("gu").contains("DOC's choice"), "{}", chosen("gu"));
    assert!(chosen("hi").contains("ulb resource") && chosen("hi").contains("DOC's choice"), "{}", chosen("hi"));
}

#[tokio::test]
async fn a_right_to_left_language_reaches_the_job_and_the_table_from_the_catalog_and_from_the_reviewed_override_list() {
    let dir = tempfile::tempdir().unwrap();
    let h = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))));
    let request = |lang0: &str, lang1: &str| two_lang_payload(lang0, lang1);
    let docs = Dirs::new(dir.path().to_path_buf());
    let job_of = |key: &str| -> Value { serde_json::from_slice(&std::fs::read(job_path(&docs, key)).unwrap()).unwrap() };
    let bidi_visual = |key: &str| {
        let xml = String::from_utf8(docx_parts(&docx_path(&docs, key)).into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap();
        xml.contains("<w:bidiVisual/>")
    };
    // the catalog's own flag: the second language is right to left, the first is not: a left-to-right table, the second column right to left
    let key = h.make(noop, &request("en", "qxr"), &run()).await.unwrap();
    let job = job_of(&key);
    assert_eq!(job["rtl"], json!({"columns": [{"lang": "en", "rtl": false}, {"lang": "qxr", "rtl": true}]}), "{job}");
    assert!(!bidi_visual(&key));
    // the override list: `pes` is flagged left to right by the catalog and reads right to left; as the first language it makes the table bidi visual
    let key = h.make(noop, &request("pes", "en"), &run()).await.unwrap();
    assert_eq!(job_of(&key)["rtl"], json!({"columns": [{"lang": "pes", "rtl": true}, {"lang": "en", "rtl": false}]}));
    assert!(bidi_visual(&key));
    // a left-to-right request has no layout in its job and no markup in its document
    let key = h.make(noop, &two_lang_payload("en", "es-419"), &run()).await.unwrap();
    assert!(job_of(&key).get("rtl").is_none());
    assert!(!bidi_visual(&key));
}

/// Chinese has Bible text only as `WA-Catalog/zh_cuv` (catalog status Active, not Primary): the augmented row gives it a `cuv` type, so a Chinese + Burmese request now has text in
/// both columns and no notice; before, the Chinese column had the reference lines only.
#[tokio::test]
async fn a_chinese_and_burmese_request_has_chinese_text_from_the_augmented_cuv_repository() {
    let dir = tempfile::tempdir().unwrap();
    let h = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))));
    let key = h.make(noop, &two_lang_payload("zh", "my"), &run()).await.unwrap();
    let dirs = Dirs::new(dir.path().to_path_buf());
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&dirs, &key)).unwrap()).unwrap();
    let rows = job["rows"].as_array().unwrap();
    assert!(cell_text(&rows[0]["cells"][0]).contains("zh-cuv one"), "zh is read from zh_cuv: {}", cell_text(&rows[0]["cells"][0]));
    assert!(cell_text(&rows[0]["cells"][1]).contains("my-ulb one"), "{}", cell_text(&rows[0]["cells"][1]));
    assert!(job.get("empty_verse_languages").is_none() && job.get("verse_notices").is_none(), "text in both columns: no notice");
    assert!(rows[0]["cells"][0].get("no_text_note").is_none());
    let findings: Vec<Value> = serde_json::from_slice(&std::fs::read(dirs.findings_path(&key)).unwrap()).unwrap();
    assert!(!findings.iter().any(|f| f["code"] == "no_usfm_resource" || f["code"] == "no_verse_text_notice"), "{findings:?}");
    let chosen = findings.iter().find(|f| f["code"] == "resource_type_chosen" && f["lang"] == "zh").unwrap_or_else(|| panic!("{findings:?}"));
    assert!(chosen["message"].as_str().unwrap().contains("cuv resource"), "{chosen}");
}

/// A language with no Bible text anywhere (here `zq`, notes only) still says so: the notice above the table in plain words, the line under every reference of its column, the
/// findings file's notice record; the other column is untouched. An English request with text everywhere has neither.
#[tokio::test]
async fn a_language_with_no_bible_text_says_so_above_the_table_and_under_each_reference() {
    let dir = tempfile::tempdir().unwrap();
    let h = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))));
    let key = h.make(noop, &two_lang_payload("zq", "my"), &run()).await.unwrap();
    let dirs = Dirs::new(dir.path().to_path_buf());
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&dirs, &key)).unwrap()).unwrap();
    assert_eq!(job["empty_verse_languages"], json!(["zq"]));
    assert_eq!(job["verse_notices"], json!(["No Bible text is available for zq in the source catalog, so its verse cells are empty."]));
    let rows = job["rows"].as_array().unwrap();
    assert_eq!(rows[0]["cells"][0]["no_text_note"], "No text is available for this passage.");
    assert!(rows[0]["cells"][1].get("no_text_note").is_none());
    let xml = String::from_utf8(docx_parts(&docx_path(&dirs, &key)).into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap();
    assert!(xml.contains("No Bible text is available for zq in the source catalog, so its verse cells are empty."));
    assert_eq!(xml.matches("No text is available for this passage.").count(), 1);
    let findings: Vec<Value> = serde_json::from_slice(&std::fs::read(dirs.findings_path(&key)).unwrap()).unwrap();
    assert!(findings.iter().any(|f| f["code"] == "no_usfm_resource" && f["lang"] == "zq"), "the reason stays in the findings: {findings:?}");
    assert!(findings.iter().any(|f| f["code"] == "no_verse_text_notice" && f["lang"] == "zq"), "{findings:?}");
    // control: English and Spanish, text in every cell: neither the notice nor the line, and no new key in the job
    let key = h.make(noop, &two_lang_payload("en", "es-419"), &run()).await.unwrap();
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&dirs, &key)).unwrap()).unwrap();
    assert!(job.get("verse_notices").is_none() && !job.to_string().contains("no_text_note"));
    let xml = String::from_utf8(docx_parts(&docx_path(&dirs, &key)).into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap();
    assert!(!xml.contains("No text is available") && !xml.contains("No Bible text"));
}

/// For a person to open in Word or LibreOffice: with `DOC_PASSAGES_NOTICE_SAMPLES_OUT` set, the documents of the two tests above and a partial-coverage one are copied there.
#[tokio::test]
async fn the_empty_column_and_empty_cell_samples_are_kept_when_asked() {
    let Ok(out) = std::env::var("DOC_PASSAGES_NOTICE_SAMPLES_OUT") else { return };
    std::fs::create_dir_all(&out).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let h = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))));
    let dirs = Dirs::new(dir.path().to_path_buf());
    for (name, body) in [("zh-my", two_lang_payload("zh", "my")), ("zq-my-no-bible-text", two_lang_payload("zq", "my")), ("my-es-partial", payload_two_books())] {
        let key = h.make(noop, &body, &run()).await.unwrap();
        std::fs::copy(docx_path(&dirs, &key), std::path::Path::new(&out).join(format!("{name}.docx"))).unwrap();
    }
}

/// my and es-419, Jude 1:1-2 and Matthew 1:1: the fake catalogs have Jude only, so the Matthew cells have no text (partial coverage) in both columns.
fn payload_two_books() -> String {
    let r = |lang: &str, book: &str, name: &str, v: &str| json!({"is_available": true, "reference": {"book_code": book, "book_name": name, "end_chapter": null, "end_chapter_verse_ref": null, "lang_code": lang, "start_chapter": 1, "start_chapter_verse_ref": v}});
    json!({"bible_references": [r("my", "jud", "Jude", "1-2"), r("es-419", "jud", "Jude", "1-2"), r("my", "mat", "Matthew", "1"), r("es-419", "mat", "Matthew", "1")], "lang0_code": "my", "lang0_name": "my", "lang1_code": "es-419", "lang1_name": "es-419"}).to_string()
}

/// DOC does not repair USFM (captain's decision): a defect in the source is shown as the source has it, and the finding says where it is.
#[tokio::test]
async fn a_defect_in_the_source_is_reported_with_its_place_and_the_text_is_not_repaired() {
    let dir = tempfile::tempdir().unwrap();
    let h = handler(dir.path(), Compat::as_built(), FakeGit(Arc::new(AtomicUsize::new(0))));
    let key = h.make(noop, &two_lang_payload("en", "qxs"), &run()).await.unwrap();
    let dirs = Dirs::new(dir.path().to_path_buf());
    let job: Value = serde_json::from_slice(&std::fs::read(job_path(&dirs, &key)).unwrap()).unwrap();
    let rows = job["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(cell_text(&rows[0]["cells"][1]).contains("qxs one"), "{}", cell_text(&rows[0]["cells"][1]));
    let findings: Vec<Value> = serde_json::from_slice(&std::fs::read(dirs.findings_path(&key)).unwrap()).unwrap();
    let hit = findings.iter().find(|f| f["code"] == "html-in-text").unwrap_or_else(|| panic!("{findings:?}"));
    assert_eq!(hit["origin"], "source");
    assert_eq!(hit["lang"], "qxs");
    assert_eq!(hit["book"], "jud");
    assert_eq!(hit["chapter"], 1);
    assert_eq!(hit["verse"], 2);
    assert!(!findings.iter().any(|f| f["code"] == "usfm_repaired"), "{findings:?}");
    // a clean source has no finding of its own origin
    assert!(!findings.iter().any(|f| f["origin"] == "source" && f["lang"] == "en"), "{findings:?}");
}
