#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The language list and the augmentation, against DOC's own list. `tests/fixtures/languages/` is made by `ci/languages_oracle.py` from a read of the live
//! data API (2026-12-04): the Primary answer reduced to one row per distinct language (1,031), the `bg` answer, and what DOC's own Python functions
//! (`lang_codes_and_names`, `add_data_not_supplied_by_data_api`, cut out of the source with `ast` and run unchanged) answer on them.
//!
//! What these prove: the offered list is DOC's (1,032 with `bg`) in both modes whatever the small query does; a failed small query never empties it; nothing outside
//! the Primary languages and the six wanted repositories (and `bg`) can enter, even when the API answers more than was asked; the one named difference
//! (Indonesian's national name) is the only change in DOC's list after a book-list request.

use std::future::Future;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use doc_app::{App, AppConfig};
use doc_contract::{FindingCode, Mode};
use doc_lookup::augment;
use doc_lookup::catalog::Query;
use doc_model::model::BookCode;
use doc_model::names::{NameProvider, ProvidedName};
use doc_ports::{Acquisition, Acquirer, Catalog, CatalogError, CatalogSnapshot, Deadline, RepoRequest};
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

#[derive(Clone)]
struct FakeGit;
impl Acquirer for FakeGit {
    fn acquire(&self, _repos: &[RepoRequest], _deadline: Deadline) -> impl Future<Output = Acquisition> + Send {
        std::future::ready(Acquisition { acquired: Vec::new(), failed: Vec::new() })
    }
}

#[derive(Clone)]
enum Answer {
    Body(String),
    Fail,
}

#[derive(Clone)]
struct FakeCatalog {
    primary: Arc<String>,
    augmented: Arc<Mutex<Answer>>,
    augmented_calls: Arc<AtomicUsize>,
    next: Arc<AtomicU64>,
}

impl Catalog for FakeCatalog {
    fn snapshot(&self, query: Query, _deadline: Deadline) -> impl Future<Output = Result<Arc<CatalogSnapshot>, CatalogError>> + Send {
        let result = match query {
            Query::Primary => Ok(Arc::new(CatalogSnapshot::new(1, query, Arc::new(self.primary.as_bytes().to_vec()), false, 0))),
            Query::Augmented => {
                self.augmented_calls.fetch_add(1, Ordering::SeqCst);
                match self.augmented.lock().unwrap().clone() {
                    Answer::Body(b) => Ok(Arc::new(CatalogSnapshot::new(100 + self.next.fetch_add(1, Ordering::SeqCst), query, Arc::new(b.into_bytes()), false, 0))),
                    Answer::Fail => Err(CatalogError::Unavailable { attempts: 6, last: "timeout".into() }),
                }
            }
        };
        std::future::ready(result)
    }
}

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/languages");

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{FIXTURE}/{name}")).unwrap()
}

type Entry = (String, String, bool);

fn expected(key: &str) -> Vec<Entry> {
    let v: Value = serde_json::from_str(&fixture("expected.json")).unwrap();
    serde_json::from_value(v[key].clone()).unwrap()
}

/// What the data API answers to the wanted-URL query: the six rows, the API's word for each type (`tn` for `en_tn_condensed`).
fn wanted_answer() -> String {
    let rows: Vec<Value> = augment::snapshot()
        .rows
        .iter()
        .map(|r| {
            let l = &r.language;
            let api_type = if r.resource_type == "tn-condensed" { "tn" } else { r.resource_type.as_str() };
            json!({"repo_url": r.repo_url, "content": {"resource_type": api_type, "language": {"english_name": l.english_name, "ietf_code": l.ietf_code, "national_name": l.national_name, "direction": l.direction}}})
        })
        .collect();
    json!({"data": {"git_repo": rows}}).to_string()
}

fn row(url: &str, rt: &str, code: &str, english: &str, national: &str) -> Value {
    json!({"repo_url": url, "content": {"resource_type": rt, "language": {"english_name": english, "ietf_code": code, "national_name": national, "direction": "ltr"}}})
}

fn app_with(primary: String, answer: Answer) -> (App<FakeCatalog, FakeGit>, FakeCatalog) {
    let catalog = FakeCatalog { primary: Arc::new(primary), augmented: Arc::new(Mutex::new(answer)), augmented_calls: Arc::new(AtomicUsize::new(0)), next: Arc::new(AtomicU64::new(0)) };
    let cfg = AppConfig { augmented_wait: Duration::from_secs(5), ..AppConfig::default() };
    (App::new(catalog.clone(), FakeGit, Arc::new(NoNames), cfg), catalog)
}

