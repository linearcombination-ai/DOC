#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The quiet line under the reference of a passage with no text, in the Word document: 9 pt, grey, italic (upright and right to left in an Arabic, Persian or Urdu label set); a
//! document with text in every cell is byte for byte the document it was.

mod support;

use doc_passages::{PassagesDocJob, RtlLayout};
use doc_passages_handler::docx::{passages_document, passages_docx, rtl_layout};
use doc_wordtable::Inline;
use support::*;

const LINE: &str = "No text is available for this passage.";
const LINE_AR: &str = "\u{0644}\u{0627} \u{064a}\u{062a}\u{0648}\u{0641}\u{0631} \u{0646}\u{0635} \u{0644}\u{0647}\u{0630}\u{0627} \u{0627}\u{0644}\u{0645}\u{0642}\u{0637}\u{0639}.";

fn with_line(mut j: PassagesDocJob, col: usize, text: &str) -> PassagesDocJob {
    j.rows[0].cells[col].as_mut().unwrap().no_text_note = Some(text.into());
    j.rows[0].cells[col].as_mut().unwrap().paragraphs.clear();
    j
}

fn base() -> PassagesDocJob {
    job(&[passage("Ref 1", verse(1))], &[passage("Ref 2", verse(2))])
}

#[test]
fn the_line_is_a_quiet_italic_paragraph_after_the_reference_and_nothing_else_changes() {
    let j = with_line(base(), 0, LINE);
    let d = passages_document(&j);
    let cell = &d.table.rows[0].cells[0];
    // the leading empty paragraph, the reference line, the line
    assert_eq!(cell.paragraphs.len(), 3);
    let Inline::Text(t, props) = &cell.paragraphs[2].inlines[0] else { panic!("not text") };
    assert_eq!(t, LINE);
    assert!(props.italic && props.color.as_deref() == Some(doc_wordtable::BRIDGE_NOTE_COLOR) && props.size_half_points == Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS), "{props:?}");
    assert!(!cell.paragraphs[2].bidi);
    // kept with the reference line above it (keepNext on all but the last)
    assert!(cell.paragraphs[1].keep_next && cell.paragraphs[2].keep_lines && !cell.paragraphs[2].keep_next);
    // the other column is the cell it was
    assert_eq!(d.table.rows[0].cells[1], passages_document(&base()).table.rows[0].cells[1]);
    let xml = part(&passages_docx(&j).unwrap(), "word/document.xml");
    assert!(xml.contains(LINE) && xml.contains(r#"<w:i/>"#) && xml.contains(r#"<w:sz w:val="18"/>"#), "{xml}");
    roxmltree::Document::parse(&xml).unwrap();
}

#[test]
fn a_document_with_text_in_every_cell_is_the_document_it_was() {
    let none = passages_docx(&base()).unwrap();
    let mut explicit = base();
    for c in explicit.rows[0].cells.iter_mut().flatten() {
        c.no_text_note = None;
    }
    assert_eq!(passages_docx(&explicit).unwrap(), none);
    assert!(!part(&none, "word/document.xml").contains(LINE));
}

#[test]
fn in_an_arabic_label_set_the_line_is_upright_and_right_to_left() {
    // the first column's label set is Arabic: its words (the line) are right to left and upright, whatever the second column is
    let mut j = with_line(base(), 0, LINE_AR);
    j.rtl = rtl_layout("arb", &[("arb", false), ("en", false)]);
    let d = passages_document(&j);
    let p = &d.table.rows[0].cells[0].paragraphs[2];
    let Inline::Text(t, props) = &p.inlines[0] else { panic!("not text") };
    assert_eq!(t, LINE_AR);
    assert!(p.bidi && p.lang.is_some_and(|l| l.code == "ar"), "right to left, Arabic");
    assert!(!props.italic, "upright: Arabic script has no italic");
    assert!(props.color.is_some() && props.size_half_points == Some(doc_wordtable::BRIDGE_NOTE_HALF_POINTS));
    let xml = part(&passages_docx(&j).unwrap(), "word/document.xml");
    roxmltree::Document::parse(&xml).unwrap();
    // an English line in a right-to-left column (a language the catalog says reads right to left, English words) keeps the column's direction and stays italic
    let mut e = with_line(base(), 0, LINE);
    e.rtl = rtl_layout("en", &[("qxr", true), ("en", false)]);
    let p = &passages_document(&e).table.rows[0].cells[0].paragraphs[2];
    let Inline::Text(_, props) = &p.inlines[0] else { panic!("not text") };
    assert!(p.bidi && props.italic);
    // a left-to-right job has no right-to-left default
    assert_eq!(RtlLayout::default(), base().rtl);
}
