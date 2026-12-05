//! The web catalog routes over a real socket: what is served under `required` and under `draft`, the ETag, the tag check.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use doc_l10n::{Approval, WebStore};
use serde_json::Value;

async fn serve(approval: Approval) -> String {
    let router = doc_l10n_svc::routes(Arc::new(WebStore::new(approval)));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    format!("http://{addr}")
}

/// The languages that have web drafts, read from the directory (a batch of languages adds files only).
fn drafted() -> Vec<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../doc-l10n/catalog/web/common/draft");
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").filter(|s| !s.ends_with(".states")).map(str::to_string)).collect();
    v.sort();
    v
}

async fn get(base: &str, path: &str) -> reqwest::Response {
    reqwest::get(format!("{base}{path}")).await.unwrap()
}

#[tokio::test]
async fn under_required_only_english_is_offered_and_no_draft_is_served() {
    let base = serve(Approval::Required).await;
    let list: Value = get(&base, "/l10n/web/languages").await.json().await.unwrap();
    assert_eq!(list["approval"], "required");
    assert_eq!(list["languages"].as_array().unwrap().len(), 1);
    assert_eq!(list["languages"][0]["code"], "en");
    for lang in drafted() {
        let lang = lang.as_str();
        let c: Value = get(&base, &format!("/l10n/web/catalog/{lang}")).await.json().await.unwrap();
        assert_eq!(c["approval"], "required");
        assert_eq!(c["language"], "en", "{lang}: nothing readable");
        assert!(c["messages"].as_object().unwrap().is_empty(), "{lang}: a draft leaked under `required`");
    }
}

#[tokio::test]
async fn under_draft_the_drafted_languages_are_offered_with_their_own_names_and_served_in_full() {
    let base = serve(Approval::Draft).await;
    let list: Value = get(&base, "/l10n/web/languages").await.json().await.unwrap();
    assert_eq!(list["approval"], "draft");
    let names: Vec<(String, String)> = list["languages"].as_array().unwrap().iter().map(|l| (l["code"].as_str().unwrap().to_string(), l["name"].as_str().unwrap().to_string())).collect();
    assert_eq!(names[0], ("en".to_string(), "English".to_string()), "English first");
    // every drafted language is offered; the six of the first round with the names they have always had
    let mut codes: Vec<&str> = names.iter().skip(1).map(|(c, _)| c.as_str()).collect();
    codes.sort_unstable();
    assert_eq!(codes, drafted().iter().map(String::as_str).collect::<Vec<_>>());
    for (code, name) in [("es-419", "Español (Latinoamérica)"), ("fr", "Français"), ("hi", "हिन्दी"), ("id", "Bahasa Indonesia"), ("ne", "नेपाली"), ("nl", "Nederlands")] {
        assert!(names.contains(&(code.to_string(), name.to_string())), "{code}={name}");
    }
    let fr: Value = get(&base, "/l10n/web/catalog/fr").await.json().await.unwrap();
    assert_eq!((fr["requested"].as_str(), fr["language"].as_str(), fr["approval"].as_str()), (Some("fr"), Some("fr"), Some("draft")));
    assert_eq!(fr["messages"]["common_back"], "Retour");
    assert_eq!(fr["messages"]["common_step_of"], "Étape {current} sur {total}");
    // a regional tag reads its parent; an unknown language is all English
    let ca: Value = get(&base, "/l10n/web/catalog/fr-CA").await.json().await.unwrap();
    assert_eq!((ca["requested"].as_str(), ca["language"].as_str()), (Some("fr-CA"), Some("fr")));
    let xx: Value = get(&base, "/l10n/web/catalog/xx").await.json().await.unwrap();
    assert_eq!(xx["language"], "en");
    assert!(xx["messages"].as_object().unwrap().is_empty());
}

#[tokio::test]
async fn the_etag_revalidates_and_nothing_is_cached_without_asking() {
    let base = serve(Approval::Draft).await;
    let first = get(&base, "/l10n/web/catalog/nl").await;
    assert_eq!(first.status(), 200);
    assert_eq!(first.headers()["cache-control"], "no-cache");
    assert_eq!(first.headers()["content-type"], "application/json");
    let etag = first.headers()["etag"].to_str().unwrap().to_string();
    let again = reqwest::Client::new().get(format!("{base}/l10n/web/catalog/nl")).header("If-None-Match", &etag).send().await.unwrap();
    assert_eq!(again.status(), 304);
    let other = reqwest::Client::new().get(format!("{base}/l10n/web/catalog/fr")).header("If-None-Match", &etag).send().await.unwrap();
    assert_eq!(other.status(), 200, "the ETag of one language is not the ETag of another");
    // the list too
    let l = get(&base, "/l10n/web/languages").await;
    let le = l.headers()["etag"].to_str().unwrap().to_string();
    assert_eq!(reqwest::Client::new().get(format!("{base}/l10n/web/languages")).header("If-None-Match", le).send().await.unwrap().status(), 304);
    // the version moves with the switch: the same language under `required` is another ETag
    let req_base = serve(Approval::Required).await;
    let req = get(&req_base, "/l10n/web/catalog/nl").await;
    assert_ne!(req.headers()["etag"].to_str().unwrap(), etag);
}

#[tokio::test]
async fn a_tag_that_is_not_a_tag_is_refused() {
    let base = serve(Approval::Draft).await;
    for bad in ["f%20r", "fr%2Fen", "a_very_long_tag_that_is_not_a_language_tag_at_all_x", "%3Cscript%3E"] {
        let r = get(&base, &format!("/l10n/web/catalog/{bad}")).await;
        assert_eq!(r.status(), 400, "{bad}");
        let body: Value = r.json().await.unwrap();
        assert_eq!(body["detail"], "not a language tag");
    }
    assert_eq!(get(&base, "/l10n/web/catalog/es_419").await.status(), 200, "an underscore is read as a hyphen");
    assert_eq!(get(&base, "/l10n/web/catalog/").await.status(), 404);
}
