#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The labeler: the chain, the approval gate, the whole-set rule, the catalog version and the cache-key suffix, over the shipped catalog (English, the 12 STET languages)
//! and over a TEST-ONLY fixture language that is approved here and nowhere else (`tests/support/label_fixture.rs`).

#[path = "support/label_fixture.rs"]
mod label_fixture;

use doc_l10n::{key_suffix, Group, LabelSet, Labeler, Step};
use label_fixture::*;

const STET_12: [&str; 12] = ["bg", "ceb", "es-419", "fr", "gu", "id", "pt-br", "ru", "sw", "tl", "tpi", "vi"];

#[test]
fn english_and_languages_without_an_approved_set_are_english_with_the_old_key() {
    let shipped = Labeler::shipped();
    for group in [Group::Doc, Group::Passages, Group::Stet] {
        for lang in ["en", "", "en-gb", "es", "es-419", "xx", "aoa-x-dialect", "ur-deva"] {
            // STET's twelve are approved, and a language whose gateway is one of them reads it (rule C): not English, tested below
            if group == Group::Stet && (STET_12.contains(&lang) || lang == "aoa-x-dialect") {
                continue;
            }
            let set = shipped.resolve(group, lang);
            assert!(set.is_english(), "{group:?} {lang}");
            assert!(set.messages.is_empty(), "an English set reads the English catalog: {group:?} {lang}");
            assert_eq!(key_suffix([&set]), "", "{group:?} {lang}: an English label set leaves the key as it was");
            // every label is the English text, as `text` and `fmt` give it
            assert_eq!(set.fmt("doc_chapter_label", &[("number", "7".into())]), doc_l10n::fmt("doc_chapter_label", &[("number", "7".into())]));
        }
    }
    // a language that is not English and has no approved set says so (the finding); English does not
    let es = Labeler::shipped().resolve(Group::Doc, "es-419");
    assert!(es.fell_back());
    assert_eq!((es.requested.as_str(), es.language.as_str(), es.step), ("es-419", "en", Step::English));
    for lang in ["en", "en-gb", ""] {
        assert!(!Labeler::shipped().resolve(Group::Doc, lang).fell_back(), "{lang}");
        assert!(Labeler::shipped().resolve(Group::Doc, lang).finding(Group::Doc).is_none());
    }
}

#[test]
fn a_language_whose_gateway_has_approved_stet_labels_reads_them_by_rule_c() {
    let s = Labeler::shipped().resolve(Group::Stet, "aoa-x-dialect");
    assert_eq!(s.step, Step::Gateway, "{s:?}");
    assert!(STET_12.contains(&s.language.as_str()), "{}", s.language);
    assert!(s.fell_back() && s.finding(Group::Stet).is_some());
    assert!(Labeler::shipped().resolve(Group::Doc, "aoa-x-dialect").is_english(), "DOC has no approved set of any language");
}

#[test]
fn the_shipped_catalog_has_no_test_language_and_the_twelve_stet_languages_answer_for_stet_only() {
    let store = doc_l10n::store();
    let mut have: Vec<&str> = store.languages();
    have.sort_unstable();
    assert_eq!(have, STET_12.to_vec(), "no language but the twelve is compiled in; no fixture text is shipped");
    for lang in STET_12 {
        let stet = Labeler::shipped().resolve(Group::Stet, lang);
        assert_eq!((stet.language.as_str(), stet.step), (lang, Step::Exact), "{lang}");
        assert_eq!(stet.messages.len(), 7, "{lang}: header, footer, date format, four column titles");
        assert!(!stet.fell_back());
        assert!(key_suffix([&stet]).starts_with("_l") && key_suffix([&stet]).len() == 10, "{lang}: an approved non-English set puts its version in the key");
        // the other groups of those languages are not approved: English, with the finding
        for group in [Group::Doc, Group::Passages] {
            assert!(Labeler::shipped().resolve(group, lang).is_english(), "{lang} {group:?}");
        }
    }
}

