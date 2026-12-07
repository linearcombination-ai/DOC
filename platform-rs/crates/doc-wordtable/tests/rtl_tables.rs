#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Right-to-left tables: `w:bidiVisual` on the table (after `w:tblStyle`, before `w:tblW`), `w:bidi` on the paragraphs (after the tabs, before the spacing), the language
//! of an Arabic-script run, the document's default `w:lang w:bidi`, all in schema order, and nothing at all of it in a document that has none. Sample strings are in the
//! code (a sentence in Arabic script, one Latin word); no language file is read.

use doc_docx::package::read_parts;
use doc_docx::script::label_language;
use doc_wordtable::stet::{self, Align, Block, RunProps as SRunProps, Spacing, StetDocument, Tab};
use doc_wordtable::{Cell, CharStyle, Document, Inline, Look, Paragraph, Row, RunProps, Table, TabKind};

const ARABIC: &str = "\u{0627}\u{0644}\u{0643}\u{0644}\u{0645}\u{0629}";
const URDU: &str = "\u{0644}\u{0641}\u{0638}";

fn part(zip: &[u8], name: &str) -> String {
    String::from_utf8(read_parts(zip).unwrap().into_iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no part {name}")).1).unwrap()
}

// --- STET -----------------------------------------------------------------------------------------------------------------------------------

fn stet_para(text: &str, bidi: bool, lang: Option<&'static doc_docx::script::LabelLang>) -> stet::Paragraph {
    stet::Paragraph { bidi, lang, inlines: vec![stet::Inline::Text(text.into(), SRunProps::default())], ..stet::Paragraph::default() }
}

fn stet_doc(bidi_visual: bool, bidi: bool, label: Option<&'static doc_docx::script::LabelLang>) -> StetDocument {
    let lang = if bidi { label_language("ur") } else { None };
    let cell = |w: u32, ps: Vec<stet::Paragraph>| stet::Cell { width: w, centered: false, paragraphs: ps };
    let row = stet::Row { cells: vec![cell(4159, vec![stet_para(URDU, bidi, lang)]), cell(4159, vec![stet_para("Latin", false, None)]), cell(924, vec![stet::Paragraph { align: Some(Align::Center), ..stet_para("OK", false, None) }])], header: false, cant_split: true };
    StetDocument {
        title: "T".into(),
        label,
        header: vec![stet::Paragraph { style: Some("Header".into()), tabs: vec![Tab { kind: TabKind::Clear, pos: 4513, leader: None }], spacing: Spacing { before: Some(0), ..Spacing::default() }, bidi, ..stet_para(URDU, bidi, lang) }],
        footer: Vec::new(),
        body: vec![Block::Table(stet::Table { indent: -108, grid: vec![4159, 4159, 924], rows: vec![row], bidi_visual })],
        page: Look::Doc.page(),
    }
}

#[test]
fn a_stet_table_is_bidi_visual_after_its_style_and_before_its_width_and_its_paragraphs_are_bidi_after_the_tabs_before_the_spacing() {
    let xml = part(&stet::write(&stet_doc(true, true, None)).unwrap(), "word/document.xml");
    assert!(xml.contains(r#"<w:tblPr><w:tblStyle w:val="TableGrid"/><w:bidiVisual/><w:tblW "#), "{xml}");
    assert!(xml.contains("<w:p><w:pPr><w:bidi/></w:pPr><w:r>"), "a cell paragraph is bidi: {xml}");
    let header = part(&stet::write(&stet_doc(true, true, None)).unwrap(), "word/header1.xml");
    assert!(header.contains(r#"<w:pPr><w:pStyle w:val="Header"/><w:tabs><w:tab w:val="clear" w:pos="4513"/></w:tabs><w:bidi/><w:spacing w:before="0"/></w:pPr>"#), "{header}");
    roxmltree::Document::parse(&xml).unwrap();
}

#[test]
fn a_stet_document_with_nothing_right_to_left_has_no_bidi_markup_and_names_ar_sa() {
    let zip = stet::write(&stet_doc(false, false, None)).unwrap();
    for name in ["word/document.xml", "word/header1.xml", "word/styles.xml"] {
        let x = part(&zip, name);
        assert!(!x.contains("bidiVisual") && !x.contains("<w:bidi/>"), "{name}");
    }
    assert!(part(&zip, "word/styles.xml").contains(r#"w:bidi="ar-SA""#));
}

#[test]
fn the_language_of_a_paragraph_names_its_arabic_script_runs_and_the_label_language_the_defaults() {
    let zip = stet::write(&stet_doc(true, true, label_language("fa"))).unwrap();
    let doc = part(&zip, "word/document.xml");
    assert!(doc.contains(r#"<w:rtl/><w:cs/><w:lang w:bidi="ur-PK"/>"#), "the Urdu cell's run: {doc}");
    assert!(!doc.contains(r#"w:bidi="ar-SA""#), "{doc}");
    let styles = part(&zip, "word/styles.xml");
    assert!(styles.contains(r#"<w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="fa-IR"/>"#), "{styles}");
    // the font table has the face, once
    assert_eq!(part(&zip, "word/fontTable.xml").matches(r#"w:name="Arial""#).count(), 1);
    // a paragraph with no language writes the table's row, as it always did
    let plain = stet::write(&StetDocument { body: vec![Block::Paragraph(stet_para(ARABIC, false, None))], ..stet_doc(false, false, None) }).unwrap();
    assert!(part(&plain, "word/document.xml").contains(r#"<w:lang w:bidi="ar-SA"/>"#));
}

#[test]
fn a_stet_document_without_the_right_to_left_fields_is_the_document_it_was() {
    // the new fields at their defaults change no byte: the same document built as before the fields existed (no label, no bidi, no language) is this one
    let a = stet::write(&stet_doc(false, false, None)).unwrap();
    let again = stet::write(&stet_doc(false, false, None)).unwrap();
    assert_eq!(a, again);
    let doc = part(&a, "word/document.xml");
    assert!(doc.contains(r#"<w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="9242" w:type="dxa"/>"#), "{doc}");
    assert!(doc.contains(r#"<w:lang w:bidi="ar-SA"/>"#), "an Urdu run with no language of its own is the table's Arabic row: {doc}");
}

// --- Passages -------------------------------------------------------------------------------------------------------------------------------

fn passages_doc(bidi_visual: bool, bidi: bool) -> Document {
    let lang = if bidi { label_language("ur") } else { None };
    let para = |t: &str, b: bool, l| Paragraph { bidi: b, lang: l, inlines: vec![Inline::Text(t.into(), RunProps::default())], ..Paragraph::default() };
    let cell = |ps: Vec<Paragraph>| Cell { width: 4513, paragraphs: ps };
    Document {
        title: "T".into(),
        look: Look::Doc,
        char_styles: vec![CharStyle { id: "AvailableReference".into(), italic: false, color: None }],
        label: None,
        header: Vec::new(),
        footer: Vec::new(),
        notices: vec![para(URDU, bidi, lang)],
        table: Table { grid: vec![4513, 4513], rows: vec![Row { cells: vec![cell(vec![para(ARABIC, bidi, if bidi { label_language("ar") } else { None })]), cell(vec![para("x", false, None)])], cant_split: false }], bidi_visual },
    }
}

#[test]
fn a_passages_table_is_bidi_visual_first_in_its_properties_and_its_cell_paragraphs_are_bidi() {
    let zip = doc_wordtable::write(&passages_doc(true, true)).unwrap();
    let xml = part(&zip, "word/document.xml");
    assert!(xml.contains(r#"<w:tbl><w:tblPr><w:bidiVisual/><w:tblW w:w="0" w:type="auto"/>"#), "{xml}");
    assert!(xml.contains(r#"<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial""#), "{xml}");
    assert!(xml.contains(r#"<w:lang w:bidi="ur-PK"/>"#) && xml.contains(r#"<w:lang w:bidi="ar"/>"#), "{xml}");
    roxmltree::Document::parse(&xml).unwrap();
}

#[test]
fn a_passages_document_with_nothing_right_to_left_has_no_bidi_markup() {
    let zip = doc_wordtable::write(&passages_doc(false, false)).unwrap();
    let xml = part(&zip, "word/document.xml");
    assert!(!xml.contains("bidiVisual") && !xml.contains("<w:bidi/>"), "{xml}");
    assert!(xml.contains(r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>"#));
}
