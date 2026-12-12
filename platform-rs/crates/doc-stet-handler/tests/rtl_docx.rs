#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The STET document of a right-to-left job: the table's direction and column order, `w:bidi` on the paragraphs of a right-to-left column, the language of its
//! Arabic-script runs, the mirrored header and footer, the upright notice, and nothing of it in a left-to-right job (its document is the one it was). The jobs are made
//! here from in-code sample strings (Arabic script and Latin), with a made-up right-to-left language `qxr` for the catalog's direction: no language file is read.

use doc_stet::markdown::{Block, Inline as Md};
use doc_stet::{JobEntry, NowParts, PassageEntry, RtlLayout, StetDocJob, WordEntry};
use doc_stet_handler::docx::{rtl_layout, stet_document, stet_docx};
use doc_wordtable::stet::{self as w, Block as WBlock};

const WORD: &str = "\u{0643}\u{0644}\u{0645}\u{0629}";
const SENTENCE: &str = "\u{0647}\u{0630}\u{0627} \u{0646}\u{0635} \u{0639}\u{0631}\u{0628}\u{064a}";
const NOTICE: &str = "\u{0644}\u{0627} \u{064a}\u{0648}\u{062c}\u{062f} \u{0646}\u{0635}";

fn job(lang0: &str, lang1: &str, rtl: RtlLayout, notices: Vec<String>) -> StetDocJob {
    let passage = PassageEntry {
        source_reference: "Ref 1:1".into(),
        source_text: SENTENCE.into(),
        target_reference: "Ref 2:1".into(),
        target_text: "Target".into(),
        source_paragraphs: vec![SENTENCE.into()],
        target_paragraphs: vec!["Target".into()],
        source_text_with_bolding: None,
        occurrence_index: 1,
        occurrence_total: 1,
        source_bridges: vec!["19-20".into()],
        target_bridges: Vec::new(),
        source_verses: Vec::new(),
        target_verses: Vec::new(),
    };
    let entry = WordEntry { words: vec![WORD.into()], strongs_numbers: String::new(), definition: String::new(), passage_entries: vec![passage], bolded_phrases: Vec::new() };
    StetDocJob {
        version: 1,
        lang0_code: lang0.into(),
        lang1_code: lang1.into(),
        use_increased_line_spacing: false,
        header_phrase: "STET".into(),
        footer_text: "Generated".into(),
        footer_phrase: "Generated".into(),
        now: NowParts { year: 2026, month: 12, day: 6, hour: 12, minute: 0, second: 0 },
        column_headers: [WORD.into(), "Target Reference".into(), "Status".into(), "OK".into()],
        bridge_note: format!("{WORD} {{}}."),
        missing_note: None,
        entries: vec![JobEntry {
            heading: WORD.into(),
            definition_blocks: vec![Block::Paragraph { inlines: vec![Md::Text(SENTENCE.into())] }, Block::List { loose: false, items: vec![vec![Md::Text(WORD.into())]] }],
            entry,
        }],
        empty_verse_languages: Vec::new(),
        verse_notices: notices,
        no_text_note: None,
        target_notes: None,
        compat: Vec::new(),
        rtl,
    }
}

fn paragraphs(doc: &w::StetDocument) -> Vec<&w::Paragraph> {
    let mut out: Vec<&w::Paragraph> = doc.header.iter().chain(doc.footer.iter()).collect();
    for b in &doc.body {
        match b {
            WBlock::Paragraph(p) => out.push(p),
            WBlock::Table(t) => out.extend(t.rows.iter().flat_map(|r| r.cells.iter().flat_map(|c| c.paragraphs.iter()))),
        }
    }
    out
}

fn table(doc: &w::StetDocument) -> &w::Table {
    doc.body.iter().find_map(|b| if let WBlock::Table(t) = b { Some(t) } else { None }).unwrap()
}

