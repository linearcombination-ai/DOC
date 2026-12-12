#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The verse numbers of STET (captain 2026-12-12, decisions D1-D9 of the scout `doc-rs-verse-numbering-scout`): the cases C01-C14 and R1-R5 through the real core, the real job and the real
//! Word writer, with the product's flags and with the five new flags off (what the document was before: flat text, no number). The cross-chapter case C15 is a Passages case (STET's
//! reference grammar has one chapter).
//!
//! `tests/golden/stet_verse_numbers.txt` holds the text of every table of the document (a number as `[16]`, a bold keyword as `*...*`, a paragraph on each line); `UPDATE_GOLDEN=1` rewrites it.
//! The documents are written to `DOC_VERSE_NUMBERS_OUT` when it is set (the captain's Word files).

#[path = "../../doc-passages-handler/tests/numbers_fixtures.rs"]
mod fixtures;

use std::fmt::Write as _;

use doc_stet::{build_entries, build_job_named, BuildInput, Compat, LoadedBook, PassageRefDto, StetDocJob, StetRequest, WordEntryDto};
use fixtures::{cases, lang, rtl_cases, Case, Lang};

const NEW_FLAGS: &str = "-verse_numbers_shown,-verse_label_as_written,-segments_together,-bridge_printed_once,-missing_verse_note,-note_language_in_context";

fn before() -> Compat {
    Compat::product().with_overrides(NEW_FLAGS).unwrap()
}

fn stet_now() -> doc_stet::NowParts {
    doc_stet::NowParts { year: 2026, month: 12, day: 11, hour: 9, minute: 0, second: 0 }
}

fn job(l0: &Lang, l1: &Lang, cases: &[Case], rtl: bool, compat: &Compat) -> (StetDocJob, Vec<String>) {
    let ulb = doc_l10n::resource_type_name("ulb").expect("ulb").to_string();
    let loaded = |l: &Lang| -> Vec<LoadedBook> { l.books.iter().map(|(b, v)| LoadedBook { lang: l.code.into(), resource_type_name: ulb.clone(), national_book_name: fixtures::name(b, l.code).into(), verses: v.clone() }).collect() };
    let (src, tgt) = (loaded(l0), loaded(l1));
    let mut dtos: Vec<WordEntryDto> = Vec::new();
    for cs in cases.iter().filter(|c| c.end.is_none()) {
        let mut fs = Vec::new();
        let sref = format!("{} {}:{}", fixtures::name(cs.book, l0.code), cs.chapter, cs.spec);
        let verse_refs = doc_stet::refs::expand_verses(cs.spec, compat, &sref, &mut fs);
        dtos.push(WordEntryDto {
            words: vec![cs.headword.to_string()],
            strongs_numbers: String::new(),
            definition: format!("{}: {}", cs.id, cs.title),
            passage_ref_dtos: vec![PassageRefDto {
                lang0_code: l0.code.into(),
                lang1_code: l1.code.into(),
                book_code: cs.book.into(),
                book_name: fixtures::name(cs.book, l0.code).into(),
                chapter_num: cs.chapter,
                source_reference: sref,
                target_reference: format!("{} {}:{}", fixtures::name(cs.book, l1.code), cs.chapter, cs.spec),
                verse_refs,
                source_text_with_bolding: None,
            }],
            bolded_phrases: Vec::new(),
        });
    }
    let input = BuildInput { lang0: l0.code, lang1: l1.code, lang0_type: "ulb", lang1_type: "ulb", dtos: &dtos, source_books: &src, target_books: &tgt };
    let out = build_entries(&input, compat).expect("stet build");
    let findings = out.findings.iter().filter(|f| f.code == "verse_label_not_plain").map(|f| format!("{} {:?} {:?}: {}", f.code, f.severity, f.location, f.message)).collect();
    let req = StetRequest { lang0_code: l0.code.into(), lang1_code: l1.code.into(), use_increased_line_spacing: false };
    let mut job = build_job_named(&doc_l10n::Labeler::shipped(), &req, out, &stet_now(), compat, &|_| None).expect("stet job");
    if rtl {
        job.rtl = doc_stet_handler::docx::rtl_layout(l0.code, &[(l0.code, true), (l1.code, false)]);
    }
    (job, findings)
}

