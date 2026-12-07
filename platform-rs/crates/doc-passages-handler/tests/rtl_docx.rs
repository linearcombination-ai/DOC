#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Passages document of a right-to-left job: `w:bidiVisual` when the first language reads right to left (its column at the right margin), `w:bidi` on the paragraphs
//! of every right-to-left column (the reference line, the passage, the bridge note, the empty cell), the language of Arabic-script runs, the mirrored header and footer, the
//! upright notice; and nothing of it in a left-to-right job. Sample strings are in the code; `qxr` is a made-up language the catalog says reads right to left.

mod support;

use doc_passages::{JobParagraph, PassagesDocJob, RtlLayout, Run};
use doc_passages_handler::docx::{passages_document, passages_docx, rtl_layout};
use support::*;

const SENTENCE: &str = "\u{0647}\u{0630}\u{0627} \u{0646}\u{0635}";
const NOTICE: &str = "\u{0644}\u{0627} \u{064a}\u{0648}\u{062c}\u{062f} \u{0646}\u{0635}";

fn arabic_passage(reference: &str) -> P {
    passage(reference, vec![JobParagraph { runs: vec![Run::Marker("1".into()), Run::Text(SENTENCE.into()), Run::Note("note".into())] }])
}

fn job_with(rtl: RtlLayout) -> PassagesDocJob {
    PassagesDocJob { rtl, ..job(&[arabic_passage("Ref 1")], &[passage("Ref 2", verse(1))]) }
}

fn all_paragraphs(d: &doc_wordtable::Document) -> Vec<&doc_wordtable::Paragraph> {
    d.header.iter().chain(d.footer.iter()).chain(d.notices.iter()).chain(d.table.rows.iter().flat_map(|r| r.cells.iter().flat_map(|c| c.paragraphs.iter()))).collect()
}

