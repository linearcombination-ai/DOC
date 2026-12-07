#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The notice for a language with no verse text: a column with no text anywhere in the document is named once (its code and name, in its label set); a column with
//! text in any cell, or no cell at all, is not; a document with text in every column is the job it always was (no new field in the job file).

use doc_l10n::Labeler;
use doc_passages::build::{Built, Passage, PassageVerse, Row};
use doc_passages::job::{build_job, build_job_with, empty_verse_columns, NowParts};
use doc_passages::{BibleReference, BibleReferenceWithAvailability, Compat, PassagesRequest};

const NOW: NowParts = NowParts { year: 2026, month: 12, day: 4, hour: 9, minute: 5, second: 7 };

fn request(lang0: &str, lang1: Option<&str>) -> PassagesRequest {
    PassagesRequest {
        lang0_code: lang0.into(),
        lang0_name: "Gujarati".into(),
        lang1_code: lang1.map(str::to_string),
        lang1_name: lang1.map(|_| "English".to_string()),
        bible_references: vec![BibleReferenceWithAvailability {
            reference: BibleReference { lang_code: Some(lang0.into()), book_code: "jud".into(), book_name: "Jude".into(), start_chapter: 1, start_chapter_verse_ref: "3".into(), end_chapter: None, end_chapter_verse_ref: None },
            is_available: true,
        }],
    }
}

/// A passage whose verse has `text` (an empty string is a verse with no text: the reference line only).
fn passage(text: &str, available: bool) -> Passage {
    let paragraphs = if text.is_empty() { Vec::new() } else { vec![text.to_string()] };
    Passage {
        reference: BibleReference { lang_code: None, book_code: "jud".into(), book_name: "Jude".into(), start_chapter: 1, start_chapter_verse_ref: "3".into(), end_chapter: None, end_chapter_verse_ref: None },
        localized_reference: "Jude 1:3".into(),
        is_available: available,
        verses: vec![PassageVerse { marker: "3".into(), paragraphs, bridge: None }],
    }
}

fn built(rows: Vec<(Option<Passage>, Option<Passage>)>) -> Built {
    Built { rows: rows.into_iter().map(|(lang0, lang1)| Row { lang0, lang1 }).collect(), has_lang1: true, findings: Vec::new() }
}

#[test]
fn a_column_with_no_text_in_the_whole_document_is_named_once() {
    let b = built(vec![(Some(passage("", true)), Some(passage("text", true))), (Some(passage("", true)), Some(passage("more", true)))]);
    let job = build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built());
    assert_eq!(job.empty_verse_languages, ["gu"]);
    assert_eq!(job.verse_notices, ["No Bible text is available for Gujarati (gu) in the source catalog, so its verse cells are empty."]);
    let b = built(vec![(Some(passage("", true)), Some(passage("", false)))]);
    let job = build_job_with(&Labeler::shipped(), &request("gu", Some("en")), &b, &NOW, &Compat::as_built());
    assert_eq!(job.empty_verse_languages, ["gu", "en"], "two languages empty: one notice each, the first column first");
    assert_eq!(job.verse_notices.len(), 2);
    assert!(job.verse_notices[1].contains("English (en)"));
}

#[test]
fn a_column_with_some_text_or_no_cell_is_not_named() {
    // some cells empty, one with text: no notice
    let b = built(vec![(Some(passage("", true)), Some(passage("a", true))), (Some(passage("b", true)), Some(passage("", true)))]);
    let job = build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built());
    assert!(job.verse_notices.is_empty() && job.empty_verse_languages.is_empty());
    // a column with no cell at all (no passage of that language) has nothing to say
    let b = built(vec![(Some(passage("a", true)), None)]);
    assert!(build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built()).verse_notices.is_empty());
    // a verse number alone is not text
    let b = built(vec![(Some(passage(" ", true)), Some(passage("x", true)))]);
    assert_eq!(empty_verse_columns(&build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built()).rows, 2), vec![(0, 1)]);
}

#[test]
fn a_document_with_text_everywhere_is_the_job_it_was() {
    let b = built(vec![(Some(passage("a", true)), Some(passage("b", true)))]);
    let json = serde_json::to_string(&build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built())).unwrap();
    assert!(!json.contains("empty_verse_languages") && !json.contains("verse_notices"), "no new key in the job file");
    // a job file written before the fields existed reads as no notice
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v.as_object_mut().unwrap().remove("title_text");
    let back: doc_passages::PassagesDocJob = serde_json::from_value(v).unwrap();
    assert!(back.verse_notices.is_empty());
}

/// The quiet line of one passage with no text: an available passage that has nothing to show carries it in its cell (the label language of its column); a passage with text, or
/// one that is not available (its reference is already marked), does not; the job file of a document without such a cell has no new key.
#[test]
fn an_available_passage_with_no_text_carries_a_line_and_no_other_cell_does() {
    let b = built(vec![(Some(passage("", true)), Some(passage("text", true))), (Some(passage("a", true)), Some(passage("", false)))]);
    let job = build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built());
    let note = |row: usize, col: usize| job.rows[row].cells[col].as_ref().unwrap().no_text_note.clone();
    assert_eq!(note(0, 0).as_deref(), Some("No text is available for this passage."));
    assert_eq!(note(0, 1), None, "a cell with text has no line");
    assert_eq!(note(1, 0), None);
    assert_eq!(note(1, 1), None, "a passage that is not available is already marked by its reference");
    // partial coverage is no whole-column notice, only the line
    assert!(job.verse_notices.is_empty());
    // a column whose every cell is empty has the column notice and the line in each cell
    let b = built(vec![(Some(passage("", true)), Some(passage("x", true))), (Some(passage("", true)), Some(passage("y", true)))]);
    let job = build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built());
    assert_eq!(job.verse_notices.len(), 1);
    assert!(job.rows.iter().all(|r| r.cells[0].as_ref().unwrap().no_text_note.is_some() && r.cells[1].as_ref().unwrap().no_text_note.is_none()));
    // a marker alone (a verse with no words) is not text; the line says so
    let b = built(vec![(Some(passage(" ", true)), Some(passage("x", true)))]);
    assert!(build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built()).rows[0].cells[0].as_ref().unwrap().no_text_note.is_some());
}

#[test]
fn the_job_of_a_document_with_text_in_every_cell_has_no_line_and_no_new_key() {
    let b = built(vec![(Some(passage("a", true)), Some(passage("b", true))), (Some(passage("c", true)), None)]);
    let json = serde_json::to_string(&build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built())).unwrap();
    assert!(!json.contains("no_text_note"), "{json}");
    // a job file of a cell with the line reads back, and one written before the field existed reads as no line
    let b = built(vec![(Some(passage("", true)), None)]);
    let with = serde_json::to_string(&build_job(&request("gu", Some("en")), &b, &NOW, &Compat::as_built())).unwrap();
    assert!(with.contains(r#""no_text_note":"No text is available for this passage.""#));
    let back: doc_passages::PassagesDocJob = serde_json::from_str(&with).unwrap();
    assert_eq!(back.rows[0].cells[0].as_ref().unwrap().no_text_note.as_deref(), Some("No text is available for this passage."));
    let old = with.replace(r#","no_text_note":"No text is available for this passage.""#, "");
    assert!(!old.contains("no_text_note"));
    let back: doc_passages::PassagesDocJob = serde_json::from_str(&old).unwrap();
    assert_eq!(back.rows[0].cells[0].as_ref().unwrap().no_text_note, None);
}
