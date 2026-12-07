#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! STET's words from the catalog: the twelve approved languages and English are exactly what the generated table and the bridge-note wording gave (so no STET document
//! changed); a language with no approved set is English (or an error, as before); a fixture language, approved in tests only, is read; the key says which labels were used.

#[path = "../../doc-l10n/tests/support/label_fixture.rs"]
mod label_fixture;

use doc_l10n::{Group, Labeler, Step};
use doc_stet::{build_job, build_job_with, label_language, labels_for, python_key, stet_key, stet_key_with, strings_for, BuildOutput, Compat, NowParts, StetRequest};
use label_fixture::*;

fn request(lang0: &str, lang1: &str) -> StetRequest {
    StetRequest { lang0_code: lang0.into(), lang1_code: lang1.into(), use_increased_line_spacing: false }
}

fn empty() -> BuildOutput {
    BuildOutput { entries: Vec::new(), definition_blocks: Vec::new(), findings: Vec::new() }
}

const NOW: NowParts = NowParts { year: 2026, month: 11, day: 26, hour: 9, minute: 5, second: 7 };

/// Every comparison the generated table allowed is still equal: for each of the 13 languages the catalog's words, read through the labeler, are the table's, byte for byte,
/// and so is the bridge note; the job a STET document is made from carries them.
#[test]
fn the_twelve_languages_and_english_read_from_the_catalog_equal_the_generated_table() {
    let shipped = Labeler::shipped();
    for lang in doc_stet::string_languages() {
        let table = strings_for(lang).unwrap();
        let read = labels_for(&shipped, lang).unwrap();
        assert_eq!(read.header, table.header, "{lang}");
        assert_eq!(read.footer, table.footer, "{lang}");
        assert_eq!(read.date_format, table.date_format, "{lang}");
        assert_eq!(read.columns, table.columns.map(str::to_string), "{lang}");
        assert_eq!(read.bridge_note, table.bridge_note, "{lang}: the bridge note is the wording that has always been used (its catalog text is a draft, not read)");
        assert_eq!((read.set.language.as_str(), read.set.step), (lang, Step::Exact), "{lang}");
        assert!(!read.set.fell_back());
        // the document made from it
        let job = build_job(&request(lang, "en"), empty(), &NOW, &Compat::as_built()).unwrap();
        assert_eq!((job.header_phrase.as_str(), job.footer_phrase.as_str(), job.date_format.as_str()), (table.header, table.footer, table.date_format), "{lang}");
        assert_eq!(job.column_headers, table.columns.map(str::to_string), "{lang}");
        assert_eq!(job.bridge_note, table.bridge_note, "{lang}");
        assert!(job.footer_text.starts_with(&format!("{} ", table.footer)), "{lang}");
    }
}

#[test]
fn a_language_without_an_approved_set_is_what_it_was() {
    let shipped = Labeler::shipped();
    for lang in ["xx", "en-gb", "es", "ur-deva"] {
        assert!(labels_for(&shipped, lang).is_err(), "{lang}: STET has no strings for it, as DOC's KeyError");
        assert!(build_job(&request(lang, "en"), empty(), &NOW, &Compat::as_built()).is_err(), "{lang}");
        assert_eq!(stet_key(&request(lang, "en"), &Compat::as_built()), python_key(&request(lang, "en")), "{lang}: no approved labels, no change of key");
    }
    assert_eq!(stet_key(&request("en", "es-419"), &Compat::as_built()), python_key(&request("en", "es-419")), "English labels leave DOC's key alone, whatever the target");
}

#[test]
fn stet_follows_the_source_language_one_switch() {
    assert_eq!(label_language(&request("es-419", "en")), "es-419");
    assert_eq!(label_language(&request("en", "es-419")), "en");
    // a document from English to a language with approved labels is English: the target does not choose the labels
    let job = build_job(&request("en", "es-419"), empty(), &NOW, &Compat::as_built()).unwrap();
    assert_eq!(job.header_phrase, "Spiritual Terms Evaluation Tool (STET)");
}

#[test]
fn a_fixture_language_approved_in_tests_is_read_and_its_key_says_so() {
    let l = labeler();
    let job = build_job_with(&l, &request(COMPLETE, "en"), empty(), &NOW, &Compat::as_built()).unwrap();
    assert_eq!(job.header_phrase, "[qaa] Spiritual Terms Evaluation Tool (STET)");
    assert_eq!(job.footer_text, "[qaa] Generated on 2026.11.26 09:05:07", "the language's date format is the one applied");
    assert_eq!(job.column_headers, ["[qaa] Source Reference", "[qaa] Target Reference", "[qaa] Status", "[qaa] OK"].map(str::to_string));
    assert_eq!(job.bridge_note, "[qaa] Text of the bridge {}.", "an approved bridge note in the label language is read");
    // the key: DOC's, then the version of the labels used
    let r = request(COMPLETE, "en");
    let key = stet_key_with(&l, &r, &Compat::as_built());
    assert_eq!(key, format!("{}_l{}", python_key(&r), l.resolve(Group::Stet, COMPLETE).version));
    // an approved label changes: the key changes; a label of another group, or of an unused language, does not
    assert_ne!(stet_key_with(&labeler_with(&[(COMPLETE, "stet_header", "[qaa] Header")]), &r, &Compat::as_built()), key);
    assert_eq!(stet_key_with(&labeler_with(&[(COMPLETE, "passages_title", "[qaa] Other")]), &r, &Compat::as_built()), key);
    assert_eq!(stet_key_with(&labeler_with(&[(DOC_INCOMPLETE, "stet_header", "[qac] Other")]), &r, &Compat::as_built()), key);
    // an English source leaves the key as it was even with the fixture around
    assert_eq!(stet_key_with(&l, &request("en", COMPLETE), &Compat::as_built()), python_key(&request("en", COMPLETE)));
}

