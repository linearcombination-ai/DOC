#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The notes inside a STET column are in the language of that column (flag `note_language_in_context`, captain 2026-12-12): a document of two languages through the real core, the real job and
//! the real Word writer. English source + es-419 target, es-419 source + English target, and a right-to-left target (Arabic `arb`, the language of the catalog's Arabic machine drafts; STET has no
//! source Word file for Arabic, so Arabic is a target here), each with a verse the other language has and this Bible does not, a bridge, and a passage with no text; with the machine drafts
//! allowed (the approval switch `draft`, what the demo runs with) and not (`required`).
//!
//! `tests/golden/stet_note_language.txt` holds the text of every table (a number as `[16]`, a note as `{...}`, a paragraph on each line); `UPDATE_GOLDEN=1` rewrites it. The documents themselves, and
//! their `before` (flag off), are written to `DOC_NOTE_LANGUAGE_OUT` when it is set (the captain's Word files; run with `DOC_L10N_APPROVAL=draft`).

#[path = "../../doc-passages-handler/tests/numbers_fixtures.rs"]
mod fixtures;
#[path = "../../doc-passages-handler/tests/note_fixtures.rs"]
mod notes;

use std::fmt::Write as _;

use doc_l10n::{shipped_store, Approval, Labeler};
use doc_stet::{build_entries, build_job_named, BuildInput, Compat, LoadedBook, PassageRefDto, StetDocJob, StetRequest, WordEntryDto};
use fixtures::{lang, Lang};
use notes::{ar_samples, es_samples, Sample};

fn now() -> doc_stet::NowParts {
    doc_stet::NowParts { year: 2026, month: 12, day: 12, hour: 9, minute: 0, second: 0 }
}

fn labeler(approval: Approval) -> Labeler {
    Labeler::with_store(shipped_store(approval))
}

fn off() -> Compat {
    Compat::product().with_overrides("-note_language_in_context").unwrap()
}

/// The word the source text of a sample is read for (the keyword the definition is about).
fn headword(id: &str, source: &str) -> &'static str {
    match (id, source) {
        ("N1" | "N6", "es-419") => "hombre",
        ("N1" | "N6", _) => "man",
        ("N2", "es-419") => "palabra",
        ("N2", _) => "word",
        ("N3" | "N7", "es-419") => "Pascua",
        ("N3" | "N7", _) => "Passover",
        ("N4" | "N8", "es-419") => "Se\u{f1}or",
        ("N4" | "N8", _) => "Lord",
        ("N5", _) => "God",
        _ => "Jude",
    }
}

fn job(labeler: &Labeler, l0: &Lang, l1: &Lang, samples: &[Sample], rtl: [bool; 2], compat: &Compat) -> StetDocJob {
    let ulb = doc_l10n::resource_type_name("ulb").expect("ulb").to_string();
    let loaded = |l: &Lang| -> Vec<LoadedBook> { l.books.iter().map(|(b, v)| LoadedBook { lang: l.code.into(), resource_type_name: ulb.clone(), national_book_name: notes::name(b, l.code).into(), verses: v.clone() }).collect() };
    let (src, tgt) = (loaded(l0), loaded(l1));
    let mut dtos: Vec<WordEntryDto> = Vec::new();
    for sm in samples {
        let mut fs = Vec::new();
        let sref = format!("{} {}:{}", notes::name(sm.book, l0.code), sm.chapter, sm.spec);
        let verse_refs = doc_stet::refs::expand_verses(sm.spec, compat, &sref, &mut fs);
        dtos.push(WordEntryDto {
            words: vec![headword(sm.id, l0.code).to_string()],
            strongs_numbers: String::new(),
            definition: format!("{}: {}", sm.id, sm.title),
            passage_ref_dtos: vec![PassageRefDto {
                lang0_code: l0.code.into(),
                lang1_code: l1.code.into(),
                book_code: sm.book.into(),
                book_name: notes::name(sm.book, l0.code).into(),
                chapter_num: sm.chapter,
                source_reference: sref,
                target_reference: format!("{} {}:{}", notes::name(sm.book, l1.code), sm.chapter, sm.spec),
                verse_refs,
                source_text_with_bolding: None,
            }],
            bolded_phrases: Vec::new(),
        });
    }
    let input = BuildInput { lang0: l0.code, lang1: l1.code, lang0_type: "ulb", lang1_type: "ulb", dtos: &dtos, source_books: &src, target_books: &tgt };
    let out = build_entries(&input, compat).expect("stet build");
    let req = StetRequest { lang0_code: l0.code.into(), lang1_code: l1.code.into(), use_increased_line_spacing: false };
    let mut job = build_job_named(labeler, &req, out, &now(), compat, &|_| None).expect("stet job");
    if rtl.iter().any(|r| *r) {
        let first_label = labeler.resolve(doc_l10n::Group::Stet, l0.code).language;
        job.rtl = doc_stet_handler::docx::rtl_layout(&first_label, &[(l0.code, rtl[0]), (l1.code, rtl[1])]);
    }
    job
}

