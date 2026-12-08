#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The direction of a heart language reaches the interleaver's parts (`Part.is_rtl`), and from them the Word writer's `Job::rtl`. Before this step the API's `direction` was
//! read into `RepoInfo` and then dropped on the way to the books (the USFM book JSON had no direction key, the Dto took the default, the bible commentary reader said
//! left to right), so no part of any language was ever right to left. The language here is a made-up code (`qxr`) with a made-up repository: no Arabic-script language file
//! is involved, and no catalog draft.

use std::collections::HashMap;
use std::sync::Arc;

use doc_jobs::core_stage::run_core_with_readers;
use doc_jobs::pipeline::{direction_of, label_lang_of, label_sets, RepoInfo};
use doc_l10n::Labeler;
use doc_lookup::reader::{MemRepo, RepoReader};
use serde_json::{json, Value};

const USFM: &str = "\\id JUD\n\\h Jude\n\\mt Jude\n\\c 1\n\\p\n\\v 1 In the beginning was the word.\n\\v 2 And the word was good.\n";

fn request(lang: &str) -> Value {
    json!({"assembly_strategy_kind": "lbo", "document_request_source": "ui", "resource_requests": [{"lang_code": lang, "resource_type": "ulb", "book_code": "jud"}]})
}

fn parts_for(lang: &str, direction: &str) -> Vec<Value> {
    let raw = request(lang);
    let valid = doc_request::request::validate(&raw).unwrap();
    let labels = label_sets(&Labeler::shipped(), &valid);
    let infos = vec![RepoInfo { index: 0, url: format!("https://example.invalid/{lang}_ulb"), segment: format!("{lang}_ulb"), resource_type: "ulb".into(), lang_name: "Test".into(), localized_lang_name: "Test".into(), direction: direction.into() }];
    let mut readers: HashMap<String, Arc<dyn RepoReader>> = HashMap::new();
    readers.insert(format!("{lang}_ulb"), Arc::new(MemRepo::new().with("51-JUD.usfm", USFM)));
    let out = run_core_with_readers(&raw, &infos, &[], &readers, "proposed_look", true, false, &labels, None, true).expect("the core runs");
    out.parts.as_array().cloned().unwrap_or_default()
}

#[test]
fn the_api_direction_is_read_case_insensitively_and_anything_but_rtl_is_left_to_right() {
    assert!(direction_of("rtl").is_rtl());
    assert!(direction_of(" RTL ").is_rtl());
    for other in ["ltr", "LTR", "", "bidi", "x"] {
        assert!(!direction_of(other).is_rtl(), "{other:?}");
    }
}

#[test]
fn a_right_to_left_heart_language_gives_parts_that_say_so_and_a_left_to_right_one_does_not() {
    let rtl = parts_for("qxr", "rtl");
    assert!(!rtl.is_empty());
    let flagged: Vec<bool> = rtl.iter().map(|p| p["is_rtl"].as_bool().unwrap()).collect();
    assert!(flagged.iter().any(|r| *r), "the verse text of a right-to-left language is a right-to-left part: {rtl:?}");
    let ltr = parts_for("qxr", "ltr");
    assert!(ltr.iter().all(|p| p["is_rtl"] == json!(false)), "left to right: no part is flagged");
    // the same text, only the flag differs: the content of every part is what it was
    let contents = |v: &[Value]| v.iter().map(|p| p["content"].clone()).collect::<Vec<_>>();
    assert_eq!(contents(&rtl), contents(&ltr));
}

#[test]
fn the_label_language_of_a_document_is_the_first_languages_words_and_none_for_english() {
    let labels_of = |lang: &str| {
        let valid = doc_request::request::validate(&request(lang)).unwrap();
        label_lang_of(&label_sets(&Labeler::shipped(), &valid), &valid)
    };
    // no draft here (the approval switch is off in this store): every language reads English, whose label language is none
    assert_eq!(labels_of("en"), None);
    assert_eq!(labels_of("qxr"), None);
}

#[test]
fn a_reviewed_override_wins_over_the_api_flag_for_the_language_and_its_regions_only() {
    // Western Persian is flagged left to right by the API (the plan's example); its own name is Arabic script, so the reviewed override says right to left
    let wrong = parts_for("pes", "ltr");
    assert!(wrong.iter().any(|p| p["is_rtl"] == json!(true)), "the override reached the parts: {wrong:?}");
    let region = parts_for("pes-IR", "ltr");
    assert!(region.iter().any(|p| p["is_rtl"] == json!(true)));
    // a language with no entry is the API's: a made-up one left to right stays so, and the API's `rtl` still wins where no entry says otherwise
    assert!(parts_for("qxr", "ltr").iter().all(|p| p["is_rtl"] == json!(false)));
    assert!(parts_for("qxr", "rtl").iter().any(|p| p["is_rtl"] == json!(true)));
    // the same text with and without the override (the flag the API gave): only the flag differs
    let contents = |v: &[Value]| v.iter().map(|p| p["content"].clone()).collect::<Vec<_>>();
    assert_eq!(contents(&parts_for("pes", "ltr")), contents(&parts_for("pes", "rtl")));
}
