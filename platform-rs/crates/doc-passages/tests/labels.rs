#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Passages' words from the catalog: an English document, and a document whose languages have no approved set, are what they were (the job, byte for byte, and the key);
//! with an approved set (a fixture language, approved in tests only) the bridge note is in the language of its column and the document's own words are the first language's;
//! the key says which labels were used.

#[path = "../../doc-l10n/tests/support/label_fixture.rs"]
mod label_fixture;

use doc_l10n::{Group, Labeler};
use doc_passages::build::{Built, Passage, PassageVerse, Row};
use doc_passages::job::{build_job, build_job_with, NowParts};
use doc_passages::{passages_key, passages_key_with, python_key, BibleReference, BibleReferenceWithAvailability, Compat, DocLabels, PassagesRequest};
use label_fixture::*;

fn request(lang0: &str, lang1: Option<&str>) -> PassagesRequest {
    PassagesRequest {
        lang0_code: lang0.into(),
        lang0_name: "First".into(),
        lang1_code: lang1.map(str::to_string),
        lang1_name: lang1.map(|_| "Second".to_string()),
        bible_references: vec![BibleReferenceWithAvailability {
            reference: BibleReference { lang_code: Some(lang0.into()), book_code: "jud".into(), book_name: "Jude".into(), start_chapter: 1, start_chapter_verse_ref: "3-4".into(), end_chapter: None, end_chapter_verse_ref: None },
            is_available: true,
        }],
    }
}

fn passage(text: &str) -> Passage {
    Passage {
        reference: BibleReference { lang_code: None, book_code: "jud".into(), book_name: "Jude".into(), start_chapter: 1, start_chapter_verse_ref: "3-4".into(), end_chapter: None, end_chapter_verse_ref: None },
        localized_reference: "Jude 1:3-4".into(),
        is_available: true,
        verses: vec![PassageVerse::asked("3", vec![text.into()], Some((3, 4)))],
    }
}

fn built(has_lang1: bool) -> Built {
    Built { rows: vec![Row { lang0: Some(passage("first column")), lang1: has_lang1.then(|| passage("second column")) }], has_lang1, findings: Vec::new() }
}

const NOW: NowParts = NowParts { year: 2026, month: 11, day: 26, hour: 9, minute: 5, second: 7 };

fn notes(job: &doc_passages::PassagesDocJob, column: usize) -> Vec<String> {
    job.rows[0].cells[column].as_ref().unwrap().paragraphs.iter().flat_map(|p| p.runs.iter()).filter_map(|r| if let doc_passages::Run::Note(t) = r { Some(t.clone()) } else { None }).collect()
}

#[test]
fn english_and_unapproved_languages_are_the_job_and_key_they_were() {
    let compat = Compat::as_built();
    // the shipped catalog has no approved Passages set of any language: every request is English labels
    for (a, b) in [("en", Some("es-419")), ("es-419", Some("en")), ("fr", None), ("xx", Some("yy"))] {
        let r = request(a, b);
        let old = build_job(&r, &built(b.is_some()), &NOW, &compat);
        assert_eq!(serde_json::to_string(&build_job_with(&Labeler::shipped(), &r, &built(b.is_some()), &NOW, &compat)).unwrap(), serde_json::to_string(&old).unwrap(), "{a}/{b:?}");
        assert!(old.title_text.is_none() && !serde_json::to_string(&old).unwrap().contains("title_text"), "the job file of an English document has no new field");
        assert_eq!(passages_key(&r, &compat), python_key(&r), "{a}/{b:?}: DOC's key");
        assert_eq!(notes(&old, 0), [" Text of the bridge 3-4."]);
        assert_eq!(old.footer_text, "Generated on 2026-11-26 09:05:07");
    }
    // a fixture around changes nothing for a language it does not carry
    let l = labeler();
    let r = request("en", Some("es-419"));
    assert_eq!(serde_json::to_string(&build_job_with(&l, &r, &built(true), &NOW, &compat)).unwrap(), serde_json::to_string(&build_job(&r, &built(true), &NOW, &compat)).unwrap());
    assert_eq!(passages_key_with(&l, &r, &compat), python_key(&r));
}