fn app(answer: Answer) -> (App<FakeCatalog, FakeGit>, FakeCatalog) {
    app_with(fixture("primary_languages.json"), answer)
}

async fn list(app: &App<FakeCatalog, FakeGit>, mode: Mode) -> (Vec<Entry>, Vec<doc_contract::Finding>) {
    let o = app.languages(mode).await.unwrap();
    (o.value.into_iter().map(|e| (e.0, e.1, e.2)).collect(), o.findings)
}

#[tokio::test]
async fn the_offered_list_is_docs_in_both_modes() {
    let plain = expected("plain");
    assert_eq!(plain.len(), 1032, "DOC offers 1,031 Primary languages and bg");
    for mode in [Mode::AsBuilt, Mode::Fixed] {
        let (app, _) = app(Answer::Body(wanted_answer()));
        let (got, findings) = list(&app, mode).await;
        assert_eq!(got, plain, "{mode:?}: the list DOC's own function answers, entry for entry and in order");
        assert!(findings.is_empty(), "{mode:?}: {findings:?}");
    }
}

/// DOC's list after a book-list request has the literal "Bahasa Indonesian" as a second Indonesian entry (1,033). The platform has the API's name, which is the
/// entry already there: the list stays 1,032. This is the named difference and the only one.
#[tokio::test]
async fn after_a_book_list_request_the_only_difference_is_the_indonesian_name() {
    let plain = expected("plain");
    let after = expected("after_book_list");
    assert_eq!(after.len(), 1033);
    let extra: Vec<&Entry> = after.iter().filter(|e| !plain.contains(e)).collect();
    assert_eq!(extra, vec![&("id".to_string(), "Bahasa Indonesian".to_string(), true)], "what DOC adds is the literal name and nothing else");
    assert_eq!(after.iter().filter(|e| plain.contains(e)).count(), 1032);
    let (app, _) = app(Answer::Body(wanted_answer()));
    app.book_codes_for_lang("en", false, Mode::AsBuilt).await.unwrap();
    let (got, _) = list(&app, Mode::AsBuilt).await;
    assert_eq!(got, plain, "the API's name is the one the Primary rows have: no second entry");
    // and the books of the augmented repositories were really offered (the augmentation ran): pollution is keyed on the same cached list
    let (got_fixed, _) = list(&app, Mode::Fixed).await;
    assert_eq!(got_fixed, plain);
}

#[tokio::test]
async fn a_failed_small_query_never_empties_the_list() {
    let plain = expected("plain");
    for mode in [Mode::AsBuilt, Mode::Fixed] {
        let (app, catalog) = app(Answer::Fail);
        let (got, findings) = list(&app, mode).await;
        assert_eq!(got, plain, "{mode:?}: the snapshot's bg row stands in; DOC would answer []");
        if mode == Mode::Fixed {
            assert!(findings.iter().any(|f| f.code == FindingCode::CatalogServedStale && f.detail.contains("snapshot")), "{findings:?}");
        } else {
            assert!(findings.is_empty(), "as_built answers carry no findings");
        }
        // a second request inside the memory does not ask again (a broken small query costs no waiting)
        let (again, _) = list(&app, mode).await;
        assert_eq!(again, plain);
        assert_eq!(catalog.augmented_calls.load(Ordering::SeqCst), 1);
    }
    // garbage and an answer without data are failures of the same kind
    for body in ["not json", r#"{"errors":[{"message":"boom"}]}"#, r#"{"data":{"git_repo":"nope"}}"#, r#"{"data":{"git_repo":[]}}"#] {
        let (app, _) = app(Answer::Body(body.to_string()));
        assert_eq!(list(&app, Mode::AsBuilt).await.0, plain, "{body}");
        assert_eq!(list(&app, Mode::Fixed).await.0, plain, "{body}");
    }
}