#[test]
fn a_left_to_right_job_has_no_right_to_left_markup() {
    let j = job_with(RtlLayout::default());
    let d = passages_document(&j);
    assert!(!d.table.bidi_visual && d.label.is_none() && all_paragraphs(&d).iter().all(|p| !p.bidi && p.lang.is_none()));
    let zip = passages_docx(&j).unwrap();
    for n in ["word/document.xml", "word/header1.xml", "word/footer1.xml"] {
        let x = part(&zip, n);
        assert!(!x.contains("bidiVisual") && !x.contains("<w:bidi/>"), "{n}");
    }
    assert!(part(&zip, "word/styles.xml").contains(r#"w:bidi="ar-SA""#));
    let none = rtl_layout("en", &[("en", false), ("fr", false)]);
    assert!(none.is_none());
    assert!(serde_json::to_value(&j).unwrap().get("rtl").is_none());
}

#[test]
fn an_arabic_first_language_is_a_bidi_visual_table_with_its_column_first_and_every_paragraph_of_a_right_to_left_column_bidi() {
    let j = job_with(rtl_layout("arb", &[("arb", false), ("en", false)]));
    assert_eq!(j.rtl.label.as_deref(), Some("ar"));
    let d = passages_document(&j);
    assert!(d.table.bidi_visual);
    let row = &d.table.rows[0];
    assert!(row.cells[0].paragraphs.iter().all(|p| p.bidi && p.lang.is_some_and(|l| l.code == "ar")), "the whole Arabic cell, its leading empty paragraph and its reference line included");
    assert!(row.cells[1].paragraphs.iter().all(|p| !p.bidi), "the English cell");
    assert!(d.header.iter().chain(d.footer.iter()).all(|p| p.bidi && p.lang.is_some()), "mirrored: the style's tab stops are read from the right");
    assert_eq!(d.label.map(|l| l.code), Some("ar"));
    let zip = passages_docx(&j).unwrap();
    let xml = part(&zip, "word/document.xml");
    assert!(xml.contains(r#"<w:tbl><w:tblPr><w:bidiVisual/><w:tblW "#), "{xml}");
    assert!(xml.contains(r#"<w:pPr><w:keepNext/><w:keepLines/><w:bidi/></w:pPr>"#), "the reference line: keepNext, keepLines, then bidi: {xml}");
    assert!(xml.contains(r#"<w:p><w:pPr><w:bidi/></w:pPr></w:p>"#), "the cell's leading empty paragraph: {xml}");
    roxmltree::Document::parse(&xml).unwrap();
}

#[test]
fn an_english_first_language_with_an_urdu_second_is_left_to_right_with_one_right_to_left_column_and_the_empty_cell_follows_its_column() {
    let mut j = job_with(rtl_layout("en", &[("en", false), ("ur", false)]));
    j.rows[0].cells[1] = None;
    let d = passages_document(&j);
    assert!(!d.table.bidi_visual && d.label.is_none());
    assert!(d.table.rows[0].cells[1].paragraphs.iter().all(|p| p.bidi), "an empty cell of the right-to-left column is a right-to-left paragraph too");
    assert!(d.table.rows[0].cells[0].paragraphs.iter().all(|p| !p.bidi));
}

#[test]
fn the_notice_of_a_right_to_left_language_is_upright_and_right_to_left_and_that_of_a_left_to_right_one_is_italic() {
    let mut j = job_with(rtl_layout("ur", &[("ur", false), ("en", false)]));
    j.empty_verse_languages = vec!["ur".into(), "en".into()];
    j.verse_notices = vec![NOTICE.into(), "No text.".into()];
    let d = passages_document(&j);
    let italic = |p: &doc_wordtable::Paragraph| matches!(&p.inlines[0], doc_wordtable::Inline::Text(_, r) if r.italic);
    assert!(d.notices[0].bidi && !italic(&d.notices[0]));
    assert!(!d.notices[1].bidi && italic(&d.notices[1]));
    // a left-to-right job's notice is italic, as it was
    let j = PassagesDocJob { verse_notices: vec!["No text.".into()], empty_verse_languages: vec!["en".into()], ..job_with(RtlLayout::default()) };
    assert!(italic(&passages_document(&j).notices[0]));
}

#[test]
fn a_catalog_direction_alone_makes_a_column_right_to_left_without_a_language_tag() {
    let j = job_with(rtl_layout("en", &[("qxr", true), ("en", false)]));
    let d = passages_document(&j);
    assert!(d.table.bidi_visual && d.label.is_none());
    assert!(d.table.rows[0].cells[0].paragraphs.iter().all(|p| p.bidi && p.lang.is_none()));
    assert!(d.header.iter().all(|p| !p.bidi), "English labels: the header is not mirrored");
    // a job that is read back from its JSON gives the same document
    let back: PassagesDocJob = serde_json::from_str(&serde_json::to_string(&j).unwrap()).unwrap();
    assert_eq!(back, j);
}

/// Sample documents for a person to open in Word (`DOC_PASSAGES_RTL_SAMPLES_OUT`, kept by CI; else a temporary directory): an Arabic first language with an English second
/// (the table is bidi visual), and an English first with a Persian second. The text is a sentence in the code, not a translation of anything.
#[test]
fn right_to_left_sample_documents_are_written_well_formed() {
    let dir = match std::env::var("DOC_PASSAGES_RTL_SAMPLES_OUT") {
        Ok(d) => std::path::PathBuf::from(d),
        Err(_) => std::env::temp_dir().join(format!("passages-rtl-samples-{}", std::process::id())),
    };
    std::fs::create_dir_all(&dir).unwrap();
    let rows = [arabic_passage("Ref 1"), arabic_passage("Ref 2")];
    let en = [passage("Ref 1", verse(1)), passage("Ref 2", verse(2))];
    let samples = [
        ("arb-en", PassagesDocJob { rtl: rtl_layout("arb", &[("arb", false), ("en", false)]), header_text: "Passages: Arabic/English".into(), ..job(&rows, &en) }),
        ("en-fa", PassagesDocJob { rtl: rtl_layout("en", &[("en", false), ("fa", false)]), ..job(&en, &rows) }),
    ];
    for (name, j) in &samples {
        let zip = passages_docx(j).unwrap();
        for (n, bytes) in doc_docx::package::read_parts(&zip).unwrap() {
            roxmltree::Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap_or_else(|e| panic!("{name}/{n}: {e}"));
        }
        std::fs::write(dir.join(format!("{name}.docx")), zip).unwrap();
    }
}