#[test]
fn each_column_has_its_languages_bridge_note_and_the_document_is_in_the_first_languages_words() {
    let compat = Compat::as_built();
    let l = labeler();
    // first language approved, second English
    let r = request(COMPLETE, Some("en"));
    let job = build_job_with(&l, &r, &built(true), &NOW, &compat);
    assert_eq!(job.title_text.as_deref(), Some("[qaa] Passages"));
    assert_eq!(job.header_text, "[qaa] Passages: First/Second");
    assert_eq!(job.footer_text, "[qaa] Generated on 2026-11-26 09:05:07");
    assert_eq!(notes(&job, 0), [" [qaa] Text of the bridge 3-4."]);
    assert_eq!(notes(&job, 1), [" Text of the bridge 3-4."], "the second column is English: its language has no approved set");
    // first English, second approved: the document's words are English, the second column's note is the approved one
    let job = build_job_with(&l, &request("en", Some(COMPLETE)), &built(true), &NOW, &compat);
    assert!(job.title_text.is_none());
    assert_eq!(job.header_text, "Passages: First/Second");
    assert_eq!(notes(&job, 0), [" Text of the bridge 3-4."]);
    assert_eq!(notes(&job, 1), [" [qaa] Text of the bridge 3-4."]);
    // a single language is that language
    let job = build_job_with(&l, &request(COMPLETE, None), &built(false), &NOW, &compat);
    assert_eq!(job.header_text, "[qaa] Passages: First");
    assert_eq!(notes(&job, 0), [" [qaa] Text of the bridge 3-4."]);
    // a gateway fallback is the gateway's words
    let job = build_job_with(&l, &request(GATEWAY_ONLY, None), &built(false), &NOW, &compat);
    assert_eq!(job.header_text, "[qaa] Passages: First");
    // an incomplete Passages set is not used: qac's DOC group is incomplete, its Passages group complete (read), qad likewise; a language with nothing is English
    assert_eq!(build_job_with(&l, &request(DOC_INCOMPLETE, None), &built(false), &NOW, &compat).header_text, "[qac] Passages: First");
    assert_eq!(build_job_with(&l, &request("qzz", None), &built(false), &NOW, &compat).header_text, "Passages: First");
}

#[test]
fn the_key_has_one_suffix_part_per_distinct_non_english_label_set_and_moves_with_an_approved_label() {
    let compat = Compat::as_built();
    let l = labeler();
    let v = |lang: &str| l.resolve(Group::Passages, lang).version;
    let r = request(COMPLETE, Some("en"));
    assert_eq!(passages_key_with(&l, &r, &compat), format!("{}_l{}", python_key(&r), v(COMPLETE)));
    // the flag suffix comes first, then the labels
    let fixed = passages_key_with(&l, &r, &Compat::fixed());
    // (the product default reads each note in its column's language, so the key also holds the notes: `_n<8 hex>`, here qaa's approved bridge note and the others)
    assert!(fixed.starts_with(&python_key(&r)) && fixed.contains(&format!("_l{}_n", v(COMPLETE))) && fixed.contains("_c"), "{fixed}");
    let off = passages_key_with(&l, &r, &Compat::fixed().with_overrides("-note_language_in_context").unwrap());
    assert!(off.ends_with(&format!("_l{}", v(COMPLETE))) && !off.contains("_n"), "{off}: with the flag off the key follows the label set only");
    // two languages, two label sets: two parts, in request order; the same words (a gateway answered by qaa) once
    let two = request(COMPLETE, Some(DOC_INCOMPLETE));
    assert_eq!(passages_key_with(&l, &two, &compat), format!("{}_l{}_l{}", python_key(&two), v(COMPLETE), v(DOC_INCOMPLETE)));
    let same = request(COMPLETE, Some(GATEWAY_ONLY));
    assert_eq!(passages_key_with(&l, &same, &compat), format!("{}_l{}", python_key(&same), v(COMPLETE)));
    // an approved label of the Passages group changes the key; one of another group or of a language not used does not
    let key = passages_key_with(&l, &r, &compat);
    assert_ne!(passages_key_with(&labeler_with(&[(COMPLETE, "passages_title", "[qaa] Other")]), &r, &compat), key);
    assert_ne!(passages_key_with(&labeler_with(&[(COMPLETE, "common_bridge_note", "[qaa] {label}")]), &r, &compat), key);
    assert_eq!(passages_key_with(&labeler_with(&[(COMPLETE, "doc_chapter_label", "[qaa] Other {number}")]), &r, &compat), key);
    assert_eq!(passages_key_with(&labeler_with(&[(DOC_INCOMPLETE, "passages_title", "[qac] Other")]), &r, &compat), key);
}