/// The primary list still decides: an empty Primary answer is an empty list in as_built, as in DOC (only the small query's failure is not believed).
#[tokio::test]
async fn an_empty_primary_answer_is_still_an_empty_list_in_as_built() {
    let (app, _) = app_with(r#"{"data":{"git_repo":[]}}"#.to_string(), Answer::Body(wanted_answer()));
    assert!(list(&app, Mode::AsBuilt).await.0.is_empty());
}

#[tokio::test]
async fn nothing_outside_the_primary_languages_and_the_wanted_rows_can_enter() {
    let plain = expected("plain");
    let codes = |l: &[Entry]| -> std::collections::BTreeSet<String> { l.iter().map(|e| e.0.clone()).collect() };
    let primary_codes: std::collections::BTreeSet<String> = {
        let v: Value = serde_json::from_str(&fixture("primary_languages.json")).unwrap();
        v["data"]["git_repo"].as_array().unwrap().iter().map(|r| r["content"]["language"]["ietf_code"].as_str().unwrap().to_string()).collect()
    };
    assert!(!primary_codes.contains("bg"), "bg has no Primary content");
    let mut allowed = primary_codes.clone();
    allowed.insert("bg".into());

    // the API answers the wanted rows and more: another repository of a language DOC offers, a language DOC does not offer, a second Bulgarian repository
    // under another owner (DOC's own query keeps only WA-Catalog), and the wanted rows with other names
    let mut v: Value = serde_json::from_str(&wanted_answer()).unwrap();
    let rows = v["data"]["git_repo"].as_array_mut().unwrap();
    rows.push(row("https://content.bibletranslationtools.org/WA-Catalog/zz_ulb", "ulb", "zz", "Zedish", "Zed"));
    rows.push(row("https://content.bibletranslationtools.org/Tech_Advance/bul_bpb", "bpb", "bg", "Bulgarian", "Other name"));
    rows.push(row("https://content.bibletranslationtools.org/WA-Catalog/id_ulb", "ulb", "id", "Indonesian", "Bahasa Indonesia"));
    rows.push(row("https://content.bibletranslationtools.org/WA-Catalog/qq_bpb", "bpb", "qq", "Qish", "Qi"));
    for mode in [Mode::AsBuilt, Mode::Fixed] {
        let (app, _) = app(Answer::Body(v.to_string()));
        let (got, _) = list(&app, mode).await;
        assert_eq!(codes(&got), allowed, "{mode:?}");
        assert_eq!(got, plain, "{mode:?}");
        assert_eq!(got.iter().filter(|e| e.0 == "bg").count(), 1);
    }

    // the same for the repositories: the Fixed catalog rows are the Primary rows plus exactly the wanted URLs (DOC's six and the Rust-only zh_cuv)
    let (app, _) = app(Answer::Body(v.to_string()));
    let rows = app.catalog_rows(Deadline::after(Duration::from_secs(10))).await.unwrap();
    let primary_count = serde_json::from_str::<Value>(&fixture("primary_languages.json")).unwrap()["data"]["git_repo"].as_array().unwrap().len();
    let added: Vec<&str> = rows[primary_count..].iter().map(|r| r.repo_url.as_str()).collect();
    let wanted: Vec<&str> = augment::snapshot().wanted.iter().map(|w| w.repo_url.as_str()).collect();
    assert_eq!(rows.len(), primary_count + 7);
    assert_eq!(added, wanted, "in the order of the wanted list, nothing else");
    assert!(rows.iter().all(|r| r.language.ietf_code != "zz" && r.language.ietf_code != "qq"));
    let tn = rows.iter().find(|r| r.repo_url.ends_with("en_tn_condensed")).unwrap();
    assert_eq!(tn.resource_type, "tn-condensed", "the API says tn; DOC's name is the wanted entry's override");
}

/// With the small query failed the repositories are still DOC's six and the Rust-only zh_cuv, from the snapshot, in both modes.
#[tokio::test]
async fn the_seven_repositories_are_offered_when_the_small_query_fails() {
    let (app, _) = app(Answer::Fail);
    let rows = app.catalog_rows(Deadline::after(Duration::from_secs(10))).await.unwrap();
    let added: Vec<(&str, &str)> = rows.iter().rev().take(7).rev().map(|r| (r.repo_url.rsplit('/').next().unwrap(), r.resource_type.as_str())).collect();
    assert_eq!(added, vec![("bg_bpb", "bpb"), ("en_tn_condensed", "tn-condensed"), ("id_tbi", "tbi"), ("id_ayt", "ayt"), ("id_tq", "tq"), ("id_tw", "tw"), ("zh_cuv", "cuv")]);
    // zh has no Primary Bible text in the fixture's catalog; the Rust-only row gives it a USFM type
    let zh: Vec<&str> = rows.iter().filter(|r| r.language.ietf_code == "zh").map(|r| r.resource_type.as_str()).collect();
    assert!(zh.contains(&"cuv"), "{zh:?}");
}