#[test]
fn a_complete_approved_set_is_used_and_its_words_are_the_documents() {
    let l = labeler();
    let set = l.resolve(Group::Doc, COMPLETE);
    assert_eq!((set.language.as_str(), set.step), (COMPLETE, Step::Exact));
    assert_eq!(set.fmt("doc_chapter_label", &[("number", "3".into())]), "[qaa] Chapter 3");
    assert_eq!(set.text("common_list_separator"), " | ");
    assert_eq!(set.resource_type_name("tn-condensed").as_deref(), Some("[qaa] Condensed Translation Notes"));
    assert_eq!(set.resource_type_name("udb"), None, "a code with no name has none, as before");
    assert!(!set.fell_back() && set.finding(Group::Doc).is_none());
    // a label outside the group is read from English, never from the language
    assert_eq!(set.text("finding_email_in_doubt"), doc_l10n::text("finding_email_in_doubt"));
}

#[test]
fn the_chain_steps_exact_parent_gateway_and_english() {
    let l = labeler();
    let step = |g: Group, lang: &str| {
        let s = l.resolve(g, lang);
        (s.language, s.step)
    };
    assert_eq!(step(Group::Doc, "qaa"), ("qaa".to_string(), Step::Exact));
    assert_eq!(step(Group::Doc, "QAA"), ("qaa".to_string(), Step::Exact), "tags are case-folded");
    assert_eq!(step(Group::Doc, "qaa-x-dialect"), ("qaa".to_string(), Step::Parent), "a regional or private-use tag reads its parent language");
    assert_eq!(step(Group::Doc, "qaa-latn"), ("en".to_string(), Step::English), "a script subtag is not a child of the plain language");
    assert_eq!(step(Group::Doc, "qab"), ("qaa".to_string(), Step::Gateway), "a language with no labels of its own reads its approved gateway language");
    assert_eq!(step(Group::Doc, "qzz"), ("en".to_string(), Step::English));
}

#[test]
fn an_incomplete_set_is_not_used_per_string_but_per_set() {
    let l = labeler();
    // qac: one id of the DOC group is a draft: no string of qac is used for the DOC group, not even the approved ones
    let doc = l.resolve(Group::Doc, DOC_INCOMPLETE);
    assert_eq!((doc.language.as_str(), doc.step), ("en", Step::English));
    assert_eq!(doc.text("doc_testament_old"), "Old Testament");
    assert_eq!(doc.fmt("doc_chapter_label", &[("number", "1".into())]), "Chapter 1", "an approved string of an incomplete set is not mixed in");
    // the same language's other groups are complete and are used
    assert_eq!(l.resolve(Group::Passages, DOC_INCOMPLETE).language, DOC_INCOMPLETE);
    assert_eq!(l.resolve(Group::Stet, DOC_INCOMPLETE).language, DOC_INCOMPLETE);
    // a stale approval (English changed after it) makes a set incomplete too
    assert_eq!(l.resolve(Group::Doc, DOC_STALE).language, "en");
    assert_eq!(l.resolve(Group::Passages, DOC_STALE).language, DOC_STALE);
    // a draft is never read: with the approval removed there is no readable message
    assert!(l.store().readable(DOC_INCOMPLETE, "doc_testament_both").is_none());
    assert!(l.store().readable(DOC_STALE, "doc_chapter_label").is_none());
}

#[test]
fn gateway_fallback_with_a_fixture_and_curated_order() {
    let l = labeler();
    // qab: no catalog, one gateway (qaa)
    let s = l.resolve(Group::Doc, GATEWAY_ONLY);
    assert_eq!((s.requested.as_str(), s.language.as_str(), s.step), ("qab", "qaa", Step::Gateway));
    assert_eq!(s.fmt("doc_chapter_label", &[("number", "2".into())]), "[qaa] Chapter 2");
    let f = s.finding(Group::Doc).expect("a fallback is said");
    assert_eq!(f["code"], "labels_fell_back");
    assert_eq!(f["severity"], "info");
    assert_eq!((f["lang"].as_str(), f["label_language"].as_str(), f["step"].as_str()), (Some("qab"), Some("qaa"), Some("gateway")));
    assert!(f["message"].as_str().unwrap().contains("qab") && f["message"].as_str().unwrap().contains("qaa") && f["message"].as_str().unwrap().contains("gateway"));
    // qae: two gateways, qac first (curated), qaa second: for DOC qac is incomplete so qaa answers; for Passages qac is complete and answers
    assert_eq!(l.resolve(Group::Doc, TWO_GATEWAYS).language, "qaa");
    let p = l.resolve(Group::Passages, TWO_GATEWAYS);
    assert_eq!((p.language.as_str(), p.step), (DOC_INCOMPLETE, Step::Gateway));
    // English at the end: a gateway with nothing approved gives English, with the step English
    let e = l.resolve(Group::Doc, "qzz");
    assert_eq!(e.step, Step::English);
    assert_eq!(e.finding(Group::Doc).unwrap()["step"], "english");
    // a parent is a fallback worth saying, with its step
    assert_eq!(l.resolve(Group::Doc, "qaa-x-dialect").finding(Group::Doc).unwrap()["step"], "parent");
}