#[test]
fn a_fallback_is_an_info_finding_naming_the_language_and_the_step() {
    let l = labeler();
    let f = DocLabels::resolve(&l, &request(GATEWAY_ONLY, Some("en"))).findings();
    assert_eq!(f.len(), 1);
    assert_eq!((f[0]["code"].as_str(), f[0]["severity"].as_str(), f[0]["lang"].as_str(), f[0]["label_language"].as_str(), f[0]["step"].as_str()), (Some("labels_fell_back"), Some("info"), Some("qab"), Some("qaa"), Some("gateway")));
    assert!(DocLabels::resolve(&l, &request(COMPLETE, Some("en"))).findings().is_empty(), "an exact answer says nothing");
    assert!(DocLabels::resolve(&l, &request("en", None)).findings().is_empty());
    // English because nothing is approved is a fallback worth saying
    assert_eq!(DocLabels::resolve(&Labeler::shipped(), &request("es-419", None)).findings()[0]["step"], "english");
}

// ---- the approval switch (`DOC_L10N_APPROVAL=draft`): the machine drafts of the test round ----

fn drafts(on: bool) -> Labeler {
    Labeler::with_store(doc_l10n::shipped_store(if on { doc_l10n::Approval::Draft } else { doc_l10n::Approval::Required }))
}

#[test]
fn with_the_switch_on_a_dutch_document_is_in_the_drafts_with_its_own_key_and_a_finding_and_off_it_is_english() {
    let compat = Compat::as_built();
    let r = request("nl", Some("en"));
    // off: the job and the key of an English document
    let off = build_job_with(&drafts(false), &r, &built(true), &NOW, &compat);
    assert_eq!(serde_json::to_string(&off).unwrap(), serde_json::to_string(&build_job(&r, &built(true), &NOW, &compat)).unwrap());
    assert_eq!(passages_key_with(&drafts(false), &r, &compat), python_key(&r));
    // on: the drafts' words (the first language's for the document, each column's own bridge note), a key with the words' version, a finding
    let on = build_job_with(&drafts(true), &r, &built(true), &NOW, &compat);
    assert_eq!(on.title_text.as_deref(), Some("Bijbelpassages"));
    assert_eq!(on.header_text, "Bijbelpassages: First/Second");
    assert_eq!(on.footer_text, "Gegenereerd op 2026-11-26 09:05:07");
    assert_eq!(notes(&on, 0), [" Tekst van de samengevoegde verzen 3-4."]);
    assert_eq!(notes(&on, 1), [" Text of the bridge 3-4."], "the second column is English");
    let version = drafts(true).resolve(Group::Passages, "nl").version;
    let key = passages_key_with(&drafts(true), &r, &compat);
    assert!(key.ends_with(&format!("_l{version}")) && key != passages_key_with(&drafts(false), &r, &compat), "{key}");
    let findings = DocLabels::resolve(&drafts(true), &r).findings();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!((findings[0]["code"].as_str(), findings[0]["severity"].as_str(), findings[0]["lang"].as_str()), (Some("labels_used_draft"), Some("info"), Some("nl")));
    // English and a language without a draft are byte-identical under either setting
    for (a, b) in [("en", None), ("en", Some("bg")), ("xx", Some("yy"))] {
        let r = request(a, b);
        assert_eq!(serde_json::to_string(&build_job_with(&drafts(true), &r, &built(b.is_some()), &NOW, &compat)).unwrap(), serde_json::to_string(&build_job_with(&drafts(false), &r, &built(b.is_some()), &NOW, &compat)).unwrap(), "{a}/{b:?}");
        assert_eq!(passages_key_with(&drafts(true), &r, &compat), python_key(&r));
    }
}

/// The footer's time is ISO (`YYYY-MM-DD HH:MM:SS`, 24 hour, Western digits) in every language, the one `doc_l10n::iso_timestamp` the three apps share (captain, 2026-12-08).
#[test]
fn the_footer_time_is_iso_with_western_digits_in_every_language() {
    let compat = Compat::as_built();
    let early = NowParts { hour: 0, minute: 5, second: 7, ..NOW };
    for lang in ["en", "nl", "arb", "zh", "fa", "hi", "th", "fr", "ru"] {
        let job = build_job_with(&drafts(true), &request(lang, None), &built(false), &NOW, &compat);
        assert!(job.footer_text.contains("2026-11-26 09:05:07"), "{lang}: {}", job.footer_text);
        assert_eq!(job.footer_text.chars().filter(char::is_ascii_digit).count(), 14, "{lang}: Western digits only: {}", job.footer_text);
        let job = build_job_with(&drafts(true), &request(lang, None), &built(false), &early, &compat);
        assert!(job.footer_text.contains("2026-11-26 00:05:07"), "{lang}: zero padded, 24 hour: {}", job.footer_text);
        assert!(job.footer_text.contains(&doc_l10n::iso_timestamp(2026, 11, 26, 0, 5, 7)), "{lang}");
    }
}
