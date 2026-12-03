//! The G2 samples: real STET documents from the real inputs, for a person to open in Word. Written to `DOC_STET_SAMPLES_OUT` (CI keeps them); with no variable the
//! test still builds each one and checks it, into a temporary directory.
//!
//! * `en-es-419`: the full document of the core experiment's `f3_en__es-419` (English words, Spanish target), and its double spaced form;
//! * `tpi-en`: the full document of the Tok Pisin file, whose fourth column has both shapes (a bold list; marked up verse text);
//! * `gu-bullets-off` / `gu-bullets-on` and `id-...`: the bundled Gujarati and Indonesian files read with `bullet_styles` off and on; the typed bullet `•` in front
//!   of a list item is stripped when on. No Gujarati or Indonesian USFM is in the fixtures, so their verse columns are empty; the definitions are the sample;
//! * `bridge`: es-419's Genesis 7:19-20 and Psalm 105:5-6 (the two bridges the fixtures hold), asked for by their first verse.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod oracle_docs;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use doc_stet::{build_entries, build_job, read_source, BuildInput, Compat, LoadedBook, PassageRefDto, StetDocJob, StetRequest, WordEntryDto};
use doc_stet_handler::docx::stet_docx;
use doc_wordread::read_stet;
use oracle_docs::{now, support, Oracle};
use serde_json::{json, Value};

