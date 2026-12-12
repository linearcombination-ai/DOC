#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The notes inside a STET column are in the language of that column (flag `note_language_in_context`, captain 2026-12-12): the source column's in the source language, the target column's
//! in the target language, the notice for a language with no verse text in the language it names; the header, footer and column titles stay in the source language. The order is the
//! column's own language, its parent, its approved gateway, the first language (the source), English; approved text always, a machine draft only under the approval switch `draft`.

use doc_l10n::{shipped_store, Approval, Labeler};
use doc_stet::{build_job_named, build_job_with, stet_key_with, python_key, BuildOutput, Compat, JobEntry, NowParts, PassageEntry, StetRequest, WordEntry};

const NOW: NowParts = NowParts { year: 2026, month: 12, day: 12, hour: 9, minute: 5, second: 7 };

fn labeler(approval: Approval) -> Labeler {
    Labeler::with_store(shipped_store(approval))
}

fn request(lang0: &str, lang1: &str) -> StetRequest {
    StetRequest { lang0_code: lang0.into(), lang1_code: lang1.into(), use_increased_line_spacing: false }
}

fn passage(source: &[&str], target: &[&str]) -> PassageEntry {
    let own = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    PassageEntry {
        source_reference: "Mark 1:1".into(),
        source_text: source.concat(),
        target_reference: "Marcos 1:1".into(),
        target_text: target.concat(),
        source_paragraphs: own(source),
        target_paragraphs: own(target),
        source_text_with_bolding: None,
        occurrence_index: 1,
        occurrence_total: 1,
        source_bridges: Vec::new(),
        target_bridges: Vec::new(),
        source_verses: Vec::new(),
        target_verses: Vec::new(),
    }
}

fn output(passages: Vec<PassageEntry>) -> BuildOutput {
    BuildOutput { entries: vec![WordEntry { words: vec!["w".into()], passage_entries: passages, ..WordEntry::default() }], definition_blocks: vec![Vec::new()], findings: Vec::new() }
}

fn job(labeler: &Labeler, lang0: &str, lang1: &str, passages: Vec<PassageEntry>, compat: &Compat) -> doc_stet::StetDocJob {
    build_job_named(labeler, &request(lang0, lang1), output(passages), &NOW, compat, &|_| None).unwrap()
}

const EN_BRIDGE: &str = "Text of the bridge {}.";
const ES_BRIDGE: &str = "Texto de los vers\u{ed}culos unidos {}.";
const EN_NOTE: &str = "not in this Bible";
const ES_NOTE: &str = "no est\u{e1} en esta Biblia";
const EN_LINE: &str = "No text is available for this passage.";
const ES_LINE: &str = "No hay texto disponible para este pasaje.";

#[test]
fn english_source_and_es_419_target_with_drafts_allowed_the_target_column_reads_the_es_419_drafts() {
    let j = job(&labeler(Approval::Draft), "en", "es-419", vec![passage(&["a"], &[]), passage(&[], &["b"])], &Compat::product());
    // the source column: English; the header, footer and column titles are the source language's
    assert_eq!((j.bridge_note.as_str(), j.missing_note.as_deref(), j.no_text_note.as_deref()), (EN_BRIDGE, Some(EN_NOTE), Some(EN_LINE)));
    assert_eq!(j.header_phrase, "Spiritual Terms Evaluation Tool (STET)");
    let t = j.target_notes.expect("the target column's notes");
    assert_eq!((t.bridge_note.as_str(), t.missing_note.as_deref(), t.no_text_note.as_deref()), (ES_BRIDGE, Some(ES_NOTE), Some(ES_LINE)));
}

#[test]
fn es_419_source_and_english_target_each_column_in_its_own_language() {
    let j = job(&labeler(Approval::Draft), "es-419", "en", vec![passage(&["a"], &[]), passage(&[], &["b"])], &Compat::product());
    assert_eq!((j.bridge_note.as_str(), j.missing_note.as_deref(), j.no_text_note.as_deref()), (ES_BRIDGE, Some(ES_NOTE), Some(ES_LINE)));
    let t = j.target_notes.expect("target notes");
    assert_eq!((t.bridge_note.as_str(), t.missing_note.as_deref(), t.no_text_note.as_deref()), (EN_BRIDGE, Some(EN_NOTE), Some(EN_LINE)), "the English column stays English");
    assert!(j.header_phrase.contains("Herramienta") || j.header_phrase != "Spiritual Terms Evaluation Tool (STET)", "the document's words are the source language's: {}", j.header_phrase);
}

#[test]
fn with_the_switch_required_a_target_column_is_english_no_approved_text_of_these_notes_exists() {
    let j = job(&labeler(Approval::Required), "en", "es-419", vec![passage(&["a"], &[])], &Compat::product());
    let t = j.target_notes.expect("target notes");
    assert_eq!((t.bridge_note.as_str(), t.missing_note.as_deref(), t.no_text_note.as_deref()), (EN_BRIDGE, Some(EN_NOTE), Some(EN_LINE)), "the table of the twelve languages' bridge words is the source column's, not the target's");
    // the source column keeps the words it has always had (today's bytes): the table
    let j = job(&labeler(Approval::Required), "es-419", "en", vec![passage(&["a"], &[])], &Compat::product());
    assert_eq!(j.bridge_note, ES_BRIDGE);
    assert_eq!(j.target_notes.unwrap().bridge_note, EN_BRIDGE);
}

