#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The verse numbers of Passages (captain 2026-12-12, decisions D1-D9 of the scout `doc-rs-verse-numbering-scout`): the cases C01-C15 and R1-R5 through the real core, the real job and the
//! real Word writer, with the product's flags and with every one of the new flags off (what the document was before).
//!
//! `tests/golden/passages_verse_numbers.txt` holds the text of every cell (a number as `[16]`, a note as `{...}`, a paragraph on each line); `UPDATE_GOLDEN=1` rewrites it. The documents
//! themselves are written to `DOC_VERSE_NUMBERS_OUT` when it is set (the captain's Word files).

#[path = "numbers_fixtures.rs"]
mod fixtures;
mod support;

use std::fmt::Write as _;

use doc_passages::{BibleReference, BibleReferenceWithAvailability, Compat, LangInput, PassagesDocJob, PassagesRequest, Run};
use doc_verse::BookVerses;
use fixtures::{cases, lang, rtl_cases, Case, Lang};

const NEW_FLAGS: &str = "-verse_label_as_written,-segments_together,-bridge_printed_once,-cross_chapter_number,-missing_verse_note,-notes_own_line,-note_language_in_context";

/// The product's set with the six flags of this change off: the document as it was before.
fn before() -> Compat {
    Compat::fixed().with_overrides(NEW_FLAGS).unwrap()
}

fn now() -> doc_passages::NowParts {
    doc_passages::NowParts { year: 2026, month: 12, day: 11, hour: 9, minute: 0, second: 0 }
}

fn request(l0: &Lang, l1: &Lang, cases: &[Case]) -> PassagesRequest {
    let mut refs: Vec<BibleReferenceWithAvailability> = Vec::new();
    for cs in cases {
        for l in [l0, l1] {
            let nm = if l.code == l0.code { format!("[{}] {}", cs.id, fixtures::name(cs.book, l.code)) } else { fixtures::name(cs.book, l.code).to_string() };
            refs.push(BibleReferenceWithAvailability {
                reference: BibleReference {
                    lang_code: Some(l.code.to_string()),
                    book_code: cs.book.to_string(),
                    book_name: nm,
                    start_chapter: cs.chapter,
                    start_chapter_verse_ref: cs.spec.to_string(),
                    end_chapter: cs.end.map(|e| e.0),
                    end_chapter_verse_ref: cs.end.map(|e| e.1.to_string()),
                },
                is_available: true,
            });
        }
    }
    PassagesRequest { lang0_code: l0.code.into(), lang0_name: l0.code.into(), lang1_code: Some(l1.code.into()), lang1_name: Some(l1.code.into()), bible_references: refs }
}

/// The job of the cases and the findings the core wrote, as lines.
fn job(l0: &Lang, l1: &Lang, cases: &[Case], rtl: bool, compat: &Compat) -> (PassagesDocJob, Vec<String>) {
    let req = request(l0, l1, cases);
    let books0: Vec<BookVerses> = l0.books.iter().map(|b| b.1.clone()).collect();
    let books1: Vec<BookVerses> = l1.books.iter().map(|b| b.1.clone()).collect();
    let built = doc_passages::build(&req, &LangInput { usfm_type: "ulb", books: &books0, scheme: None }, &LangInput { usfm_type: "ulb", books: &books1, scheme: None }, compat).expect("build");
    let findings = built.findings.iter().filter(|f| f.code == doc_look_code()).map(|f| format!("{} {:?} {:?}: {}", f.code, f.severity, f.reference, f.message)).collect();
    let mut job = doc_passages::build_job_with(&doc_l10n::Labeler::shipped(), &req, &built, &now(), compat);
    if rtl {
        job.rtl = doc_passages_handler::docx::rtl_layout(l0.code, &[(l0.code, true), (l1.code, false)]);
    }
    (job, findings)
}

fn doc_look_code() -> &'static str {
    "verse_label_not_plain"
}

/// One line per paragraph: a number as `[16]`, a note as `{...}`.
fn dump(job: &PassagesDocJob, findings: &[String]) -> String {
    let mut out = String::new();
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
    for f in findings {
        let _ = writeln!(out, "  finding {f}");
    }
    out
}

fn sections() -> Vec<(String, PassagesDocJob, Vec<String>, bool)> {
    sections_of(&[])
}

