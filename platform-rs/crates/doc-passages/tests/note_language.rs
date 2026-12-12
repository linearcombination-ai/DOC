#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The notes inside a Passages column are written in the language of that column (flag `note_language_in_context`, captain 2026-12-12): the bridge note, the quiet note of a missing verse,
//! the line of a passage with no text, the notice for a language with no verse text. The order is the column's own language, its parent, its approved gateway, the first language, English;
//! approved text always, a machine draft only under the approval switch `draft`; the document's own words (title, header, footer) stay in the first language's labels. With the flag off
//! every note is as it was.

use doc_l10n::{shipped_store, Approval, Labeler};
use doc_passages::build::{Built, Passage, PassageVerse, Row};
use doc_passages::job::{build_job_with, NowParts};
use doc_passages::{passages_key_with, python_key, BibleReference, BibleReferenceWithAvailability, Compat, DocLabels, PassagesDocJob, PassagesRequest, Run};

const NOW: NowParts = NowParts { year: 2026, month: 12, day: 12, hour: 9, minute: 5, second: 7 };

fn labeler(approval: Approval) -> Labeler {
    Labeler::with_store(shipped_store(approval))
}

fn request(lang0: &str, lang1: &str) -> PassagesRequest {
    PassagesRequest {
        lang0_code: lang0.into(),
        lang0_name: "First".into(),
        lang1_code: Some(lang1.into()),
        lang1_name: Some("Second".into()),
        bible_references: vec![BibleReferenceWithAvailability {
            reference: BibleReference { lang_code: Some(lang0.into()), book_code: "jud".into(), book_name: "Jude".into(), start_chapter: 1, start_chapter_verse_ref: "3-5".into(), end_chapter: None, end_chapter_verse_ref: None },
            is_available: true,
        }],
    }
}

fn reference() -> BibleReference {
    BibleReference { lang_code: None, book_code: "jud".into(), book_name: "Jude".into(), start_chapter: 1, start_chapter_verse_ref: "3-5".into(), end_chapter: None, end_chapter_verse_ref: None }
}

/// A passage with a bridge (3-4) and a verse the Bible does not have (5).
fn with_notes() -> Passage {
    Passage {
        reference: reference(),
        localized_reference: "Jude 1:3-5".into(),
        is_available: true,
        verses: vec![PassageVerse::asked("3", vec!["words".into()], Some((3, 4))), PassageVerse { missing: true, ..PassageVerse::asked("5", Vec::new(), None) }],
    }
}

/// An available passage that has no text.
fn no_text() -> Passage {
    Passage { reference: reference(), localized_reference: "Jude 1:9".into(), is_available: true, verses: Vec::new() }
}

fn built() -> Built {
    Built { rows: vec![Row { lang0: Some(with_notes()), lang1: Some(with_notes()) }, Row { lang0: Some(no_text()), lang1: Some(no_text()) }], has_lang1: true, findings: Vec::new() }
}

/// The notes of a column: the bridge note, the note of the missing verse, then the line of the passage with no text.
fn column(job: &PassagesDocJob, col: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for row in &job.rows {
        let c = row.cells[col].as_ref().unwrap();
        out.extend(c.paragraphs.iter().flat_map(|p| p.runs.iter()).filter_map(|r| if let Run::Note(t) = r { Some(t.trim().to_string()) } else { None }));
        out.extend(c.no_text_note.clone());
    }
    out
}

const EN: [&str; 3] = ["Text of the bridge 3-4.", "not in this Bible", "No text is available for this passage."];
const ES: [&str; 3] = ["Texto de los vers\u{ed}culos unidos 3-4.", "no est\u{e1} en esta Biblia", "No hay texto disponible para este pasaje."];

#[test]
fn english_first_and_es_419_second_with_drafts_allowed_the_es_419_column_reads_the_es_419_draft() {
    let job = build_job_with(&labeler(Approval::Draft), &request("en", "es-419"), &built(), &NOW, &Compat::fixed());
    assert_eq!(column(&job, 0), EN, "the English column stays English");
    assert_eq!(column(&job, 1), ES, "the es-419 column's notes are the es-419 drafts");
}

#[test]
fn es_419_first_and_english_second_each_column_in_its_own_language_and_the_document_words_in_the_first() {
    let job = build_job_with(&labeler(Approval::Draft), &request("es-419", "en"), &built(), &NOW, &Compat::fixed());
    assert_eq!(column(&job, 0), ES);
    assert_eq!(column(&job, 1), EN);
    assert!(job.header_text.starts_with("Pasajes") || job.header_text != "Passages: First/Second", "the header is the first language's: {}", job.header_text);
    // the document-wide words are in the first language's labels either way (the flag does not move them)
    let off = build_job_with(&labeler(Approval::Draft), &request("es-419", "en"), &built(), &NOW, &Compat::fixed().with_overrides("-note_language_in_context").unwrap());
    assert_eq!((&job.header_text, &job.footer_text, &job.title_text), (&off.header_text, &off.footer_text, &off.title_text));
}