#[test]
fn a_fixture_gateway_fallback_gives_the_gateways_words_and_says_so() {
    let l = labeler();
    let labels = labels_for(&l, GATEWAY_ONLY).unwrap();
    assert_eq!((labels.set.requested.as_str(), labels.set.language.as_str(), labels.set.step), ("qab", "qaa", Step::Gateway));
    assert_eq!(labels.header, "[qaa] Spiritual Terms Evaluation Tool (STET)");
    let finding = labels.set.finding(Group::Stet).unwrap();
    assert_eq!((finding["code"].as_str(), finding["severity"].as_str(), finding["step"].as_str(), finding["lang"].as_str()), (Some("labels_fell_back"), Some("info"), Some("gateway"), Some("qab")));
    // the key carries the words that are written (the gateway's), so the same words are the same key part
    let k = stet_key_with(&l, &request(GATEWAY_ONLY, "en"), &Compat::as_built());
    assert!(k.ends_with(&format!("_l{}", l.resolve(Group::Stet, COMPLETE).version)), "{k}");
}

#[test]
fn the_stet_set_is_judged_on_its_own_group() {
    // qac's DOC set is incomplete but its STET set is complete: STET reads it (each group is whole-or-nothing on its own); a language with nothing approved is not a STET language
    let l = labeler();
    assert_eq!(labels_for(&l, DOC_INCOMPLETE).unwrap().set.language, DOC_INCOMPLETE);
    assert!(labels_for(&l, "qzz").is_err());
}

// ---- the approval switch (`DOC_L10N_APPROVAL=draft`) ----

fn drafts(on: bool) -> Labeler {
    Labeler::with_store(doc_l10n::shipped_store(if on { doc_l10n::Approval::Draft } else { doc_l10n::Approval::Required }))
}

#[test]
fn the_switch_leaves_stets_approved_labels_alone_and_a_draft_notice_marks_the_set_and_moves_the_key() {
    let compat = Compat::as_built();
    for lang in ["es-419", "fr", "id", "ceb", "gu", "pt-br", "ru", "sw", "tl", "tpi", "vi"] {
        let (off, on) = (labels_for(&drafts(false), lang).unwrap(), labels_for(&drafts(true), lang).unwrap());
        // the seven approved labels and the bridge note are as they were (the bridge note stays the approved text or the legacy table, never a draft)
        assert_eq!((&on.header, &on.footer, &on.date_format, &on.columns, &on.bridge_note), (&off.header, &off.footer, &off.date_format, &off.columns, &off.bridge_note), "{lang}");
        // off: the English notice and the approved set's key; on: the language's draft notice, a marked set and another version
        assert_eq!(off.no_verse_note, "No Bible text is available for {} in the source catalog, so its verse cells are empty.", "{lang}");
        assert!(!off.set.draft && on.set.draft, "{lang}");
        assert_ne!(on.no_verse_note, off.no_verse_note, "{lang}");
        assert!(on.no_verse_note.contains("{}"), "{lang}: the language's name goes where the placeholder is");
        assert_ne!(on.set.version, off.set.version, "{lang}: the notice is part of the words the key follows");
        let r = request(lang, "en");
        assert_ne!(stet_key_with(&drafts(true), &r, &compat), stet_key_with(&drafts(false), &r, &compat), "{lang}");
        assert_eq!(on.set.findings(Group::Stet).len(), 1, "{lang}");
        assert_eq!(on.set.findings(Group::Stet)[0]["code"], "labels_used_draft");
        assert!(off.set.findings(Group::Stet).is_empty());
    }
    // a language with no draft notice (bg: no batch has drafted it) and English: no change at all
    for lang in ["bg", "en"] {
        let (off, on) = (labels_for(&drafts(false), lang).unwrap(), labels_for(&drafts(true), lang).unwrap());
        assert_eq!(on.set, off.set, "{lang}");
        assert_eq!(on.no_verse_note, off.no_verse_note, "{lang}");
        assert_eq!(stet_key_with(&drafts(true), &request(lang, "en"), &compat), stet_key_with(&drafts(false), &request(lang, "en"), &compat), "{lang}");
    }
    // no draft of nl, ne, hi in STET: STET has no strings for them, with the switch on as off
    for lang in ["nl", "ne", "hi"] {
        assert!(labels_for(&drafts(true), lang).is_err(), "{lang}");
    }
}
