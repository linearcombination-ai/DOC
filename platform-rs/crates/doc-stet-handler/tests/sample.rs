//! The G2 samples: real STET documents from the real inputs, for a person to open in Word. Written to `DOC_STET_SAMPLES_OUT` (CI keeps them); with no variable the
//! test still builds each one and checks it, into a temporary directory.
//!
//! Stage 7 (DOC's look): the samples are written in the look the captain asked for, with the default flag set (bridge text and bullet styles on).
//!
//! * `en-es-419`: the full document of the core experiment's `f3_en__es-419` (English words, Spanish target), and `en-es-419-double-spaced`: its first 12 words with
//!   `use_increased_line_spacing` (the stage 6 sample was made from a crafted file whose first row is a header, which the reader takes for a word: see the report);
//! * `tpi-en`: the full document of the Tok Pisin file, whose fourth column has both shapes (a bold list; marked up verse text);
//! * `gu-bullets-on` and `id-bullets-on` (and, for the comparison, the same with `-bullet_styles` as `...-off`, kept in the summary only): the bundled Gujarati and
//!   Indonesian files; the typed bullet `•` in front of a list item is stripped when on. No Gujarati or Indonesian USFM is in the fixtures, so their verse columns are
//!   empty; the definitions are the sample;
//! * `gu-script`: the first words of the real Gujarati file, to see the script display in Word; `scripts`: one word per script STET text can be in, to see every script;
//! * `fonts-diagnostic`: for each script the same line in several candidate faces and three markups, labelled, for the captain to say which render on his machine;
//! * `bridge`: one small document that asks the same passages twice, without and with the bridge handling (es-419's Genesis 7:19-20 and Psalm 105:5-6).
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
    let compat = Compat::parity();
    let mut summary: BTreeMap<String, Value> = BTreeMap::new();

    // 1 and 2: the real documents
    let en_es = oracle.job("f3_en__es-419", &compat);
    let docx = write(&dir, "en-es-419", &en_es, json!("English words, es-419 target; the whole document, default flag set"), &mut summary);
    assert!(document_xml(&docx).contains("<w:tblHeader/>"));
    let mut spaced = oracle.job("f3_en__es-419", &compat);
    spaced.use_increased_line_spacing = true;
    spaced.entries.truncate(12);
    write(&dir, "en-es-419-double-spaced", &spaced, json!("the first 12 words of the real English file with use_increased_line_spacing: the text rows are double spaced"), &mut summary);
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
        let off = read_source(&table, &c, &Compat::parity().with_overrides("-bullet_styles").unwrap());
        let on = read_source(&table, &c, &Compat::parity());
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
            let compat = if flag == "on" { Compat::parity() } else { Compat::parity().with_overrides("-bullet_styles").unwrap() };
            let (job, findings) = job_of(&req, &dtos, &[], &en_books, ty, &compat, &clock);
            // the OFF documents are for the counts only; the sample the captain opens is the default (ON)
            let docx = if flag == "on" { write(&dir, &format!("{lang}-bullets-on"), &job, json!({"bullet_styles": flag, "entries": pick.len(), "findings": findings, "verse_columns": "empty: no USFM for this language in the fixtures; the definitions are what the sample shows"}), &mut summary) } else { stet_docx(&job).unwrap() };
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
    let (as_python_job, py_findings) = job_of(&req, &dtos, &source, &target, (&en_type, &es_type), &Compat::parity().with_overrides("-bridge_aware_lookup").unwrap(), &clock);
    let (job, findings) = job_of(&req, &dtos, &source, &target, (&en_type, &es_type), &Compat::parity(), &clock);
    let empty = |j: &StetDocJob| j.entries.iter().flat_map(|e| &e.entry.passage_entries).filter(|p| p.target_text.is_empty()).count();
    let (py_empty, now_empty) = (empty(&as_python_job), empty(&job));
    assert!(py_empty > now_empty, "the default prints text where Python printed none ({py_empty} -> {now_empty})");
    // one small document: the same passages asked twice, without and with the bridge handling, each group with the plain-words explanation and the reference text
    // saying what is bridged (the entries are put together here; the writer and the flag are the real ones)
    let demo = bridge_demo(&job, &as_python_job, &bridges.iter().take(4).map(|b| (b.0.clone(), b.2.clone())).collect::<Vec<_>>());
    let docx = write(&dir, "bridge", &demo, json!({"what": "the same four passages asked without (OFF, as Python) and with (ON, the default) the bridge handling", "passages_with_no_target_text_off": py_empty, "passages_with_no_target_text_on": now_empty, "findings_off": py_findings, "findings_on": findings, "bridges_used": bridges.iter().take(4).map(|b| format!("{} {} ({})", b.0, b.3, b.2)).collect::<Vec<_>>()}), &mut summary);
    assert!(first_text(&document_xml(&docx), "<w:tbl>"));
    let empty_target_cells = |j: &StetDocJob| j.entries.iter().map(|e| e.entry.passage_entries.iter().filter(|p| p.target_text.is_empty()).count()).collect::<Vec<_>>();
    assert!(empty_target_cells(&demo).chunks(2).all(|c| c == [2, 0]), "OFF: both cells empty; ON: the bridge's text in both: {:?}", empty_target_cells(&demo));
    // the visible note (round 10): a bridged cell says so, quiet (grey, 9 pt, not bold, upright), on a paragraph under the text; the OFF half has no bridged text and so no note
    let bridge_xml = document_xml(&docx);
    let notes = bridge_xml.matches("Text of the bridge ").count();
    assert!(notes >= 4 && bridge_xml.contains(r#"<w:b w:val="0"/><w:color w:val="767676"/><w:sz w:val="18"/>"#) && !bridge_xml.contains(r#"<w:i/><w:sz w:val="18"/>"#), "the ON half carries the note: {notes}");

    // 5: a Gujarati document to see the script display, and one word per script
    let gu_table = read_stet(&support::bundled("gu")).expect("reads").value;
    {
        let rec = &oracle.oracle["f1"]["gu"];
        let l0 = support::pairs(&rec["book_lists"]["gu"]);
        let l1 = support::pairs(&rec["book_lists"]["en"]);
        let c = support::ctx("gu", "en", &l0, &l1, &en);
        let set = read_source(&gu_table, &c, &Compat::parity());
        let dtos: Vec<WordEntryDto> = set.dtos.iter().take(12).cloned().collect();
        let req = StetRequest { lang0_code: "gu".to_string(), lang1_code: "en".to_string(), use_increased_line_spacing: false };
        let en_code = code_of(&en_books.first().expect("English books").resource_type_name);
        let (job, findings) = job_of(&req, &dtos, &[], &en_books, (en_code.as_str(), en_code.as_str()), &Compat::parity(), &clock);
        let docx = write(&dir, "gu-script", &job, json!({"entries": dtos.len(), "findings": findings, "what": "the first 12 words of the real Gujarati file (Gujarati headings and definitions); the verse columns are empty (no Gujarati USFM in the fixtures)"}), &mut summary);
        let x = document_xml(&docx);
        assert!(x.contains(r#"w:cs="Nirmala UI" w:hint="cs"/>"#) && x.contains(r#"<w:lang w:bidi="gu-IN"/>"#), "the Gujarati runs name a face Word has");
    }
    let scripts_job = scripts_sample(&oracle.job("f3_en__es-419", &compat));
    let docx = write(&dir, "scripts", &scripts_job, json!({"what": "one word per script, with a phrase in the heading, the definition and both columns of one passage"}), &mut summary);
    let t = doc_docx::package::read_parts(&docx).unwrap().into_iter().find(|(n, _)| n == "word/fontTable.xml").map(|(_, b)| String::from_utf8(b).unwrap()).expect("the font table");
    summary.get_mut("scripts").unwrap()["faces_in_the_font_table"] = json!(t.matches("<w:font ").count());

    // the font diagnostic: each script's line with each candidate face in three markups, labelled (the captain still sees empty boxes; this asks his machine which face and markup work)
    let diagnostic = doc_wordtable::stet::write(&doc_wordtable::diagnostic::font_diagnostic()).unwrap();
    std::fs::write(dir.join("fonts-diagnostic.docx"), &diagnostic).unwrap();
    let odia = doc_wordtable::stet::write(&doc_wordtable::diagnostic::odia_diagnostic()).unwrap();
    std::fs::write(dir.join("odia-diagnostic.docx"), &odia).unwrap();
    summary.insert("odia-diagnostic".to_string(), json!({"bytes": odia.len(), "notes": "round 14: one row per assigned code point of U+0B01..U+0B77, one column per face (same markup as real documents), a no-face column and a document-own column"}));
    summary.insert("fonts-diagnostic".to_string(), json!({"bytes": diagnostic.len(), "scripts": doc_wordtable::diagnostic::CANDIDATES.len(), "notes": "each script: the Noto Sans control and the candidate faces, in markup A (own slot only), B (all four slots), C (all slots and the complex-script flag)"}));

    std::fs::write(dir.join("samples.json"), serde_json::to_string_pretty(&summary).unwrap()).unwrap();
    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
}

use doc_stet::markdown::{Block as MdBlock, Inline as MdInline};
use doc_stet::PassageEntry;

fn paragraph(text: &str) -> MdBlock {
    MdBlock::Paragraph { inlines: vec![MdInline::Text(text.to_string())] }
}

/// The bridge sample: for each bridge the two asked passages (its first and last verse) as the OFF entry (Python's: an empty cell) and the ON entry (the bridge's text
/// in both cells), each with a definition that says in plain words what the group shows, and the target reference saying that the book has the verses as one block.
fn bridge_demo(on: &StetDocJob, off: &StetDocJob, bridges: &[(String, String)]) -> StetDocJob {
    let mut demo = on.clone();
    demo.entries.clear();
    for pair in 0..on.entries.len() / 2 {
        let label = &bridges[pair].1;
        for (job, is_on) in [(off, false), (on, true)] {
            let mut e = job.entries[pair * 2].clone();
            let second = job.entries[pair * 2 + 1].clone();
            e.entry.passage_entries.extend(second.entry.passage_entries);
            let name = e.heading.rsplit_once(' ').map_or(e.heading.clone(), |(n, _)| n.to_string());
            let chapter = e.entry.passage_entries[0].target_reference.rsplit_once(' ').map_or(String::new(), |(_, cv)| cv.split(':').next().unwrap_or("").to_string());
            for p in &mut e.entry.passage_entries {
                p.target_reference = format!("{} [es-419 has verses {label} as one block]", p.target_reference);
            }
            e.heading = format!("{name} {chapter}:{label}, asked verse by verse: bridge handling {}", if is_on { "ON (the default)" } else { "OFF (as Python)" });
            e.definition_blocks = vec![
                paragraph(&format!("What this shows: in the Spanish Bible (es-419) {name} {chapter}:{label} is one block of text that covers more than one verse number. A verse bridge. The book has no verse that is only the first number, and none that is only the last.")),
                paragraph(&if is_on {
                    format!("Bridge handling ON: the passage asked for as {name} {chapter}:{} is found inside the bridge, so the Spanish column prints the whole block of text of {chapter}:{label}. The same text stands under each of the two verse numbers, because the book does not split it.", label.split('-').next().unwrap_or(""))
                } else {
                    "Bridge handling OFF, as Python does it: the program looks for a verse with exactly the number asked for, finds none, and leaves the Spanish cell empty. The two Spanish cells below are empty.".to_string()
                }),
            ];
            e.entry.words = Vec::new();
            demo.entries.push(e);
        }
    }
    demo
}

fn passage(src_ref: &str, src: &str, tgt_ref: &str, tgt: &str) -> PassageEntry {
    PassageEntry {
        source_reference: src_ref.into(),
        source_text: src.into(),
        target_reference: tgt_ref.into(),
        target_text: tgt.into(),
        source_paragraphs: vec![src.into()],
        target_paragraphs: vec![tgt.into()],
        source_text_with_bolding: None,
        occurrence_index: 1,
        occurrence_total: 1,
        source_bridges: Vec::new(),
        target_bridges: Vec::new(),
        source_verses: Vec::new(),
        target_verses: Vec::new(),
    }
}

/// One word per script: a template entry (the first of the real document) with its heading, definition and one passage replaced.
fn scripts_sample(template: &StetDocJob) -> StetDocJob {
    // (script, a phrase meaning "God is love" in it, as the heading word)
    const PHRASES: [(&str, &str); 24] = [
        ("Latin (control)", "God is love"),
        ("Cyrillic (control)", "Бог есть любовь"),
        ("Greek (control)", "Ο Θεός είναι αγάπη"),
        ("Gujarati", "ઈશ્વર પ્રેમ છે"),
        ("Devanagari (Hindi)", "परमेश्वर प्रेम है।"),
        ("Bengali", "ঈশ্বর প্রেম"),
        ("Gurmukhi (Punjabi)", "ਰੱਬ ਪਿਆਰ ਹੈ।"),
        ("Odia", "ଈଶ୍ୱର ପ୍ରେମ ଅଟନ୍ତି।"),
        ("Tamil", "கடவுள் அன்பாகவே இருக்கிறார்."),
        ("Telugu", "దేవుడు ప్రేమాస్వరూపి."),
        ("Kannada", "ದೇವರು ಪ್ರೀತಿಯಾಗಿದ್ದಾನೆ."),
        ("Malayalam", "ദൈവം സ്നേഹം ആകുന്നു."),
        ("Sinhala", "දෙවියන් වහන්සේ ප්‍රේමයයි."),
        ("Thai", "พระเจ้าทรงเป็นความรัก"),
        ("Khmer", "ព្រះជាសេចក្ដីស្រឡាញ់"),
        ("Burmese", "ဘုရားသခင်သည် ချစ်ခြင်းမေတ္တာ ဖြစ်တော်မူ၏။"),
        ("Arabic", "الله محبة"),
        ("Hebrew", "אלהים אהבה"),
        ("Amharic (Ethiopic)", "እግዚአብሔር ፍቅር ነው።"),
        ("Georgian", "ღმერთი სიყვარულია"),
        ("Armenian", "Աստված սեր է"),
        ("Chinese (Han)", "上帝就是爱"),
        ("Japanese (Han and kana)", "神は愛です"),
        ("Korean (Hangul)", "하나님은 사랑이시라"),
    ];
    let mut job = template.clone();
    let base = template.entries.iter().find(|e| !e.entry.passage_entries.is_empty()).expect("an entry with a passage").clone();
    job.entries = PHRASES
        .iter()
        .map(|(script, phrase)| {
            let mut e = base.clone();
            e.heading = format!("{script}: {phrase}");
            e.definition_blocks = vec![paragraph(&format!("{phrase}. A definition paragraph in {script}: {phrase}, {phrase}.")), MdBlock::List { loose: false, items: vec![vec![MdInline::Text(format!("{phrase} (a list item)"))]] }];
            e.entry.words = vec![(*phrase).to_string()];
            e.entry.bolded_phrases = Vec::new();
            e.entry.passage_entries = vec![passage("Source 1:1", &format!("{phrase} — {phrase}"), "Target 1:1", &format!("English next to it: {phrase} and more English"))];
            e
        })
        .collect();
    job
}