#[test]
fn the_notice_for_a_language_with_no_verse_text_is_in_the_language_it_names() {
    // the target column has no text anywhere: its notice is the target language's
    let j = job(&labeler(Approval::Draft), "en", "es-419", vec![passage(&["a"], &[])], &Compat::product());
    assert_eq!(j.empty_verse_languages, ["es-419"]);
    assert!(j.verse_notices[0].starts_with("No hay texto b\u{ed}blico disponible para es-419"), "{:?}", j.verse_notices);
    // the source column has none: its notice is the source language's
    let j = job(&labeler(Approval::Draft), "es-419", "en", vec![passage(&[], &["b"])], &Compat::product());
    assert_eq!(j.empty_verse_languages, ["es-419"]);
    assert!(j.verse_notices[0].starts_with("No hay texto b\u{ed}blico disponible para es-419"), "{:?}", j.verse_notices);
    // both: one each, in its own language
    let j = job(&labeler(Approval::Draft), "es-419", "en", vec![passage(&[], &[])], &Compat::product());
    assert_eq!(j.empty_verse_languages, ["es-419", "en"]);
    assert!(j.verse_notices[0].starts_with("No hay texto") && j.verse_notices[1].starts_with("No Bible text is available for en"), "{:?}", j.verse_notices);
}

#[test]
fn a_target_language_with_no_words_reads_the_first_languages_then_english() {
    let j = job(&labeler(Approval::Draft), "es-419", "zq", vec![passage(&["a"], &[])], &Compat::product());
    assert_eq!(j.target_notes.unwrap().missing_note.as_deref(), Some(ES_NOTE), "the source language's words, not English");
    let j = job(&labeler(Approval::Required), "es-419", "zq", vec![passage(&["a"], &[])], &Compat::product());
    assert_eq!(j.target_notes.unwrap().missing_note.as_deref(), Some(EN_NOTE));
}

#[test]
fn with_the_flag_off_every_note_is_in_the_source_language_as_before_and_the_job_has_no_target_notes() {
    let off = Compat::product().with_overrides("-note_language_in_context");
    #[cfg(feature = "python-parity")]
    {
        let off = off.unwrap();
        let j = job(&labeler(Approval::Draft), "en", "es-419", vec![passage(&["a"], &[])], &off);
        assert!(j.target_notes.is_none());
        assert_eq!((j.bridge_note.as_str(), j.missing_note.as_deref(), j.no_text_note.as_deref()), (EN_BRIDGE, Some(EN_NOTE), Some(EN_LINE)));
        let json = serde_json::to_value(&j).unwrap();
        assert!(json.get("target_notes").is_none(), "left out of the job's JSON: the job is what it was");
    }
    #[cfg(not(feature = "python-parity"))]
    assert!(off.is_err(), "a product build cannot switch a correction off");
    // (in a product build the job of the flag off is reached through Compat's baseline: the as_built tests of this crate)
    let _ = build_job_with;
}

#[test]
fn the_key_follows_the_notes_of_both_columns_and_the_draft_mark() {
    let c = Compat::product();
    let (draft, required) = (labeler(Approval::Draft), labeler(Approval::Required));
    // English to es-419: the English document words; under `required` every note is English (the source's table is English): the key is python's plus the flag hash
    let r = request("en", "es-419");
    let (kd, kr) = (stet_key_with(&draft, &r, &c), stet_key_with(&required, &r, &c));
    assert!(kd.contains("_n") && !kr.contains("_n") && !kr.contains("_l"), "{kd} {kr}");
    assert_ne!(kd, kr, "a document that uses a draft note is keyed as a draft");
    // es-419 to English: the source column's table words are approved-like (today's bytes), so the key follows them under both switches; the draft changes nothing visible
    let r = request("es-419", "en");
    let (kd, kr) = (stet_key_with(&draft, &r, &c), stet_key_with(&required, &r, &c));
    assert!(kr.contains("_n") && kd.contains("_n"), "{kd} {kr}");
    // English both ways: nothing of the notes in the key
    let r = request("en", "en");
    assert!(!stet_key_with(&draft, &r, &c).contains("_n") && stet_key_with(&draft, &r, &Compat::as_built()) == python_key(&r));
    // the draft finding names the language of a draft, once
    let n = doc_stet::document_notes(&draft, &request("en", "es-419"));
    assert!(n.uses_draft());
    let f = n.findings(&[]);
    assert_eq!(f.len(), 1);
    assert_eq!((f[0]["code"].as_str(), f[0]["label_language"].as_str()), (Some("labels_used_draft"), Some("es-419")));
    assert!(!doc_stet::document_notes(&required, &request("en", "es-419")).uses_draft());
    let _: Option<&JobEntry> = None;
}
