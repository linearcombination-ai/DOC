#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The writer over hand-made documents: every part is well-formed XML, the package is a zip whose parts are the ones the content types name, properties come
//! in schema order, a cell without paragraphs and a table without rows are still valid, and what the model cannot say is refused.

use doc_docx::package::read_parts;
use doc_wordtable::*;

fn page() -> Page {
    Page { width: 11906, height: 16838, top: 1080, right: 1080, bottom: 1080, left: 1080, header: 720, footer: 720 }
}

fn doc(rows: Vec<Row>) -> Document {
    Document {
        title: "T & <U>".into(),
        look: Look::PythonDocx { page: page(), fonts: Fonts { body: "Cambria".into(), size_half_points: 22 }, header_size_half_points: 24 },
        label: None,
        char_styles: vec![CharStyle { id: "Ref".into(), italic: false, color: None }, CharStyle { id: "Gone".into(), italic: true, color: Some("C8C8C8".into()) }],
        header: vec![Paragraph { style: Some("Header".into()), inlines: vec![Inline::Text("Passages: A/B".into(), RunProps::default())], ..Paragraph::default() }],
        footer: vec![Paragraph {
            style: Some("Footer".into()),
            tabs: vec![TabStop { kind: TabKind::Center, pos: 4873 }, TabStop { kind: TabKind::Right, pos: 9746 }],
            inlines: vec![Inline::Tab(RunProps::default()), Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: RunProps::default() }],
            ..Paragraph::default()
        }],
        notices: Vec::new(),
        table: Table { grid: vec![4873, 4873], rows, bidi_visual: false },
    }
}

fn cell(paras: Vec<Paragraph>) -> Cell {
    Cell { width: 4873, paragraphs: paras }
}

fn text_para(t: &str) -> Paragraph {
    Paragraph { inlines: vec![Inline::Text(t.into(), RunProps::default())], ..Paragraph::default() }
}

