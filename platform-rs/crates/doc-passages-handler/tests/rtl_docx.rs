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
/// The verse-number runs of a document part: `(the paragraph is w:bidi, the run's w:rPr children by name, the run's text)`.
fn verse_number_runs(xml: &str) -> Vec<(bool, Vec<String>, String)> {
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let doc = roxmltree::Document::parse(xml).unwrap();
    let is = |n: roxmltree::Node, name: &str| n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(W);
    let mut out = Vec::new();
    for r in doc.descendants().filter(|n| is(*n, "r")) {
        let Some(rpr) = r.children().find(|n| is(*n, "rPr")) else { continue };
        if !rpr.children().any(|k| is(k, "rStyle") && k.attribute((W, "val")) == Some("VerseNumber")) {
            continue;
        }
        let bidi = r.parent().and_then(|p| p.children().find(|n| is(*n, "pPr"))).is_some_and(|ppr| ppr.children().any(|k| is(k, "bidi")));
        let kids = rpr.children().filter(|k| k.is_element()).map(|k| k.tag_name().name().to_string()).collect();
        let text = r.children().filter(|n| is(*n, "t")).filter_map(|n| n.text()).collect::<String>();
        out.push((bidi, kids, text));
    }
    out
}

#[test]
fn a_verse_number_of_a_right_to_left_column_is_itself_right_to_left_and_fenced_and_that_of_a_left_to_right_column_is_unchanged() {
    // Arabic first (its cell is w:bidi), English second; the Arabic verse starts with Latin letters, the shape Word 2013 got wrong
    let latin_start = JobParagraph { runs: vec![Run::Marker("5".into()), Run::Text("Alkitab ".into()), Run::Text(SENTENCE.into())] };
    let rows = [passage("Ref 1", vec![JobParagraph { runs: vec![Run::Text("USFM.".into()), Run::Marker("2".into()), Run::Text("Alkitab ".into()), Run::Text(SENTENCE.into())] }, latin_start])];
    let j = PassagesDocJob { rtl: rtl_layout("arb", &[("arb", false), ("en", false)]), ..job(&rows, &[passage("Ref 2", verse(1))]) };
    let xml = part(&passages_docx(&j).unwrap(), "word/document.xml");
    let runs = verse_number_runs(&xml);
    let (bidi, plain): (Vec<_>, Vec<_>) = runs.iter().partition(|r| r.0);
    assert_eq!(bidi.len(), 2, "the Arabic cell's two numbers: {xml}");
    for (_, kids, text) in &bidi {
        assert_eq!(kids, &["rStyle", "rtl"], "w:rtl right after the style (the superscript is the style's), once: {xml}");
        assert!(text.starts_with('\u{200f}') && text.ends_with('\u{200f}') && text.chars().count() == 3, "{text:?}");
    }
    assert_eq!(bidi.iter().map(|r| r.2.trim_matches('\u{200f}')).collect::<Vec<_>>(), ["2", "5"]);
    assert_eq!(plain.len(), 1, "the English cell's number");
    assert_eq!((plain[0].1.as_slice(), plain[0].2.as_str()), (&["rStyle".to_string()][..], "1"), "left to right: as before, no w:rtl, no mark");
    assert!(!xml.contains("<w:rtl/><w:rtl/>"));
    // a job none of whose columns is right to left writes no w:rtl and no mark on a number
    let ltr = job(&[passage("Ref 1", verse(1))], &[passage("Ref 2", verse(2))]);
    let x = part(&passages_docx(&ltr).unwrap(), "word/document.xml");
    assert!(!x.contains('\u{200f}') && verse_number_runs(&x).iter().all(|r| !r.0 && r.1 == ["rStyle"]), "{x}");
    // an English-first job with an Urdu second column: the number of the right column only
    let en_ur = PassagesDocJob { rtl: rtl_layout("en", &[("en", false), ("ur", false)]), ..job(&[passage("Ref 1", verse(1))], &rows) };
    let runs = verse_number_runs(&part(&passages_docx(&en_ur).unwrap(), "word/document.xml"));
    assert_eq!(runs.iter().filter(|r| r.0 && r.1.contains(&"rtl".to_string())).count(), 2);
    assert!(runs.iter().filter(|r| !r.0).all(|r| !r.1.contains(&"rtl".to_string()) && !r.2.contains('\u{200f}')));
}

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

/// The header names the languages as `اردو (Urdu)/English (English)`: with a right-to-left label language each parenthesised Latin name is fenced (so both parentheses stand
/// on either side of it) and the Arabic piece does not carry the opening parenthesis; with a left-to-right label language the header is the text as it was.
#[test]
fn the_header_fences_the_parenthesised_latin_names_in_a_right_to_left_document_only() {
    const NAMES: &str = "\u{0627}\u{0631}\u{062f}\u{0648} (Urdu)/English (English)";
    for (label, set) in [("ur", true), ("ar", true), ("fa", true), ("en", false)] {
        let j = PassagesDocJob { header_text: NAMES.into(), ..job_with(rtl_layout(label, &[("ur", false), ("en", false)])) };
        let d = passages_document(&j);
        let doc_wordtable::Inline::Text(text, _) = &d.header[1].inlines[0] else { panic!("the header text") };
        assert_eq!(text.contains('\u{200F}'), set, "{label}");
        if set {
            assert_eq!(text, "\u{0627}\u{0631}\u{062f}\u{0648} \u{200F}(Urdu)\u{200F}/English \u{200F}(English)\u{200F}");
        } else {
            assert_eq!(text, NAMES);
        }
    }
}