/// The sections for the cases named in `only` (all of them when empty).
fn sections_of(only: &[String]) -> Vec<(String, PassagesDocJob, Vec<String>, bool)> {
    let pick = |all: Vec<Case>| -> Vec<Case> { all.into_iter().filter(|c| only.is_empty() || only.iter().any(|o| o == c.id)).collect() };
    let en = lang("en", &[("jhn", fixtures::JHN_EN), ("psa", fixtures::PSA_EN), ("mal", fixtures::MAL_EN)]);
    let es = lang("es-419", &[("jhn", fixtures::JHN_ES), ("psa", fixtures::PSA_ES), ("mal", fixtures::MAL_ES)]);
    let ar = lang("ar", &[("jhn", fixtures::JHN_AR)]);
    let en2 = lang("en", &[("jhn", fixtures::JHN_EN_FOR_AR)]);
    let mut out = Vec::new();
    for (label, compat) in [("product", Compat::fixed()), ("before", before())] {
        let (j, f) = job(&en, &es, &pick(cases()), false, &compat);
        out.push((format!("{label}: C01-C15, English and Spanish"), j, f, false));
        let (j, f) = job(&ar, &en2, &pick(rtl_cases()), true, &compat);
        out.push((format!("{label}: R1-R5, Arabic and English (right to left)"), j, f, true));
    }
    out
}

#[test]
fn every_case_matches_the_golden_text() {
    let mut got = String::new();
    for (title, j, f, _) in sections() {
        let _ = writeln!(got, "=== {title}\n{}", dump(&j, &f));
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/passages_verse_numbers.txt");
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &got).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(got, want, "tests/golden/passages_verse_numbers.txt differs (UPDATE_GOLDEN=1 rewrites it)");
}

/// The keep-together planner (`cant_split`, `page_break_before`, the estimated height) plans the rows from the characters of each paragraph. The verse numbers (a few characters in a paragraph
/// that is already measured as text) change no plan: the scout measured 0 of the 18 case rows with the numbers alone (`doc-rs-verse-numbering-scout`, `analysis/planner_run.txt`). The note of a bridge or of a missing
/// verse on its own line (the captain's R2, R3) is one more paragraph, so a row that has one is estimated one line taller: those rows are listed here (`cant_split` and `page_break_before` do
/// not change in any row).
#[test]
fn the_planner_plans_the_rows_as_before_but_for_the_rows_that_have_a_note_on_its_own_line() {
    let sections = sections();
    for (now, before) in [(&sections[0].1, &sections[2].1), (&sections[1].1, &sections[3].1)] {
        assert_eq!(now.rows.len(), before.rows.len());
        for (a, b) in now.rows.iter().zip(&before.rows) {
            assert_eq!((a.plan.cant_split, a.plan.page_break_before), (b.plan.cant_split, b.plan.page_break_before));
        }
    }
    let mut changed: Vec<String> = Vec::new();
    for (i, (a, b)) in sections[0].1.rows.iter().zip(&sections[2].1.rows).enumerate() {
        if a.plan != b.plan {
            let title = a.cells.iter().flatten().next().map(|c| c.reference_text.clone()).unwrap_or_default();
            changed.push(format!("row {i} ({title}): {} -> {}", b.plan.estimated_height, a.plan.estimated_height));
        }
    }
    assert_eq!(changed, PLAN_CHANGES, "the rows whose estimated height the verse numbers and notes change");
}

/// The rows of C01-C15 whose estimated height changes, and why: C04a and C04b (the bridge note on its own line), C04c, C06 and C08 (the verse that was printed twice is printed once: shorter),
/// C05 (both segments are printed: longer), C07 (the missing verse's own line). The other 12 rows of the 19 are planned as before.
const PLAN_CHANGES: [&str; 7] = [
    "row 3 ([C04a] John 5:5): 1231900 -> 1358900",
    "row 4 ([C04b] John 5:6): 1231900 -> 1358900",
    "row 5 ([C04c] John 5:5-6): 1818640 -> 1036320",
    "row 6 ([C05] John 6:4): 840740 -> 1036320",
    "row 8 ([C06] John 8:7-10): 1818640 -> 1231900",
    "row 9 ([C07] John 9:2-4): 1036320 -> 1290320",
    "row 10 ([C08] John 9:4-7): 1818640 -> 1231900",
];

