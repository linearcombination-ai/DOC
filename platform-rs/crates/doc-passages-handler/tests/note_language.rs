#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The notes inside a Passages column are in the language of that column (flag `note_language_in_context`, captain 2026-12-12): a document of two languages, through the real core, the real job
//! and the real Word writer. English + es-419 and es-419 + English, and a right-to-left pair (Arabic `arb`, the language of the catalog's Arabic machine drafts), each with a verse the other
//! language has and this Bible does not, a bridge, and a passage with no text; with the machine drafts allowed (the approval switch `draft`, what the demo runs with) and not (`required`,
//! where no approved text of these notes exists, so nothing changes visibly).
//!
//! `tests/golden/passages_note_language.txt` holds the text of every cell (a number as `[16]`, a note as `{...}`, the line of a passage with no text in parentheses); `UPDATE_GOLDEN=1` rewrites
//! it. The documents themselves, and their `before` (flag off), are written to `DOC_NOTE_LANGUAGE_OUT` when it is set (the captain's Word files; run with `DOC_L10N_APPROVAL=draft`).

#[path = "numbers_fixtures.rs"]
mod fixtures;
#[path = "note_fixtures.rs"]
mod notes;
mod support;

use std::fmt::Write as _;

use doc_l10n::{shipped_store, Approval, Labeler};
use doc_passages::{BibleReference, BibleReferenceWithAvailability, Compat, LangInput, PassagesDocJob, PassagesRequest, Run};
use doc_verse::BookVerses;
use fixtures::{lang, Lang};
use notes::{ar_samples, es_samples, Sample};

fn now() -> doc_passages::NowParts {
    doc_passages::NowParts { year: 2026, month: 12, day: 12, hour: 9, minute: 0, second: 0 }
}

fn labeler(approval: Approval) -> Labeler {
    Labeler::with_store(shipped_store(approval))
}

fn off() -> Compat {
    Compat::fixed().with_overrides("-note_language_in_context").unwrap()
}

fn request(l0: &Lang, l1: &Lang, samples: &[Sample]) -> PassagesRequest {
    let mut refs: Vec<BibleReferenceWithAvailability> = Vec::new();
    for sm in samples {
        for l in [l0, l1] {
            let nm = if l.code == l0.code { format!("[{}] {}", sm.id, notes::name(sm.book, l.code)) } else { notes::name(sm.book, l.code).to_string() };
            refs.push(BibleReferenceWithAvailability {
                reference: BibleReference { lang_code: Some(l.code.to_string()), book_code: sm.book.to_string(), book_name: nm, start_chapter: sm.chapter, start_chapter_verse_ref: sm.spec.to_string(), end_chapter: None, end_chapter_verse_ref: None },
                is_available: true,
            });
        }
    }
    PassagesRequest { lang0_code: l0.code.into(), lang0_name: l0.code.into(), lang1_code: Some(l1.code.into()), lang1_name: Some(l1.code.into()), bible_references: refs }
}

/// The job of two languages' samples; `rtl` sets the right-to-left layout the shell sets (the catalog's direction of each language).
fn job(labeler: &Labeler, l0: &Lang, l1: &Lang, samples: &[Sample], rtl: [bool; 2], compat: &Compat) -> (PassagesDocJob, PassagesRequest) {
    let req = request(l0, l1, samples);
    let books0: Vec<BookVerses> = l0.books.iter().map(|b| b.1.clone()).collect();
    let books1: Vec<BookVerses> = l1.books.iter().map(|b| b.1.clone()).collect();
    let built = doc_passages::build(&req, &LangInput { usfm_type: "ulb", books: &books0, scheme: None }, &LangInput { usfm_type: "ulb", books: &books1, scheme: None }, compat).expect("build");
    let mut job = doc_passages::build_job_with(labeler, &req, &built, &now(), compat);
    if rtl.iter().any(|r| *r) {
        let first_label = labeler.resolve(doc_l10n::Group::Passages, l0.code).language;
        job.rtl = doc_passages_handler::docx::rtl_layout(&first_label, &[(l0.code, rtl[0]), (l1.code, rtl[1])]);
    }
    (job, req)
}

/// One line per paragraph: a number as `[16]`, a note as `{...}`; the line of a passage with no text in parentheses.
fn dump(job: &PassagesDocJob) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "  header: {} | footer: {}", job.header_text, job.footer_text);
    for row in &job.rows {
        for (i, cell) in row.cells.iter().enumerate() {
            let Some(c) = cell else { continue };
            let _ = writeln!(out, "  {} {}", if i == 0 { "|" } else { "||" }, c.reference_text);
            if let Some(n) = &c.no_text_note {
                let _ = writeln!(out, "      ({n})");
            }
            for p in &c.paragraphs {
                let line: String = p
                    .runs
                    .iter()
                    .map(|r| match r {
                        Run::Marker(t) => format!("[{t}]"),
                        Run::Text(t) => t.clone(),
                        Run::Note(t) => format!("{{{t}}}"),
                    })
                    .collect();
                let _ = writeln!(out, "      {line}");
            }
        }
    }
    out
}

fn langs() -> (Lang, Lang, Lang, Lang) {
    let en = lang("en", &[("jhn", notes::JHN_EN), ("psa", notes::PSA_EN)]);
    let es = lang("es-419", &[("jhn", notes::JHN_ES)]);
    let ar = lang("arb", &[("jhn", notes::JHN_AR), ("jud", notes::JUD_AR)]);
    let en_ar = lang("en", &[("jhn", notes::JHN_EN), ("psa", notes::PSA_EN)]);
    (en, es, ar, en_ar)
}

