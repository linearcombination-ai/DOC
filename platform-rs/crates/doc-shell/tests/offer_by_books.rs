#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The offer list by the chosen books (`?for_books=true`), through the route, with fake clones that hold real files: DOC's wizard asks for it in step 3; a call without it keeps the
//! language-wide offer (Passages, STET and the other callers). Task doc-rs-offer-list-book-aware.

mod support;

use doc_contract::Mode;
use serde_json::{json, Value};
use support::*;

const TEXT: &str = "\\id MAT\n\\c 1\n\\p\n\\v 1 In the beginning\n";
const BARE: &str = "\\id LUK\n\\h Luke\n\\c 1\n\\s1 Heading\n\\p\n\\v 1\n\\v 2\n";

/// Language `gu` with: a ULB that has text for Matthew only (Luke is bare), a Translation Notes repository whose Luke files are empty and whose Matthew has a note, a Translation
/// Questions repository with a Luke question, and a Translation Words repository with no entry.
async fn gu() -> Env {
    let rows = [
        row("https://content.example.org/o/gu_ulb", "ulb", "gu"),
        row("https://content.example.org/o/gu_tn", "tn", "gu"),
        row("https://content.example.org/o/gu_tq", "tq", "gu"),
        row("https://content.example.org/o/gu_tw", "tw", "gu"),
    ];
    let env = start(vec![Step::Ok(catalog_body(&rows))], Knobs::default()).await;
    env.git.put("gu_ulb", "41-MAT.usfm", TEXT.as_bytes());
    env.git.put("gu_ulb", "42-LUK.usfm", BARE.as_bytes());
    env.git.put("gu_tn", "luk/01/01.md", b"");
    env.git.put("gu_tn", "luk/01/02.md", b"  \n");
    env.git.put("gu_tn", "mat/01/01.md", b"a note");
    env.git.put("gu_tq", "luk/01/01.md", b"a question");
    env.git.put("gu_tw", "README.md", b"the words");
    env
}

fn codes(body: &Value) -> Vec<String> {
    body.as_array().unwrap().iter().map(|e| e[0].as_str().unwrap().to_string()).collect()
}

async fn offered(env: &Env, path: &str) -> Vec<String> {
    let (status, body, _) = env.get(path, Mode::Fixed).await;
    assert_eq!(status, 200, "{path}: {body}");
    codes(&body)
}

#[tokio::test]
async fn without_the_flag_the_offer_is_language_wide_as_before() {
    let env = gu().await;
    // the ULB has text (Matthew), a notes directory exists for Luke, Translation Words is always offered: Luke chosen changes nothing
    assert_eq!(offered(&env, "/resource_types/gu/luk").await, ["tn", "tq", "tw", "ulb"]);
    assert_eq!(offered(&env, "/resource_types/gu/luk?for_books=false").await, ["tn", "tq", "tw", "ulb"]);
    assert_eq!(offered(&env, "/resource_types/gu/mat").await, ["tn", "tw", "ulb"]);
}

#[tokio::test]
async fn with_the_flag_a_type_is_offered_only_if_it_has_text_for_a_chosen_book() {
    let env = gu().await;
    // Luke: the ULB is bare for Luke (its text is Matthew's), the Luke notes are empty files, Translation Words has no entry: only the Questions are offered
    assert_eq!(offered(&env, "/resource_types/gu/luk?for_books=true").await, ["tq"]);
    // Matthew: the ULB and the Notes have text, there are no Matthew questions
    assert_eq!(offered(&env, "/resource_types/gu/mat?for_books=true").await, ["tn", "ulb"]);
    // both: each type has text for one of the books
    assert_eq!(offered(&env, "/resource_types/gu/luk,mat?for_books=true").await, ["tn", "tq", "ulb"]);
    assert_eq!(offered(&env, "/resource_types/gu/luk,mat?for_books=1").await, ["tn", "tq", "ulb"]);
    // a book none of them has
    assert_eq!(offered(&env, "/resource_types/gu/rev?for_books=true").await, Vec::<String>::new());
    // asked again (the probes are remembered per cloned version) the answer is the same
    assert_eq!(offered(&env, "/resource_types/gu/luk?for_books=true").await, ["tq"]);
    // the language-wide answer is still what it was after the book-aware ones
    assert_eq!(offered(&env, "/resource_types/gu/luk").await, ["tn", "tq", "tw", "ulb"]);
}

#[tokio::test]
async fn translation_words_with_an_entry_stays_offered_with_any_book() {
    let rows = [row("https://content.example.org/o/gu_tw", "tw", "gu")];
    let env2 = start(vec![Step::Ok(catalog_body(&rows))], Knobs::default()).await;
    env2.git.put("gu_tw", "bible/kt/god.md", b"# God\n\nthe creator");
    for books in ["luk", "mat", "rev", "gen,rev"] {
        assert_eq!(offered(&env2, &format!("/resource_types/gu/{books}?for_books=true")).await, ["tw"], "{books}");
    }
}

#[tokio::test]
async fn the_findings_route_takes_the_flag_too_and_a_bad_flag_is_refused() {
    let env = gu().await;
    let (status, body, _) = env.get("/findings/resource_types/gu/luk?for_books=true", Mode::Fixed).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(codes(&body["data"]), ["tq"], "{body}");
    assert_eq!(body["findings"], json!([]));
    let (status, body, _) = env.get("/resource_types/gu/luk?for_books=maybe", Mode::Fixed).await;
    assert_eq!(status, 422, "{body}");
}

/// What cannot be judged stays offered (a deliberate fail-open): a ULB file that cannot be decoded. The offer keeps the type, the findings route says why, and a book that
/// has a readable bare file is still left out.
#[tokio::test]
async fn what_cannot_be_judged_stays_offered_and_the_findings_route_says_why() {
    let rows = [row("https://content.example.org/o/ga_ulb", "ulb", "ga"), row("https://content.example.org/o/ga_tn", "tn", "ga")];
    let env = start(vec![Step::Ok(catalog_body(&rows))], Knobs::default()).await;
    env.git.put("ga_ulb", "42-LUK.usfm", &[0xff, 0xfe, 0x41]);
    env.git.put("ga_tn", "luk/01/01.md", &[0xff, 0xfe, 0x41]);
    assert_eq!(offered(&env, "/resource_types/ga/luk?for_books=true").await, ["tn", "ulb"]);
    let (status, body, _) = env.get("/findings/resource_types/ga/luk?for_books=true", Mode::Fixed).await;
    assert_eq!(status, 200, "{body}");
    let text = body.to_string();
    assert!(text.contains("repo_unreadable"), "{text}");
    assert!(text.contains("stays offered"), "{text}");
}