/// DOC's default Bible look (the real HTML of `doc_canon::look` and the real writer `doc_docx::build_docx`) of the Arabic and English books: DOC's output must not change (decision of the
/// captain: the verse number code is shared, DOC's bytes are not touched).
fn doc_reference(usfm: &str, rtl: bool, title: &str) -> Vec<u8> {
    let model = doc_usfm::usfm::parse_book(usfm);
    let mut parts: Vec<String> = vec![format!("<h1 class=\"resource-title\">{title}</h1>")];
    for ch in &model.chapters {
        parts.push(doc_canon::look::ulb_chapter_html(ch, &doc_canon::look::UlbOptions::default()));
    }
    let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
    let flags: Vec<bool> = parts.iter().map(|_| rtl).collect();
    let job = doc_docx::Job { book: "John", title1: title, title2: "verse numbers", year: 2026, parts: &refs, books: &[], page_footer: None, generated_on: None, label_lang: None, rtl: if rtl { &flags } else { &[] } };
    doc_docx::build_docx(&job).expect("doc docx").0
}

fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The six sample documents of the scout (`doc-rs-verse-numbering-scout`, made by the code before this change): the Passages document and its right-to-left variant with the new flags off, and
/// DOC's two documents, are the same bytes as before. (The STET pair is checked in the STET handler's tests.)
#[test]
fn the_passages_and_doc_sample_documents_are_byte_identical_with_the_flags_off() {
    let sections = sections();
    let passages = doc_passages_handler::docx::passages_docx(&sections[2].1).unwrap();
    let passages_rtl = doc_passages_handler::docx::passages_docx(&sections[3].1).unwrap();
    let doc = doc_reference(fixtures::JHN_EN, false, "English");
    let doc_rtl = doc_reference(fixtures::JHN_AR, true, "Arabic");
    if let Ok(dir) = std::env::var("DOC_VERSE_NUMBERS_OUT") {
        std::fs::write(format!("{dir}/doc.docx"), &doc).unwrap();
        std::fs::write(format!("{dir}/doc-rtl.docx"), &doc_rtl).unwrap();
    }
    let want = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/sample_documents.sha256")).unwrap();
    let want: std::collections::BTreeMap<&str, &str> = want.lines().filter_map(|l| l.split_once("  ").map(|(h, n)| (n, h))).collect();
    for (name, bytes) in [("passages.docx", &passages), ("passages-rtl.docx", &passages_rtl), ("doc.docx", &doc), ("doc-rtl.docx", &doc_rtl)] {
        assert_eq!(sha256(bytes), want[name], "{name} is not the document the code before this change made");
    }
}

/// The Word files of the cases, for the captain's hand test in Word.
#[test]
fn the_documents_are_written_when_asked() {
    let Ok(dir) = std::env::var("DOC_VERSE_NUMBERS_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let only: Vec<String> = std::env::var("DOC_VERSE_NUMBERS_ONLY").map(|s| s.split(',').map(str::to_string).collect()).unwrap_or_default();
    let sections = sections_of(&only);
    for (name, index) in [("passages", 0usize), ("passages-rtl", 1), ("passages-before", 2), ("passages-rtl-before", 3)] {
        let docx = doc_passages_handler::docx::passages_docx(&sections[index].1).unwrap();
        std::fs::write(format!("{dir}/{name}.docx"), docx).unwrap();
    }
}

/// The number is a run of DOC's `VerseNumber` style in both writers' documents, fenced in a right-to-left column and not in a left-to-right one (D8).
#[test]
fn the_number_runs_are_verse_number_runs_and_only_a_right_to_left_column_fences_them() {
    let sections = sections();
    let ltr = support::part(&doc_passages_handler::docx::passages_docx(&sections[0].1).unwrap(), "word/document.xml");
    let rtl = support::part(&doc_passages_handler::docx::passages_docx(&sections[1].1).unwrap(), "word/document.xml");
    assert!(ltr.contains(r#"<w:rStyle w:val="VerseNumber"/>"#) && !ltr.contains('\u{200F}'), "left to right: runs, no marks");
    assert!(rtl.contains("\u{200F}16\u{200F}") && rtl.contains("\u{200F}7كانت\u{200F}"), "right to left: the whole label in the fence");
    assert!(rtl.contains("<w:rtl/>"));
}