#[test]
fn with_the_switch_required_nothing_changes_because_no_approved_text_of_a_note_exists() {
    for (a, b) in [("en", "es-419"), ("es-419", "en"), ("en", "fr"), ("fr", "es-419")] {
        let on = build_job_with(&labeler(Approval::Required), &request(a, b), &built(), &NOW, &Compat::fixed());
        let off = build_job_with(&labeler(Approval::Required), &request(a, b), &built(), &NOW, &Compat::fixed().with_overrides("-note_language_in_context").unwrap());
        assert_eq!(column(&on, 0), EN, "{a}/{b}");
        assert_eq!(column(&on, 1), EN, "{a}/{b}");
        // the whole job but the flag list is the job of the flag off
        let (mut x, mut y) = (serde_json::to_value(&on).unwrap(), serde_json::to_value(&off).unwrap());
        x["compat"] = serde_json::Value::Null;
        y["compat"] = serde_json::Value::Null;
        assert_eq!(x, y, "{a}/{b}");
    }
}

#[test]
fn a_language_with_no_words_reads_the_first_languages_then_english() {
    // zq has no words anywhere: the first language's (es-419) under the switch draft, English when the first language is English too and under `required`
    let job = build_job_with(&labeler(Approval::Draft), &request("es-419", "zq"), &built(), &NOW, &Compat::fixed());
    assert_eq!(column(&job, 1), ES, "the first language's words, not English");
    let job = build_job_with(&labeler(Approval::Draft), &request("en", "zq"), &built(), &NOW, &Compat::fixed());
    assert_eq!(column(&job, 1), EN);
    let job = build_job_with(&labeler(Approval::Required), &request("es-419", "zq"), &built(), &NOW, &Compat::fixed());
    assert_eq!(column(&job, 1), EN);
}

#[test]
fn the_notice_for_a_language_with_no_verse_text_is_in_the_language_it_names() {
    let b = Built { rows: vec![Row { lang0: Some(no_text()), lang1: Some(with_notes()) }], has_lang1: true, findings: Vec::new() };
    let job = build_job_with(&labeler(Approval::Draft), &request("en", "es-419"), &b, &NOW, &Compat::fixed());
    assert_eq!(job.empty_verse_languages, ["en"]);
    assert!(job.verse_notices[0].starts_with("No Bible text is available for"), "{:?}", job.verse_notices);
    let b = Built { rows: vec![Row { lang0: Some(with_notes()), lang1: Some(no_text()) }], has_lang1: true, findings: Vec::new() };
    let job = build_job_with(&labeler(Approval::Draft), &request("en", "es-419"), &b, &NOW, &Compat::fixed());
    assert_eq!(job.empty_verse_languages, ["es-419"]);
    assert!(job.verse_notices[0].starts_with("No hay texto b\u{ed}blico disponible para"), "{:?}", job.verse_notices);
}

#[test]
fn the_key_and_the_draft_finding_follow_the_notes_actually_used() {
    let fixed = Compat::fixed();
    let off = Compat::fixed().with_overrides("-note_language_in_context").unwrap();
    for (a, b) in [("en", "es-419"), ("es-419", "en")] {
        let r = request(a, b);
        let draft = labeler(Approval::Draft);
        let required = labeler(Approval::Required);
        let (kd, kr) = (passages_key_with(&draft, &r, &fixed), passages_key_with(&required, &r, &fixed));
        assert_ne!(kd, kr, "{a}/{b}: a document that uses a draft note is keyed as a draft");
        assert!(kd.contains("_n") && !kr.contains("_n") && !kr.contains("_l"), "{kd} {kr}");
        // the draft is never the same entry as the same words approved: the version holds the draft mark (doc-l10n/tests/note.rs)
        let f = DocLabels::resolve_with(&draft, &r, &fixed).findings();
        assert!(f.iter().any(|x| x["code"] == "labels_used_draft" && x["label_language"] == "es-419"), "{a}/{b}: {f:?}");
        assert_eq!(f.iter().filter(|x| x["code"] == "labels_used_draft" && x["label_language"] == "es-419").count(), 1, "said once");
        assert!(DocLabels::resolve_with(&required, &r, &fixed).findings().iter().all(|x| x["code"] != "labels_used_draft"));
        // the flag off is the key it was (the flag hash aside): the label sets only
        let ko = passages_key_with(&draft, &r, &off);
        assert!(!ko.contains("_n"), "{ko}");
    }
    // an English pair has no suffix: its key is python's plus the flag hash
    let r = request("en", "en");
    let k = passages_key_with(&labeler(Approval::Draft), &r, &fixed);
    assert!(k.starts_with(&python_key(&r)) && !k.contains("_n") && !k.contains("_l"), "{k}");
    // under the as_built flag set nothing is added at all
    assert_eq!(passages_key_with(&labeler(Approval::Draft), &r, &Compat::as_built()), python_key(&r));
}