fn out_dir() -> PathBuf {
    let d = match std::env::var("DOC_STET_SAMPLES_OUT") {
        Ok(d) => PathBuf::from(d),
        Err(_) => std::env::temp_dir().join(format!("stet-samples-{}", std::process::id())),
    };
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn document_xml(docx: &[u8]) -> String {
    let parts = doc_docx::package::read_parts(docx).unwrap();
    String::from_utf8(parts.into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap()
}

/// What a person looks for in Word, counted from the document itself.
fn stats(docx: &[u8], job: &StetDocJob) -> Value {
    let xml = document_xml(docx);
    json!({
        "words": job.entries.len(),
        "tables": xml.matches("<w:tbl>").count(),
        "passages": job.entries.iter().map(|e| e.entry.passage_entries.len()).sum::<usize>(),
        "header_rows_that_repeat": xml.matches("<w:tblHeader/>").count(),
        "text_rows_that_cannot_split": xml.matches("<w:cantSplit/>").count(),
        "checkboxes": xml.matches('\u{2610}').count(),
        "bold_runs_in_cells": xml.matches("<w:b/>").count(),
        "list_bullet_paragraphs": xml.matches("<w:pStyle w:val=\"ListBullet\"/>").count(),
        "double_spaced_paragraphs": xml.matches("w:line=\"480\" w:lineRule=\"auto\"").count(),
        "sections": xml.matches("<w:sectPr").count(),
        "bytes": docx.len(),
    })
}

fn write(dir: &Path, name: &str, job: &StetDocJob, notes: Value, summary: &mut BTreeMap<String, Value>) -> Vec<u8> {
    let docx = stet_docx(job).unwrap();
    std::fs::write(dir.join(format!("{name}.docx")), &docx).unwrap();
    std::fs::write(dir.join(format!("{name}.job.json")), serde_json::to_string_pretty(job).unwrap()).unwrap();
    let mut s = stats(&docx, job);
    s["notes"] = notes;
    summary.insert(name.to_string(), s);
    docx
}

/// The resource type code of a resource type name.
fn code_of(name: &str) -> String {
    doc_lookup::tables_gen::RESOURCE_TYPE_CODES_AND_NAMES.iter().find(|(_, n)| *n == name).map(|(c, _)| (*c).to_string()).unwrap_or_else(|| panic!("no code for {name}"))
}

fn first_text(xml: &str, needle: &str) -> bool {
    xml.contains(needle)
}

/// The job of a built set of entries, from a request.
fn job_of(req: &StetRequest, dtos: &[WordEntryDto], source: &[LoadedBook], target: &[LoadedBook], types: (&str, &str), compat: &Compat, clock: &str) -> (StetDocJob, Vec<String>) {
    let built = build_entries(&BuildInput { lang0: &req.lang0_code, lang1: &req.lang1_code, lang0_type: types.0, lang1_type: types.1, dtos, source_books: source, target_books: target }, compat).unwrap();
    let findings = built.findings.iter().map(|f| f.code.to_string()).collect();
    (build_job(req, built, &now(clock), compat).unwrap(), findings)
}

#[test]
fn the_g2_samples_are_written() {
    let dir = out_dir();
    let oracle = Oracle::load();
    let clock = oracle.doc("f3_en__es-419")["clock"].as_str().unwrap().to_string();
    let compat = Compat::default();
    let mut summary: BTreeMap<String, Value> = BTreeMap::new();

    // 1 and 2: the real documents
    let en_es = oracle.job("f3_en__es-419", &compat);
    let docx = write(&dir, "en-es-419", &en_es, json!("English words, es-419 target; the whole document, default flag set"), &mut summary);
    assert!(document_xml(&docx).contains("<w:tblHeader/>"));
    let spaced = oracle.job("f4_en_es419_spacing", &compat);
    write(&dir, "en-es-419-double-spaced", &spaced, json!("the crafted English file with use_increased_line_spacing: the text rows are double spaced"), &mut summary);
    let tpi = oracle.job("f3_tpi__en", &compat);
    let docx = write(&dir, "tpi-en", &tpi, json!("Tok Pisin source, English target; the real tpi file has both fourth-column shapes"), &mut summary);
    let marked = tpi.entries.iter().flat_map(|e| &e.entry.passage_entries).filter(|p| p.source_text_with_bolding.is_some()).count();
    let listed = tpi.entries.iter().filter(|e| !e.entry.bolded_phrases.is_empty()).count();
    assert!(marked > 0 && listed > 0, "both shapes in the tpi document: {marked} marked-up passages, {listed} entries with a bold list");
    summary.get_mut("tpi-en").unwrap()["fourth_column"] = json!({"entries_with_a_bold_list": listed, "passages_from_marked_up_text": marked});
    assert!(document_xml(&docx).contains("<w:b w:val=\"0\"/>"), "a marked-up verse writes its not-bold runs explicitly, as Python does");

    // 3: the bullet flag, on the real gu and id files (target English from the oracle's English books)
    let en_doc = oracle.doc("f3_en__es-419");
    let en_books = support::loaded(en_doc, "lang0", &oracle.books);
    let en = support::english();
    for lang in ["gu", "id"] {
        let rec = &oracle.oracle["f1"][lang];
        let l0 = support::pairs(&rec["book_lists"][lang]);
        let l1 = support::pairs(&rec["book_lists"]["en"]);
        let table = read_stet(&support::bundled(lang)).expect("reads").value;
        let c = support::ctx(lang, "en", &l0, &l1, &en);
        let off = read_source(&table, &c, &Compat::default());
        let on = read_source(&table, &c, &Compat::default().with_overrides("bullet_styles").unwrap());
        let changed: Vec<usize> = (0..off.dtos.len()).filter(|i| off.dtos[*i].definition != on.dtos[*i].definition).collect();
        assert!(!changed.is_empty(), "{lang}: the flag changes some definitions");
        // the first three entries the flag changes, then the two before them, so the page shows both
        let pick: Vec<usize> = changed.iter().copied().take(3).collect();
        let req = StetRequest { lang0_code: lang.to_string(), lang1_code: "en".to_string(), use_increased_line_spacing: false };
        let en_code = code_of(&en_books.first().expect("English books").resource_type_name);
        let ty = (en_code.as_str(), en_code.as_str());
        let mut typed_bullet_lines = (0usize, 0usize);
        for (flag, set) in [("off", &off), ("on", &on)] {
            let dtos: Vec<WordEntryDto> = pick.iter().map(|i| set.dtos[*i].clone()).collect();
            let compat = if flag == "on" { Compat::default().with_overrides("bullet_styles").unwrap() } else { Compat::default() };
            let (job, findings) = job_of(&req, &dtos, &[], &en_books, ty, &compat, &clock);
            let docx = write(&dir, &format!("{lang}-bullets-{flag}"), &job, json!({"bullet_styles": flag, "entries": pick.len(), "findings": findings, "verse_columns": "empty: no USFM for this language in the fixtures; the definitions are what the sample shows"}), &mut summary);
            let xml = document_xml(&docx);
            let typed = xml.matches('\u{2022}').count();
            let styled = xml.matches("<w:pStyle w:val=\"ListBullet\"/>").count();
            if flag == "off" {
                typed_bullet_lines.0 = typed;
            } else {
                typed_bullet_lines.1 = typed;
                assert!(styled > 0, "{lang}: on writes list bullet paragraphs");
            }
        }
        summary.get_mut(&format!("{lang}-bullets-on")).unwrap()["typed_bullet_glyphs_in_the_document"] = json!({"off": typed_bullet_lines.0, "on": typed_bullet_lines.1});
        if lang == "gu" {
            assert!(typed_bullet_lines.1 < typed_bullet_lines.0 || typed_bullet_lines.0 == 0, "gu: on strips the typed bullet ({typed_bullet_lines:?})");
        }
    }

    // 4: a bridge: es-419's own bridges, source and target both from the verse maps Python left (the es-419 text is the target; the English source is the bridge too if
    // en has one, else the verse as English has it)
    let mut bridges: Vec<(String, String, String, String)> = Vec::new(); // book, type, label, first verse
    for ((lang, book, ty), verses) in &oracle.books {
        if lang != "es-419" {
            continue;
        }
        for ch in &verses.chapters {
            for v in &ch.verses {
                if v.label.contains('-') && v.first != 0 && v.first != v.last {
                    bridges.push((book.clone(), ty.clone(), v.label.clone(), format!("{}:{}", ch.number, v.first)));
                }
            }
        }
    }
    bridges.sort();
    assert!(bridges.len() >= 2, "the fixtures hold es-419 bridges: {bridges:?}");
    let (mut dtos, mut target, mut source): (Vec<WordEntryDto>, Vec<LoadedBook>, Vec<LoadedBook>) = (Vec::new(), Vec::new(), Vec::new());
    let mut used_types = None;
    for (book, ty, label, cv) in bridges.iter().take(4) {
        let (chapter, verse) = cv.split_once(':').unwrap();
        let name = doc_lookup::tables_gen::BOOK_NAMES.iter().find(|(c, _)| c.eq_ignore_ascii_case(book)).map(|(_, n)| (*n).to_string()).unwrap_or_else(|| book.clone());
        let key = |lang: &str| (lang.to_string(), book.clone(), ty.clone());
        let Some(es) = oracle.books.get(&key("es-419")) else { continue };
        let en_key = oracle.books.keys().find(|(l, b, _)| l == "en" && b == book).cloned();
        let Some(en_key) = en_key else { continue };
        used_types.get_or_insert((code_of(&en_key.2), code_of(ty)));
        target.push(LoadedBook { lang: "es-419".into(), resource_type_name: ty.clone(), national_book_name: name.clone(), verses: es.clone() });
        source.push(LoadedBook { lang: "en".into(), resource_type_name: en_key.2.clone(), national_book_name: name.clone(), verses: oracle.books[&en_key].clone() });
        // the first verse of the bridge, and the bridge's last verse (both are inside it)
        let last = label.split_once('-').map(|(_, b)| b.trim().to_string()).unwrap_or_else(|| verse.to_string());
        for v in [verse.to_string(), last] {
            dtos.push(WordEntryDto {
                words: vec![format!("{name} {chapter}:{v}")],
                passage_ref_dtos: vec![PassageRefDto { lang0_code: "en".into(), lang1_code: "es-419".into(), book_code: book.clone(), book_name: name.clone(), chapter_num: chapter.parse().unwrap(), source_reference: format!("{name} {chapter}:{v}"), target_reference: format!("{name} {chapter}:{v}"), verse_refs: vec![v.clone()], source_text_with_bolding: None }],
                ..WordEntryDto::default()
            });
        }
    }
    let (en_type, es_type) = used_types.expect("a bridge book with an English counterpart");
    let req = StetRequest { lang0_code: "en".into(), lang1_code: "es-419".into(), use_increased_line_spacing: false };
    let (as_python_job, py_findings) = job_of(&req, &dtos, &source, &target, (&en_type, &es_type), &Compat::default().with_overrides("-bridge_aware_lookup").unwrap(), &clock);
    let (job, findings) = job_of(&req, &dtos, &source, &target, (&en_type, &es_type), &Compat::default(), &clock);
    let empty = |j: &StetDocJob| j.entries.iter().flat_map(|e| &e.entry.passage_entries).filter(|p| p.target_text.is_empty()).count();
    let (py_empty, now_empty) = (empty(&as_python_job), empty(&job));
    assert!(py_empty > now_empty, "the default prints text where Python printed none ({py_empty} -> {now_empty})");
    write(&dir, "bridge-as-python", &as_python_job, json!({"bridge_aware_lookup": "off, as Python", "passages_with_no_target_text": py_empty, "findings": py_findings}), &mut summary);
    let docx = write(&dir, "bridge", &job, json!({"bridge_aware_lookup": "on, the default", "passages_with_no_target_text": now_empty, "findings": findings, "bridges_used": bridges.iter().take(4).map(|b| format!("{} {} ({})", b.0, b.3, b.2)).collect::<Vec<_>>()}), &mut summary);
    assert!(first_text(&document_xml(&docx), "<w:tbl>"));

    std::fs::write(dir.join("samples.json"), serde_json::to_string_pretty(&summary).unwrap()).unwrap();
    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
}