/// The sections of the golden: `(title, job, request)`.
fn sections(draft: &Labeler, required: &Labeler) -> Vec<(String, PassagesDocJob, PassagesRequest)> {
    let (en, es, ar, en_ar) = langs();
    let mut out = Vec::new();
    let mut add = |title: &str, labeler: &Labeler, l0: &Lang, l1: &Lang, samples: &[Sample], rtl: [bool; 2]| {
        let (j, r) = job(labeler, l0, l1, samples, rtl, &Compat::fixed());
        out.push((title.to_string(), j, r));
    };
    add("draft: English + es-419", draft, &en, &es, &es_samples(), [false, false]);
    add("draft: es-419 + English", draft, &es, &en, &es_samples(), [false, false]);
    add("required: English + es-419 (no approved text of a note: English, as before)", required, &en, &es, &es_samples(), [false, false]);
    add("draft: Arabic + English (right to left first)", draft, &ar, &en_ar, &ar_samples(), [true, false]);
    add("draft: English + Arabic (right to left second)", draft, &en_ar, &ar, &ar_samples(), [false, true]);
    out
}

type Pair<'a> = (&'a str, &'a Lang, &'a Lang, Vec<Sample>, [bool; 2]);

#[test]
fn every_section_matches_the_golden_text() {
    let mut got = String::new();
    for (title, j, _) in sections(&labeler(Approval::Draft), &labeler(Approval::Required)) {
        let _ = writeln!(got, "=== {title}\n{}", dump(&j));
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/passages_note_language.txt");
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &got).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(got, want, "tests/golden/passages_note_language.txt differs (UPDATE_GOLDEN=1 rewrites it)");
}

/// The captain's hand test: English first, es-419 second, the switch `draft`: the es-419 column's note reads the es-419 draft, the English column's stays English.
#[test]
fn the_es_419_column_reads_no_esta_en_esta_biblia_and_the_english_column_not_in_this_bible() {
    let (en, es, ..) = langs();
    for (a, b, es_col) in [(&en, &es, 1usize), (&es, &en, 0usize)] {
        let (j, _) = job(&labeler(Approval::Draft), a, b, &es_samples(), [false, false], &Compat::fixed());
        let notes_of = |col: usize| -> Vec<String> { j.rows.iter().filter_map(|r| r.cells[col].as_ref()).flat_map(|c| c.paragraphs.iter()).flat_map(|p| p.runs.iter()).filter_map(|r| if let Run::Note(t) = r { Some(t.trim().to_string()) } else { None }).collect() };
        assert!(notes_of(es_col).contains(&"no est\u{e1} en esta Biblia".to_string()), "{:?}", notes_of(es_col));
        assert!(notes_of(1 - es_col).iter().all(|n| !n.contains("est\u{e1}") && !n.contains("Texto de los")), "{:?}", notes_of(1 - es_col));
        assert!(notes_of(1 - es_col).contains(&"Text of the bridge 5-6.".to_string()) || notes_of(1 - es_col).contains(&"Text of the bridge 4-5.".to_string()), "{:?}", notes_of(1 - es_col));
    }
}

/// With the flag off the job is the job it was: the same under both switch values for English, and the same bytes of the Word file.
#[test]
fn with_the_flag_off_the_documents_are_what_they_were() {
    let (en, es, ..) = langs();
    let (before, _) = job(&labeler(Approval::Required), &en, &es, &es_samples(), [false, false], &off());
    let (on_required, _) = job(&labeler(Approval::Required), &en, &es, &es_samples(), [false, false], &Compat::fixed());
    // under `required` no approved text of any note exists: every note is English with the flag on or off, and the Word files are the same bytes
    assert_eq!(doc_passages_handler::docx::passages_docx(&before).unwrap().len(), doc_passages_handler::docx::passages_docx(&on_required).unwrap().len());
    let (mut a, mut b) = (serde_json::to_value(&before).unwrap(), serde_json::to_value(&on_required).unwrap());
    a["compat"] = serde_json::Value::Null;
    b["compat"] = serde_json::Value::Null;
    assert_eq!(a, b);
    let x = doc_passages_handler::docx::passages_docx(&before).unwrap();
    let y = doc_passages_handler::docx::passages_docx(&on_required).unwrap();
    // (the compat list is in the job but not in the file: the bytes are equal)
    assert_eq!(x, y);
}

/// The Word files of the cases, for the captain's hand test in Word: each document with the flag on and, as `-before`, with it off.
#[test]
fn the_documents_are_written_when_asked() {
    let Ok(dir) = std::env::var("DOC_NOTE_LANGUAGE_OUT") else { return };
    assert_eq!(doc_l10n::approval(), Approval::Draft, "run with DOC_L10N_APPROVAL=draft");
    std::fs::create_dir_all(&dir).unwrap();
    let shipped = Labeler::shipped();
    let (en, es, ar, en_ar) = langs();
    let pairs: [Pair<'_>; 4] = [
        ("passages-en-es-419", &en, &es, es_samples(), [false, false]),
        ("passages-es-419-en", &es, &en, es_samples(), [false, false]),
        ("passages-rtl-arb-en", &ar, &en_ar, ar_samples(), [true, false]),
        ("passages-rtl-en-arb", &en_ar, &ar, ar_samples(), [false, true]),
    ];
    for (name, l0, l1, samples, rtl) in pairs {
        for (suffix, compat) in [("", Compat::fixed()), ("-before", off())] {
            let (j, _) = job(&shipped, l0, l1, &samples, rtl, &compat);
            std::fs::write(format!("{dir}/{name}{suffix}.docx"), doc_passages_handler::docx::passages_docx(&j).unwrap()).unwrap();
        }
    }
}