fn parts(docx: &[u8]) -> String {
    let parts = doc_docx::package::read_parts(docx).unwrap();
    String::from_utf8(parts.into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap()
}

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn is(n: roxmltree::Node, local: &str) -> bool {
    n.is_element() && n.tag_name().name() == local && n.tag_name().namespace() == Some(W)
}

/// One paragraph as text: a run of the `VerseNumber` style as `[n]`, a bold run as `*...*`, a quiet note (grey) as `{...}`; `<` for a paragraph that is right to left.
fn paragraph(p: roxmltree::Node) -> String {
    let rtl = p.children().find(|c| is(*c, "pPr")).is_some_and(|x| x.children().any(|c| is(c, "bidi")));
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
    if rtl && !out.is_empty() {
        out.insert_str(0, "<rtl> ");
    }
    out
}

/// The notices above the table (`#`), then each passage's reference row and the verse row of each side.
fn dump(job: &StetDocJob) -> String {
    let docx = doc_stet_handler::docx::stet_docx(job).unwrap();
    let xml = parts(&docx);
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let body = doc.descendants().find(|n| is(*n, "body")).unwrap();
    let mut out = String::new();
    let _ = writeln!(out, "  header: {} | footer: {} | columns: {}", job.header_phrase, job.footer_text, job.column_headers.join(" / "));
    for k in body.children().filter(|c| c.is_element()) {
        if is(k, "p") {
            let t = paragraph(k);
            if t.contains("No ") && t.contains("text") || t.contains("No hay texto") || t.contains("لا يتوفر") || t.contains("غير متوفر") {
                let _ = writeln!(out, "  notice: {t}");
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
    out
}

fn langs() -> (Lang, Lang, Lang, Lang) {
    let en = lang("en", &[("jhn", notes::JHN_EN), ("psa", notes::PSA_EN)]);
    let es = lang("es-419", &[("jhn", notes::JHN_ES)]);
    let ar = lang("arb", &[("jhn", notes::JHN_AR), ("jud", notes::JUD_AR)]);
    let en_ar = lang("en", &[("jhn", notes::JHN_EN), ("psa", notes::PSA_EN)]);
    (en, es, ar, en_ar)
}

fn sections(draft: &Labeler, required: &Labeler) -> Vec<(String, StetDocJob)> {
    let (en, es, ar, en_ar) = langs();
    vec![
        ("draft: English source + es-419 target".to_string(), job(draft, &en, &es, &es_samples(), [false, false], &Compat::product())),
        ("draft: es-419 source + English target".to_string(), job(draft, &es, &en, &es_samples(), [false, false], &Compat::product())),
        ("required: English source + es-419 target (no approved text of a note: English, as before)".to_string(), job(required, &en, &es, &es_samples(), [false, false], &Compat::product())),
        ("draft: English source + Arabic target (right to left target)".to_string(), job(draft, &en_ar, &ar, &ar_samples(), [false, true], &Compat::product())),
    ]
}

type Pair<'a> = (&'a str, &'a Lang, &'a Lang, Vec<Sample>, [bool; 2]);

#[test]
fn every_section_matches_the_golden_text() {
    let mut got = String::new();
    for (title, j) in sections(&labeler(Approval::Draft), &labeler(Approval::Required)) {
        let _ = writeln!(got, "=== {title}\n{}", dump(&j));
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/stet_note_language.txt");
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &got).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(got, want, "tests/golden/stet_note_language.txt differs (UPDATE_GOLDEN=1 rewrites it)");
}

/// The hand test: English source and es-419 target with the switch `draft`: the target column's notes are the es-419 drafts, the source column's English.
#[test]
fn the_target_column_reads_the_es_419_drafts_and_the_source_column_stays_english() {
    let (en, es, ..) = langs();
    let j = job(&labeler(Approval::Draft), &en, &es, &es_samples(), [false, false], &Compat::product());
    let text = dump(&j);
    assert!(text.contains("target: [3]{ no est\u{e1} en esta Biblia}"), "{text}");
    assert!(text.contains("{Texto de los vers\u{ed}culos unidos 5-6.}") && text.contains("{Text of the bridge 5-6.}"), "{text}");
    assert!(text.contains("No hay texto disponible para este pasaje."), "{text}");
    assert!(!text.contains("source: [3]{ no est\u{e1}"), "the source column is English");
}

/// With the switch `required` no approved text of these notes exists, so the documents are the bytes they were, with one exception: a source language among the twelve has always had its
/// bridge words (the table of DLR's wording, read as today's bytes), and the source's bridge note used to stand in the target column too; with the flag on the target column's note is the target
/// language's (English: no approved text), so for es-419 source and English target the bridge note lines of the target column become English and nothing else changes.
#[test]
fn with_the_switch_required_the_flag_changes_no_byte_of_the_document_but_the_source_languages_bridge_words_in_the_target_column() {
    let (en, es, ..) = langs();
    let required = labeler(Approval::Required);
    let (on, before) = (job(&required, &en, &es, &es_samples(), [false, false], &Compat::product()), job(&required, &en, &es, &es_samples(), [false, false], &off()));
    assert_eq!(doc_stet_handler::docx::stet_docx(&on).unwrap(), doc_stet_handler::docx::stet_docx(&before).unwrap(), "English source: the same bytes");
    let (on, before) = (dump(&job(&required, &es, &en, &es_samples(), [false, false], &Compat::product())), dump(&job(&required, &es, &en, &es_samples(), [false, false], &off())));
    let changed: Vec<(&str, &str)> = on.lines().zip(before.lines()).filter(|(a, b)| a != b).collect();
    assert_eq!(on.lines().count(), before.lines().count());
    assert!(!changed.is_empty() && changed.iter().all(|(a, b)| a.starts_with("      target: {Text of the bridge") && b.starts_with("      target: {Texto de los vers\u{ed}culos unidos")), "{changed:?}");
}

/// The Word files of the cases, for the captain's hand test in Word: each document with the flag on and, as `-before`, with it off.
#[test]
fn the_documents_are_written_when_asked() {
    let Ok(dir) = std::env::var("DOC_NOTE_LANGUAGE_OUT") else { return };
    assert_eq!(doc_l10n::approval(), Approval::Draft, "run with DOC_L10N_APPROVAL=draft");
    std::fs::create_dir_all(&dir).unwrap();
    let shipped = Labeler::shipped();
    let (en, es, ar, en_ar) = langs();
    let pairs: [Pair<'_>; 3] = [("stet-en-es-419", &en, &es, es_samples(), [false, false]), ("stet-es-419-en", &es, &en, es_samples(), [false, false]), ("stet-rtl-en-arb", &en_ar, &ar, ar_samples(), [false, true])];
    for (name, l0, l1, samples, rtl) in pairs {
        for (suffix, compat) in [("", Compat::product()), ("-before", off())] {
            let j = job(&shipped, l0, l1, &samples, rtl, &compat);
            std::fs::write(format!("{dir}/{name}{suffix}.docx"), doc_stet_handler::docx::stet_docx(&j).unwrap()).unwrap();
        }
    }
}