#[test]
fn a_left_to_right_job_writes_no_right_to_left_markup_and_its_document_is_the_one_the_default_layout_gives() {
    let j = job("en", "es-419", RtlLayout::default(), Vec::new());
    let doc = stet_document(&j);
    assert!(!table(&doc).bidi_visual && doc.label.is_none());
    assert!(paragraphs(&doc).iter().all(|p| !p.bidi && p.lang.is_none()));
    // Arabic-script text in a left-to-right document is written as it always was (the table's Arabic row)
    let zip = stet_docx(&j).unwrap();
    let xml = String::from_utf8(doc_docx::package::read_parts(&zip).unwrap().into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap();
    assert!(!xml.contains("bidiVisual") && !xml.contains("<w:bidi/>") && xml.contains(r#"<w:lang w:bidi="ar-SA"/>"#), "{xml}");
    // a layout with no right-to-left language is the default one, and is not in the job's JSON
    let none = rtl_layout("en", &[("en", false), ("es-419", false)]);
    assert!(none.is_none() && none == RtlLayout::default());
    assert!(serde_json::to_value(&j).unwrap().get("rtl").is_none());
}

#[test]
fn an_urdu_source_is_a_bidi_visual_table_its_source_cells_and_its_word_are_bidi_and_its_target_cells_are_not() {
    let j = job("ur", "en", rtl_layout("ur", &[("ur", false), ("en", false)]), vec![NOTICE.into()]);
    assert_eq!(j.rtl.label.as_deref(), Some("ur"));
    assert!(j.rtl.column_rtl(0) && !j.rtl.column_rtl(1), "Urdu reads right to left whatever the catalog says: {:?}", j.rtl);
    let doc = stet_document(&j);
    let t = table(&doc);
    assert!(t.bidi_visual, "the source column stands at the right margin");
    // the row order of the model is the source first: the first cell of every row is the source's
    for row in &t.rows {
        assert_eq!(row.cells.len(), 3);
    }
    let text = &t.rows[2];
    assert!(text.cells[0].paragraphs.iter().all(|p| p.bidi && p.lang.is_some_and(|l| l.arabic.lang == "ur-PK")), "the source cell and its bridge note");
    assert!(text.cells[1].paragraphs.iter().all(|p| !p.bidi), "the English target cell is left to right");
    assert!(!text.cells[2].paragraphs[0].bidi, "the checkbox");
    // the header row: the column titles are the label language's: bidi when they start in Arabic script (the first), not "Target Reference"
    let head = &t.rows[0];
    assert!(head.cells[0].paragraphs[0].bidi && !head.cells[1].paragraphs[0].bidi && !head.cells[2].paragraphs[0].bidi);
    // the heading and the definition are the source language's
    for p in doc.body.iter().filter_map(|b| if let WBlock::Paragraph(p) = b { Some(p) } else { None }).filter(|p| p.style.as_deref() == Some("Heading2") || p.style.as_deref() == Some("ListBullet")) {
        assert!(p.bidi, "{p:?}");
    }
    // the header and the footer are mirrored by bidi; the notice is right to left and upright
    assert!(doc.header.iter().chain(doc.footer.iter()).all(|p| p.bidi));
    let notice = match &doc.body[0] {
        WBlock::Paragraph(p) => p,
        WBlock::Table(_) => panic!("the notice comes first"),
    };
    assert!(notice.bidi);
    assert!(matches!(&notice.inlines[0], w::Inline::Text(_, p) if !p.italic), "upright");
    assert_eq!(doc.label.map(|l| l.arabic.lang), Some("ur-PK"));
}

#[test]
fn an_english_source_with_a_persian_target_is_a_left_to_right_table_with_a_right_to_left_column() {
    let j = job("en", "fa", rtl_layout("en", &[("en", false), ("fa", false)]), Vec::new());
    assert_eq!(j.rtl.label, None);
    let doc = stet_document(&j);
    let t = table(&doc);
    assert!(!t.bidi_visual);
    let text = &t.rows[2];
    assert!(!text.cells[0].paragraphs[0].bidi && text.cells[1].paragraphs[0].bidi);
    assert!(text.cells[1].paragraphs[0].lang.is_some_and(|l| l.arabic.lang == "fa-IR"));
    assert!(doc.header.iter().all(|p| !p.bidi), "the header is the English label set's");
    assert!(doc.label.is_none());
}

#[test]
fn a_catalog_direction_alone_makes_a_column_right_to_left_without_a_language_tag() {
    // `qxr`: a made-up language the catalog says reads right to left, with no label set and none of ar, fa, ur: the column is bidi, its runs keep the table's Arabic row
    let l = rtl_layout("en", &[("en", false), ("qxr", true)]);
    assert_eq!(l.label, None);
    assert!(!l.column_rtl(0) && l.column_rtl(1));
    let doc = stet_document(&job("en", "qxr", l, Vec::new()));
    let text = &table(&doc).rows[2];
    assert!(text.cells[1].paragraphs[0].bidi && text.cells[1].paragraphs[0].lang.is_none());
    // and as the source the table is bidi visual with English labels
    let l = rtl_layout("en", &[("qxr", true), ("en", false)]);
    let doc = stet_document(&job("qxr", "en", l, Vec::new()));
    assert!(table(&doc).bidi_visual && doc.label.is_none() && doc.header.iter().all(|p| !p.bidi));
}

#[test]
fn the_layout_follows_the_labels_and_the_catalog() {
    let l = rtl_layout("fa-IR", &[("fa", false), ("arb", false)]);
    assert_eq!(l.label.as_deref(), Some("fa"));
    assert!(l.column_rtl(0) && l.column_rtl(1));
    assert_eq!(rtl_layout("ur-Deva", &[("ur-Deva", false)]), RtlLayout::default(), "Devanagari Urdu is left to right");
    // the JSON of an RTL job names the layout and a job read back is the same
    let j = job("ur", "en", rtl_layout("ur", &[("ur", false), ("en", false)]), Vec::new());
    let back: StetDocJob = serde_json::from_str(&serde_json::to_string(&j).unwrap()).unwrap();
    assert_eq!(back, j);
}

/// Sample documents for a person to open in Word (`DOC_STET_RTL_SAMPLES_OUT`, kept by CI; else a temporary directory): an Urdu label set and source with an English target
/// (the table is bidi visual: the Urdu column at the right margin), an English source with an Arabic target (a left-to-right table with a right-to-left column), and an Arabic
/// source with a Persian target. The text is a sentence in the code, not a translation of anything.
#[test]
fn right_to_left_sample_documents_are_written_well_formed() {
    let dir = match std::env::var("DOC_STET_RTL_SAMPLES_OUT") {
        Ok(d) => std::path::PathBuf::from(d),
        Err(_) => std::env::temp_dir().join(format!("stet-rtl-samples-{}", std::process::id())),
    };
    std::fs::create_dir_all(&dir).unwrap();
    let samples = [
        ("ur-en", job("ur", "en", rtl_layout("ur", &[("ur", false), ("en", false)]), vec![NOTICE.into()])),
        ("en-ar", job("en", "arb", rtl_layout("en", &[("en", false), ("arb", false)]), Vec::new())),
        ("arb-fa", job("arb", "fa", rtl_layout("arb", &[("arb", false), ("fa", false)]), Vec::new())),
    ];
    for (name, j) in &samples {
        let zip = stet_docx(j).unwrap();
        for (n, bytes) in doc_docx::package::read_parts(&zip).unwrap() {
            roxmltree::Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap_or_else(|e| panic!("{name}/{n}: {e}"));
        }
        std::fs::write(dir.join(format!("{name}.docx")), zip).unwrap();
    }
}

fn body_xml(j: &StetDocJob) -> String {
    let zip = stet_docx(j).unwrap();
    String::from_utf8(doc_docx::package::read_parts(&zip).unwrap().into_iter().find(|(n, _)| n == "word/document.xml").unwrap().1).unwrap()
}

/// A verse cell with no text holds one quiet italic line (9 pt, grey) in place of its empty paragraph; a job with no line is the document it was.
#[test]
fn a_verse_cell_with_no_text_holds_the_line_and_a_job_without_it_is_unchanged() {
    const LINE: &str = "No text is available for this passage.";
    let plain = job("en", "en", RtlLayout::default(), Vec::new());
    let before = body_xml(&plain);
    assert!(!before.contains(LINE));
    let mut j = plain.clone();
    j.entries[0].entry.passage_entries[0].target_paragraphs.clear();
    j.no_text_note = Some(LINE.into());
    let xml = body_xml(&j);
    assert_eq!(xml.matches(LINE).count(), 1, "only the empty target cell");
    assert!(xml.contains("<w:i/>") && xml.contains(r#"<w:sz w:val="18"/>"#));
    roxmltree::Document::parse(&xml).unwrap();
    // the same job without the line (a note of None) is byte for byte the plain one even though the cell is empty
    j.no_text_note = None;
    assert_ne!(body_xml(&j), before);
    assert!(!body_xml(&j).contains(LINE));
}

const UR_REF: &str = "\u{06cc}\u{0648}\u{062d}\u{0646}\u{0627} 8:15";

/// The occurrence badge in a right-to-left reference cell is fenced like a verse number and its run is itself right to left, so Word puts its leading space between the reference
/// and the badge (a bare run is laid out left to right and its space stands at the far end: "(1/3)8:15"); in a left-to-right cell nothing changes.
#[test]
fn the_occurrence_badge_of_a_right_to_left_reference_cell_is_fenced_and_right_to_left_and_a_left_to_right_one_is_unchanged() {
    for (l0, l1) in [("tpi", "ur"), ("ur", "tpi"), ("ur", "ur"), ("tpi", "tpi")] {
        let mut j = job(l0, l1, rtl_layout("en", &[(l0, false), (l1, false)]), Vec::new());
        let p = &mut j.entries[0].entry.passage_entries[0];
        (p.occurrence_total, p.occurrence_index) = (3, 1);
        if l0 == "ur" {
            p.source_reference = UR_REF.into();
        }
        if l1 == "ur" {
            p.target_reference = UR_REF.into();
        }
        let doc = stet_document(&j);
        let row = &table(&doc).rows[1];
        for (cell, rtl) in [(&row.cells[0], l0 == "ur"), (&row.cells[1], l1 == "ur")] {
            let w::Inline::Text(text, props) = &cell.paragraphs[0].inlines[1] else { panic!("the badge run") };
            assert_eq!(props.rtl, rtl, "{l0}/{l1}");
            assert_eq!(text, if rtl { "\u{200F} (1/3)\u{200F}" } else { " (1/3)" }, "{l0}/{l1}");
        }
        let xml = body_xml(&j);
        assert_eq!(xml.matches(r#"<w:rPr><w:b/><w:i/><w:rtl/></w:rPr><w:t xml:space="preserve">"#).count(), usize::from(l0 == "ur") + usize::from(l1 == "ur"), "{l0}/{l1}");
        assert_eq!(xml.matches(r#"<w:rPr><w:b/><w:i/></w:rPr><w:t xml:space="preserve"> (1/3)</w:t>"#).count(), usize::from(l0 != "ur") + usize::from(l1 != "ur"), "{l0}/{l1}");
    }
}

/// The notice for a language with no verse text names it as `اردو (Urdu)`: in a right-to-left notice the parenthesised Latin name is fenced, in a left-to-right one it is not.
#[test]
fn a_right_to_left_notice_fences_the_parenthesised_latin_name() {
    let rtl = job("ur", "en", rtl_layout("ur", &[("ur", false), ("en", false)]), vec![format!("{NOTICE} {WORD} (Urdu)")]);
    let xml = body_xml(&rtl);
    // the mark before the bracket ends the Arabic run and the Latin run begins with the bracket (the run split keeps it with the Latin word); the other follows the closing bracket
    assert!(xml.contains("(Urdu)\u{200F}</w:t>"), "{xml}");
    assert!(xml.contains("\u{200F}</w:t></w:r><w:r>") && xml.contains("<w:t xml:space=\"preserve\">(Urdu)"), "{xml}");
    assert_eq!(xml.matches('\u{200F}').count(), 2, "{xml}");
    let ltr = job("en", "en", RtlLayout::default(), vec!["No text for Urdu (ur)".into()]);
    assert!(!body_xml(&ltr).contains('\u{200F}'));
}