fn part(zip: &[u8], name: &str) -> String {
    let parts = read_parts(zip).unwrap();
    String::from_utf8(parts.into_iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no part {name}")).1).unwrap()
}

#[test]
fn every_part_is_well_formed_and_the_content_types_name_the_parts() {
    let d = doc(vec![Row { cells: vec![cell(vec![text_para("a")]), cell(vec![])], cant_split: true }]);
    let zip = write(&d).unwrap();
    let parts = read_parts(&zip).unwrap();
    let names: Vec<&str> = parts.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["[Content_Types].xml", "_rels/.rels", "docProps/core.xml", "word/document.xml", "word/_rels/document.xml.rels", "word/styles.xml", "word/settings.xml", "word/header1.xml", "word/footer1.xml"]);
    for (n, bytes) in &parts {
        roxmltree::Document::parse(std::str::from_utf8(bytes).unwrap()).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let ct = part(&zip, "[Content_Types].xml");
    for n in ["document", "styles", "settings", "header1", "footer1"] {
        assert!(ct.contains(&format!("/word/{n}.xml")), "{n}");
    }
    // the title is escaped
    assert!(part(&zip, "docProps/core.xml").contains("T &amp; &lt;U&gt;"));
    // the author is the app that made the file: Passages (the only app that writes through this module)
    assert!(part(&zip, "docProps/core.xml").contains("<dc:creator>Passages</dc:creator>"));
    // the relationships the section refers to exist
    let rels = part(&zip, "word/_rels/document.xml.rels");
    let docxml = part(&zip, "word/document.xml");
    for id in ["rIdH1", "rIdF1"] {
        assert!(rels.contains(&format!(r#"Id="{id}""#)) && docxml.contains(&format!(r#"r:id="{id}""#)), "{id}");
    }
}

#[test]
fn a_row_is_cant_split_and_page_break_and_keep_properties_come_in_schema_order() {
    let p = Paragraph { style: Some("Header".into()), keep_next: true, keep_lines: true, page_break_before: true, tabs: vec![TabStop { kind: TabKind::Left, pos: 1 }], inlines: vec![], ..Paragraph::default() };
    let d = doc(vec![Row { cells: vec![cell(vec![p, text_para("x")]), cell(vec![])], cant_split: true }, Row { cells: vec![cell(vec![]), cell(vec![])], cant_split: false }]);
    let x = part(&write(&d).unwrap(), "word/document.xml");
    assert!(x.contains(r#"<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc>"#), "{x}");
    assert!(x.contains(r#"<w:pPr><w:pStyle w:val="Header"/><w:keepNext/><w:keepLines/><w:pageBreakBefore/><w:tabs><w:tab w:val="left" w:pos="1"/></w:tabs></w:pPr>"#), "{x}");
    // the second row has no trPr and its empty cells hold one empty paragraph each
    assert!(x.contains(r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4873" w:type="dxa"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w="4873" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr>"#), "{x}");
}

#[test]
fn a_right_to_left_run_property_is_written_once_after_the_style_and_a_fenced_number_stays_one_run() {
    let rtl = |text: &str| Paragraph { inlines: vec![Inline::Text(text.into(), RunProps { style: Some("Ref".into()), rtl: true, ..RunProps::default() })], ..Paragraph::default() };
    let d = doc(vec![Row { cells: vec![cell(vec![rtl("\u{200f}2\u{200f}"), rtl("\u{200f}\u{0662}\u{200f}")]), cell(vec![])], cant_split: false }]);
    let x = part(&write(&d).unwrap(), "word/document.xml");
    let ascii = "<w:r><w:rPr><w:rStyle w:val=\"Ref\"/><w:rtl/></w:rPr><w:t xml:space=\"preserve\">\u{200f}2\u{200f}</w:t></w:r>";
    assert!(x.contains(ascii), "digits between two marks: one run, no script row, w:rtl once: {x}");
    // Arabic-Indic digits: the script's row already has w:rtl (after rFonts, before w:cs and w:lang); it is not written twice, and the fenced number is one run
    let at = x.find("\u{0662}").unwrap();
    let run = &x[x[..at].rfind("<w:r>").unwrap()..x[at..].find("</w:r>").unwrap() + at];
    assert_eq!(run.matches("<w:rtl/>").count(), 1, "{run}");
    assert!(run.starts_with("<w:r><w:rPr><w:rStyle w:val=\"Ref\"/><w:rFonts") && run.contains("<w:rtl/><w:cs/><w:lang"), "{run}");
    assert_eq!(x.matches(r#"<w:rStyle w:val="Ref"/>"#).count(), 2, "two numbers, two runs: {x}");
}

#[test]
fn run_properties_come_in_schema_order_and_text_is_escaped_and_cleaned() {
    let props = RunProps { style: Some("Ref".into()), italic: true, color: Some("A9A9A9".into()), size_half_points: Some(20), superscript: true, rtl: false };
    let p = Paragraph { inlines: vec![Inline::Text("a & <b>\u{1}\u{8}c\nd".into(), props.clone()), Inline::Tab(props)], ..Paragraph::default() };
    let d = doc(vec![Row { cells: vec![cell(vec![p]), cell(vec![])], cant_split: false }]);
    let x = part(&write(&d).unwrap(), "word/document.xml");
    let rpr = r#"<w:rPr><w:rStyle w:val="Ref"/><w:i/><w:color w:val="A9A9A9"/><w:sz w:val="20"/><w:vertAlign w:val="superscript"/></w:rPr>"#;
    assert!(x.contains(&format!(r#"<w:r>{rpr}<w:t xml:space="preserve">a &amp; &lt;b&gt;c</w:t></w:r><w:r>{rpr}<w:br/></w:r><w:r>{rpr}<w:t xml:space="preserve">d</w:t></w:r><w:r>{rpr}<w:tab/></w:r>"#)), "{x}");
}

#[test]
fn the_table_is_borderless_fixed_layout_with_the_grid_and_the_section_is_the_page() {
    let x = part(&write(&doc(vec![Row { cells: vec![cell(vec![]), cell(vec![])], cant_split: false }])).unwrap(), "word/document.xml");
    assert!(x.contains(r#"<w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0""#), "{x}");
    assert!(!x.contains("tblBorders") && !x.contains("tblStyle"));
    assert!(x.contains(r#"<w:tblGrid><w:gridCol w:w="4873"/><w:gridCol w:w="4873"/></w:tblGrid>"#));
    assert!(x.contains(r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1080" w:right="1080" w:bottom="1080" w:left="1080" w:header="720" w:footer="720" w:gutter="0"/>"#));
    // the body ends with the section, after the table
    assert!(x.contains("</w:tbl><w:sectPr>"));
}

#[test]
fn header_and_footer_parts_carry_the_paragraphs_tabs_and_a_field() {
    let zip = write(&doc(vec![])).unwrap();
    assert!(part(&zip, "word/header1.xml").contains(r#"<w:p><w:pPr><w:pStyle w:val="Header"/></w:pPr><w:r><w:t xml:space="preserve">Passages: A/B</w:t></w:r></w:p>"#));
    let f = part(&zip, "word/footer1.xml");
    assert!(f.contains(r#"<w:tabs><w:tab w:val="center" w:pos="4873"/><w:tab w:val="right" w:pos="9746"/></w:tabs>"#), "{f}");
    assert!(f.contains(r#"<w:fldSimple w:instr="PAGE"><w:r><w:t>1</w:t></w:r></w:fldSimple>"#), "{f}");
}

#[test]
fn a_document_with_no_rows_is_valid_the_table_is_one_empty_paragraph() {
    let x = part(&write(&doc(vec![])).unwrap(), "word/document.xml");
    assert!(x.contains("<w:body><w:p/><w:sectPr>") && !x.contains("<w:tbl>"), "{x}");
    roxmltree::Document::parse(&x).unwrap();
}

#[test]
fn styles_declare_the_defaults_header_footer_and_the_character_styles() {
    let s = part(&write(&doc(vec![])).unwrap(), "word/styles.xml");
    roxmltree::Document::parse(&s).unwrap();
    assert!(s.contains(r#"<w:rFonts w:ascii="Cambria" w:hAnsi="Cambria"/><w:sz w:val="22"/>"#), "{s}");
    assert!(s.contains(r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#));
    assert!(s.contains(r#"w:styleId="Header"><w:name w:val="header"/>"#) && s.contains(r#"<w:rPr><w:sz w:val="24"/></w:rPr>"#));
    assert!(s.contains(r#"w:styleId="Footer"><w:name w:val="footer"/>"#));
    // the Header and Footer styles carry the centre and the right tab stop at half and all of the usable width (A4 here: 11906 - 2 * 1080), once: a paragraph that
    // adds its own stops at other positions would get both sets (the stage 3 footer's defect)
    assert_eq!(s.matches(r#"<w:tab w:val="center" w:pos="4873"/><w:tab w:val="right" w:pos="9746"/>"#).count(), 2, "{s}");
    assert!(!s.contains(r#"w:pos="4680""#) && !s.contains(r#"w:pos="9360""#), "{s}");
    assert!(s.contains(r#"<w:style w:type="character" w:customStyle="1" w:styleId="Ref"><w:name w:val="Ref"/><w:basedOn w:val="DefaultParagraphFont"/></w:style>"#));
    assert!(s.contains(r#"w:styleId="Gone"><w:name w:val="Gone"/><w:basedOn w:val="DefaultParagraphFont"/><w:rPr><w:i/><w:color w:val="C8C8C8"/></w:rPr>"#));
}

#[test]
fn what_the_model_cannot_say_is_refused_not_written() {
    let short = doc(vec![Row { cells: vec![cell(vec![])], cant_split: false }]);
    assert!(matches!(write(&short), Err(WordTableError::Invalid(m)) if m.contains("row 0 has 1 cells")));
    let mut undeclared = doc(vec![Row { cells: vec![cell(vec![Paragraph { inlines: vec![Inline::Text("x".into(), RunProps { style: Some("Nope".into()), ..RunProps::default() })], ..Paragraph::default() }]), cell(vec![])], cant_split: false }]);
    assert!(matches!(write(&undeclared), Err(WordTableError::Invalid(m)) if m.contains("`Nope`")));
    undeclared.table.rows[0].cells[0].paragraphs[0].style = Some("Heading1".into());
    undeclared.table.rows[0].cells[0].paragraphs[0].inlines.clear();
    assert!(matches!(write(&undeclared), Err(WordTableError::Invalid(m)) if m.contains("Heading1")));
}

#[test]
fn the_output_is_deterministic() {
    let d = doc(vec![Row { cells: vec![cell(vec![text_para("a")]), cell(vec![text_para("b")])], cant_split: true }]);
    assert_eq!(write(&d).unwrap(), write(&d).unwrap());
}

// ---------------------------------------------------------------------------------------------------------------------------------------------
// The DOC look: the styles table, the page and the settings DOC's own writer makes.
// ---------------------------------------------------------------------------------------------------------------------------------------------

fn doc_look_doc() -> Document {
    let mut d = doc(vec![Row { cells: vec![cell(vec![text_para("a")]), cell(vec![])], cant_split: false }]);
    d.look = Look::Doc;
    d.footer[0].tabs.clear();
    d
}

#[test]
fn the_doc_look_is_the_styles_table_of_doc_look_with_the_callers_character_styles_appended() {
    let zip = write(&doc_look_doc()).unwrap();
    let s = part(&zip, "word/styles.xml");
    roxmltree::Document::parse(&s).unwrap();
    // exactly what DOC's writer calls, then the caller's character styles
    let doc_styles = doc_look::docx::styles_xml(&doc_look::table::LOOK);
    assert!(s.starts_with(doc_styles.trim_end_matches("</w:styles>")), "the DOC look's table comes first, unchanged");
    assert!(s.contains(r#"<w:rFonts w:ascii="Noto Sans" w:hAnsi="Noto Sans" w:eastAsia="Noto Sans" w:cs="Noto Sans"/><w:sz w:val="24"/><w:szCs w:val="24"/>"#), "{s}");
    assert!(s.contains(r#"<w:spacing w:after="80" w:line="240" w:lineRule="auto"/>"#));
    for id in ["Normal", "Heading1", "Heading2", "Heading3", "VerseNumber", "Header", "Footer"] {
        assert!(s.contains(&format!(r#"w:styleId="{id}""#)), "{id}");
    }
    assert!(s.contains(r#"w:styleId="Gone"><w:name w:val="Gone"/><w:basedOn w:val="DefaultParagraphFont"/><w:rPr><w:i/><w:color w:val="C8C8C8"/></w:rPr>"#));
    assert_eq!(s.matches("</w:styles>").count(), 1);
    // Footer: the centre and the right tab stop DOC's look has, which are half and all of the usable width of its page
    assert!(s.contains(r#"w:styleId="Footer"><w:name w:val="footer"/><w:basedOn w:val="Normal"/><w:pPr><w:tabs><w:tab w:val="center" w:pos="4513"/><w:tab w:val="right" w:pos="9026"/></w:tabs>"#), "{s}");
    assert_eq!(Look::Doc.usable_width(), 9026);
}

#[test]
fn the_doc_look_page_is_a4_with_inch_margins_and_the_package_has_numbering_and_docs_settings() {
    let zip = write(&doc_look_doc()).unwrap();
    let x = part(&zip, "word/document.xml");
    assert!(x.contains(r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#), "{x}");
    let names: Vec<String> = read_parts(&zip).unwrap().into_iter().map(|(n, _)| n).collect();
    assert!(names.contains(&"word/numbering.xml".to_string()), "{names:?}");
    assert!(part(&zip, "[Content_Types].xml").contains("/word/numbering.xml") && part(&zip, "word/_rels/document.xml.rels").contains(r#"Target="numbering.xml""#));
    assert_eq!(part(&zip, "word/numbering.xml"), doc_look::docx::numbering_xml());
    assert!(part(&zip, "word/settings.xml").contains(r#"<w:defaultTabStop w:val="720"/></w:settings>"#) && !part(&zip, "word/settings.xml").contains("compat"));
    for (n, bytes) in read_parts(&zip).unwrap() {
        roxmltree::Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    // the python-docx look has no numbering part
    let py: Vec<String> = read_parts(&write(&doc(vec![])).unwrap()).unwrap().into_iter().map(|(n, _)| n).collect();
    assert!(!py.contains(&"word/numbering.xml".to_string()));
}

#[test]
fn the_doc_look_declares_its_own_character_and_paragraph_styles_to_the_validator() {
    let mut d = doc_look_doc();
    let verse = Paragraph { style: Some("Heading2".into()), inlines: vec![Inline::Text("1".into(), RunProps { style: Some("VerseNumber".into()), ..RunProps::default() })], ..Paragraph::default() };
    d.table.rows[0].cells[0].paragraphs = vec![verse];
    let x = part(&write(&d).unwrap(), "word/document.xml");
    assert!(x.contains(r#"<w:pStyle w:val="Heading2"/>"#) && x.contains(r#"<w:rStyle w:val="VerseNumber"/>"#), "{x}");
    // a paragraph style is not a character style and the other way round; unknown ids are refused
    d.table.rows[0].cells[0].paragraphs[0].style = Some("VerseNumber".into());
    assert!(matches!(write(&d), Err(WordTableError::Invalid(m)) if m.contains("VerseNumber")));
    d.table.rows[0].cells[0].paragraphs[0].style = None;
    d.table.rows[0].cells[0].paragraphs[0].inlines = vec![Inline::Text("1".into(), RunProps { style: Some("Heading2".into()), ..RunProps::default() })];
    assert!(matches!(write(&d), Err(WordTableError::Invalid(m)) if m.contains("Heading2")));
}