#[test]
fn the_version_moves_when_an_approved_label_changes_and_not_otherwise() {
    let base = labeler().resolve(Group::Doc, COMPLETE);
    assert_eq!(base.version.len(), 8);
    let suffix = key_suffix([&base]);
    assert_eq!(suffix, format!("_l{}", base.version));
    // the same words again: the same version
    assert_eq!(labeler().resolve(Group::Doc, COMPLETE).version, base.version);
    // an approved label of the group changes: the version moves
    let changed = labeler_with(&[(COMPLETE, "doc_chapter_label", "[qaa] Chapitre {number}")]).resolve(Group::Doc, COMPLETE);
    assert_ne!(changed.version, base.version);
    assert_ne!(key_suffix([&changed]), suffix);
    // a label of another group changes: this group's version does not
    let other = labeler_with(&[(COMPLETE, "passages_title", "[qaa] Other")]);
    assert_eq!(other.resolve(Group::Doc, COMPLETE).version, base.version);
    assert_ne!(other.resolve(Group::Passages, COMPLETE).version, labeler().resolve(Group::Passages, COMPLETE).version);
    // a language that is not used does not move it: qac's text changed, a qaa document is as it was
    let unused = labeler_with(&[(DOC_INCOMPLETE, "passages_title", "[qac] Other")]);
    assert_eq!(unused.resolve(Group::Doc, COMPLETE).version, base.version);
    // the words, not the language, are what the version says: a gateway answered by qaa has qaa's version
    assert_eq!(labeler().resolve(Group::Doc, GATEWAY_ONLY).version, base.version);
    // a language that fell back to English has the English key (no suffix), whatever the unused language says
    assert_eq!(key_suffix([&labeler_with(&[(DOC_INCOMPLETE, "doc_chapter_label", "[qac] x")]).resolve(Group::Doc, DOC_INCOMPLETE)]), "");
}

#[test]
fn the_suffix_has_one_part_per_distinct_non_english_label_set_in_order() {
    let l = labeler();
    let (en, qaa, qab, qac) = (l.resolve(Group::Passages, "en"), l.resolve(Group::Passages, COMPLETE), l.resolve(Group::Passages, GATEWAY_ONLY), l.resolve(Group::Passages, DOC_INCOMPLETE));
    assert_eq!(key_suffix([&en, &en]), "");
    assert_eq!(key_suffix([&en, &qaa]), format!("_l{}", qaa.version));
    assert_eq!(key_suffix([&qaa, &qab]), format!("_l{}", qaa.version), "two languages with the same words are one part");
    assert_eq!(key_suffix([&qaa, &qac]), format!("_l{}_l{}", qaa.version, qac.version));
    assert_eq!(key_suffix([&qac, &en, &qaa]), format!("_l{}_l{}", qac.version, qaa.version), "request order");
}

#[test]
fn a_label_set_crosses_a_process_boundary_as_json() {
    let set = labeler().resolve(Group::Doc, GATEWAY_ONLY);
    let back: LabelSet = serde_json::from_str(&serde_json::to_string(&set).unwrap()).unwrap();
    assert_eq!(back, set);
    assert_eq!(back.fmt("doc_chapter_label", &[("number", "9".into())]), "[qaa] Chapter 9");
}