fn parts(docx: &[u8]) -> String {
    let parts = doc_docx::package::read_parts(docx).unwrap();
    String::from_utf8(parts.into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap()
}

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn is(n: roxmltree::Node, local: &str) -> bool {
    n.is_element() && n.tag_name().name() == local && n.tag_name().namespace() == Some(W)
}

/// One paragraph as text: a run of the `VerseNumber` style as `[n]`, a bold run as `*...*`, a quiet note (grey) as `{...}`.
fn paragraph(p: roxmltree::Node) -> String {
    let mut out = String::new();
    for r in p.children().filter(|c| is(*c, "r")) {
        let t: String = r.children().filter(|c| is(*c, "t")).filter_map(|c| c.text()).collect();
        let rpr = r.children().find(|c| is(*c, "rPr"));
        let has = |name: &str| rpr.is_some_and(|x| x.children().any(|c| is(c, name)));
        let styled = rpr.is_some_and(|x| x.children().any(|c| is(c, "rStyle") && c.attributes().any(|a| a.value() == "VerseNumber")));
        let grey = rpr.is_some_and(|x| x.children().any(|c| is(c, "color")));
        let bold = has("b") && !rpr.is_some_and(|x| x.children().any(|c| is(c, "b") && c.attributes().any(|a| a.value() == "0")));
        if styled {
            out += &format!("[{t}]");
        } else if grey {
            out += &format!("{{{t}}}");
        } else if bold {
            out += &format!("*{t}*");
        } else {
            out += &t;
        }
    }
    out
}

/// The body of the document as text: a word's heading and definition (`#`), then each passage's reference row and verse row.
fn dump(docx: &[u8], findings: &[String]) -> String {
    let xml = parts(docx);
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let body = doc.descendants().find(|n| is(*n, "body")).unwrap();
    let mut out = String::new();
    for k in body.children().filter(|c| c.is_element()) {
        if is(k, "p") {
            let t = paragraph(k);
            if !t.trim().is_empty() {
                let _ = writeln!(out, "# {t}");
            }
        } else if is(k, "tbl") {
            for (i, tr) in k.children().filter(|c| is(*c, "tr")).enumerate().skip(1) {
                let cells: Vec<roxmltree::Node> = tr.children().filter(|c| is(*c, "tc")).collect();
                if i % 2 == 1 {
                    let _ = writeln!(out, "  | {} || {}", cells.first().map(|c| c.descendants().filter(|n| is(*n, "p")).map(paragraph).collect::<String>()).unwrap_or_default(), cells.get(1).map(|c| c.descendants().filter(|n| is(*n, "p")).map(paragraph).collect::<String>()).unwrap_or_default());
                } else {
                    for (side, c) in ["source", "target"].iter().zip(cells.iter()) {
                        for p in c.descendants().filter(|n| is(*n, "p")) {
                            let _ = writeln!(out, "      {side}: {}", paragraph(p));
                        }
                    }
                }
            }
        }
    }
    for f in findings {
        let _ = writeln!(out, "  finding {f}");
    }
    out
}

fn sections() -> Vec<(String, StetDocJob, Vec<String>)> {
    sections_of(&[])
}

/// The sections for the cases named in `only` (all of them when empty).
fn sections_of(only: &[String]) -> Vec<(String, StetDocJob, Vec<String>)> {
    let pick = |all: Vec<Case>| -> Vec<Case> { all.into_iter().filter(|c| only.is_empty() || only.iter().any(|o| o == c.id)).collect() };
    let en = lang("en", &[("jhn", fixtures::JHN_EN), ("psa", fixtures::PSA_EN), ("mal", fixtures::MAL_EN)]);
    let es = lang("es-419", &[("jhn", fixtures::JHN_ES), ("psa", fixtures::PSA_ES), ("mal", fixtures::MAL_ES)]);
    let ar = lang("ar", &[("jhn", fixtures::JHN_AR)]);
    let en2 = lang("en", &[("jhn", fixtures::JHN_EN_FOR_AR)]);
    let mut out = Vec::new();
    for (label, compat) in [("product", Compat::product()), ("before", before())] {
        let (j, f) = job(&en, &es, &pick(cases()), false, &compat);
        out.push((format!("{label}: C01-C14, English and Spanish"), j, f));
        let (j, f) = job(&ar, &en2, &pick(rtl_cases()), true, &compat);
        out.push((format!("{label}: R1-R5, Arabic and English (right to left)"), j, f));
    }
    out
}

#[test]
fn every_case_matches_the_golden_text() {
    let mut got = String::new();
    for (title, j, f) in sections() {
        let docx = doc_stet_handler::docx::stet_docx(&j).unwrap();
        let _ = writeln!(got, "=== {title}\n{}", dump(&docx, &f));
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/stet_verse_numbers.txt");
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &got).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(got, want, "tests/golden/stet_verse_numbers.txt differs (UPDATE_GOLDEN=1 rewrites it)");
}

fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The STET sample document and its right-to-left variant of the scout (`doc-rs-verse-numbering-scout`, made by the code before this change) are the same bytes with the new flags off.
#[test]
fn the_stet_sample_documents_are_byte_identical_with_the_flags_off() {
    let sections = sections();
    let want = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/sample_documents.sha256")).unwrap();
    let want: std::collections::BTreeMap<&str, &str> = want.lines().filter_map(|l| l.split_once("  ").map(|(h, n)| (n, h))).collect();
    for (name, index) in [("stet.docx", 2usize), ("stet-rtl.docx", 3)] {
        let docx = doc_stet_handler::docx::stet_docx(&sections[index].1).unwrap();
        assert_eq!(sha256(&docx), want[name], "{name} is not the document the code before this change made");
    }
}

/// The Word files of the cases, for the captain's hand test in Word.
#[test]
fn the_documents_are_written_when_asked() {
    let Ok(dir) = std::env::var("DOC_VERSE_NUMBERS_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let only: Vec<String> = std::env::var("DOC_VERSE_NUMBERS_ONLY").map(|s| s.split(',').map(str::to_string).collect()).unwrap_or_default();
    let sections = sections_of(&only);
    for (name, index) in [("stet", 0usize), ("stet-rtl", 1), ("stet-before", 2), ("stet-rtl-before", 3)] {
        std::fs::write(format!("{dir}/{name}.docx"), doc_stet_handler::docx::stet_docx(&sections[index].1).unwrap()).unwrap();
    }
}

/// The number is a run of DOC's `VerseNumber` style, fenced in a right-to-left column and not in a left-to-right one (D8); the document before had no number run at all.
#[test]
fn the_number_runs_are_verse_number_runs_and_only_a_right_to_left_column_fences_them() {
    let sections = sections();
    let xml = |i: usize| parts(&doc_stet_handler::docx::stet_docx(&sections[i].1).unwrap());
    let (ltr, rtl, ltr_before, rtl_before) = (xml(0), xml(1), xml(2), xml(3));
    assert!(ltr.contains(r#"<w:rStyle w:val="VerseNumber"/>"#) && !ltr.contains('\u{200F}'), "left to right: runs, no marks");
    assert!(rtl.contains("\u{200F}16\u{200F}") && rtl.contains("\u{200F}7كانت\u{200F}"), "right to left: the whole label in the fence");
    assert!(!ltr_before.contains("VerseNumber") && !rtl_before.contains("VerseNumber\"/>"), "the document before has no number run");
}
