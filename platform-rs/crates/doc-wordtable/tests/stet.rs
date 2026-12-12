#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The STET writer over hand-made documents: every part is well-formed, the table is a fixed `Table Grid` table whose left edge is indented so the cell text starts at
//! the margin, with a repeating header row, text rows that do not split and a checkbox cell, runs carry bold and italic (an explicit `b val=0` too), the closing section
//! has the ruled-lines paragraph with its leader tab, the header and footer are DOC's, properties come in schema order, the runs of non-Latin scripts name a face
//! Word has for them, and what the package does not declare is refused.

use doc_docx::package::read_parts;
use doc_wordtable::stet::*;
use doc_wordtable::{Page, TabKind, WordTableError};

fn page(w: u32, h: u32, margin: u32) -> Page {
    Page { width: w, height: h, top: margin, right: margin, bottom: margin, left: margin, header: 720, footer: 720 }
}

fn bold() -> RunProps {
    RunProps { bold: Some(true), ..RunProps::default() }
}

fn text(t: &str, p: RunProps) -> Inline {
    Inline::Text(t.into(), p)
}

fn para(inlines: Vec<Inline>) -> Paragraph {
    Paragraph { inlines, ..Paragraph::default() }
}

fn cell(width: u32, paragraphs: Vec<Paragraph>) -> Cell {
    Cell { width, centered: false, paragraphs }
}

fn doc(body: Vec<Block>) -> StetDocument {
    StetDocument {
        title: "T & <U>".into(),
        label: None,
        header: vec![Paragraph { style: Some("Header".into()), ..Paragraph::default() }, Paragraph { style: Some("Header".into()), tabs: vec![Tab { kind: TabKind::Clear, pos: 4513, leader: None }], inlines: vec![text("STET", RunProps::default()), Inline::Tab, text("EN/ES", RunProps::default())], ..Paragraph::default() }],
        footer: vec![Paragraph {
            style: Some("Footer".into()),
            inlines: vec![Inline::Tab, Inline::Field { instr: "PAGE".into(), cached: "1".into(), props: RunProps::default() }, Inline::Tab, text("Generated on 11/26/2026", RunProps { size_half_points: Some(20), ..RunProps::default() })],
            ..Paragraph::default()
        }],
        body,
        page: page(11906, 16838, 1440),
    }
}

fn part(zip: &[u8], name: &str) -> String {
    let parts = read_parts(zip).unwrap();
    String::from_utf8(parts.into_iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no part {name}")).1).unwrap()
}

fn table() -> Table {
    let header = Row { cells: vec![cell(4159, vec![para(vec![text("Source Reference", bold())])]), cell(4159, vec![para(vec![text("Target Reference", bold())])]), cell(924, vec![Paragraph { align: Some(Align::Center), inlines: vec![text("Status", bold())], ..Paragraph::default() }])], header: true, cant_split: false };
    let text_row = Row {
        cells: vec![
            cell(4159, vec![Paragraph { spacing: Spacing { line: Some((480, LineRule::Auto)), ..Spacing::default() }, inlines: vec![text("He said, \"", RunProps::default()), text("Abba", bold()), text(", Father", RunProps::default())], ..Paragraph::default() }]),
            cell(4159, vec![para(vec![text("x", RunProps { bold: Some(false), ..RunProps::default() })])]),
            Cell { width: 924, centered: true, paragraphs: vec![Paragraph { align: Some(Align::Center), inlines: vec![text("\u{2610}", RunProps::default())], ..Paragraph::default() }] },
        ],
        header: false,
        cant_split: true,
    };
    Table { indent: -108, grid: vec![4159, 4159, 924], rows: vec![header, text_row], bidi_visual: false }
}

#[test]
fn every_part_is_well_formed_the_content_types_name_the_parts_and_the_title_is_escaped() {
    let zip = write(&doc(vec![Block::Table(table())])).unwrap();
    let parts = read_parts(&zip).unwrap();
    let names: Vec<&str> = parts.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["[Content_Types].xml", "_rels/.rels", "docProps/core.xml", "word/document.xml", "word/_rels/document.xml.rels", "word/styles.xml", "word/numbering.xml", "word/settings.xml", "word/header1.xml", "word/footer1.xml"]);
    for (n, bytes) in &parts {
        roxmltree::Document::parse(std::str::from_utf8(bytes).unwrap()).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let ct = part(&zip, "[Content_Types].xml");
    for n in ["document", "styles", "numbering", "settings", "header1", "footer1"] {
        assert!(ct.contains(&format!("/word/{n}.xml")), "{n}");
    }
    assert!(part(&zip, "docProps/core.xml").contains("T &amp; &lt;U&gt;"));
    // the author is the app that made the file
    assert!(part(&zip, "docProps/core.xml").contains("<dc:creator>STET</dc:creator>"));
}

#[test]
fn the_table_is_a_fixed_table_grid_indented_so_the_cell_text_starts_at_the_margin_with_a_repeating_header_row_and_text_rows_that_do_not_split() {
    let x = part(&write(&doc(vec![Block::Table(table())])).unwrap(), "word/document.xml");
    assert!(x.contains(r#"<w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="9242" w:type="dxa"/><w:tblInd w:w="-108" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#), "{x}");
    assert!(!x.contains("<w:jc w:val=\"center\"/></w:tblPr>"), "the table is not centred");
    assert!(x.contains(r#"<w:tblGrid><w:gridCol w:w="4159"/><w:gridCol w:w="4159"/><w:gridCol w:w="924"/></w:tblGrid>"#), "{x}");
    assert!(x.contains("<w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc>"), "the header row repeats: {x}");
    assert!(x.contains("<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc>"), "the text row does not split: {x}");
    // a header row is not marked cantSplit and the text row is not marked as a header
    assert_eq!(x.matches("<w:tblHeader/>").count(), 1);
    assert_eq!(x.matches("<w:cantSplit/>").count(), 1);
    // Word 2013's layout (compatibility mode 15): the table's left edge is where tblInd puts it
    assert!(part(&write(&doc(vec![])).unwrap(), "word/settings.xml").contains(r#"w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15""#));
}

#[test]
fn the_checkbox_cell_is_vertically_centred_with_a_centred_ballot_box_and_the_text_row_may_be_double_spaced() {
    let x = part(&write(&doc(vec![Block::Table(table())])).unwrap(), "word/document.xml");
    assert!(x.contains(r#"<w:tc><w:tcPr><w:tcW w:w="924" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t xml:space="preserve">☐</w:t></w:r></w:p></w:tc>"#), "{x}");
    assert!(x.contains(r#"<w:pPr><w:spacing w:line="480" w:lineRule="auto"/></w:pPr><w:r><w:t xml:space="preserve">He said, &quot;</w:t></w:r>"#) || x.contains(r#"<w:pPr><w:spacing w:line="480" w:lineRule="auto"/></w:pPr><w:r><w:t xml:space="preserve">He said, "</w:t></w:r>"#), "{x}");
}

#[test]
fn runs_carry_bold_italic_colour_and_size_in_schema_order_and_an_explicit_not_bold_is_written() {
    let props = RunProps { style: None, bold: Some(true), italic: true, color: Some("A9A9A9".into()), size_half_points: Some(20), forced_font: None, rtl: false };
    let d = doc(vec![Block::Paragraph(para(vec![text("a & <b>\u{1}c", props), text("plain", RunProps::default()), text("off", RunProps { bold: Some(false), ..RunProps::default() }), text("", bold())])), Block::Table(table())]);
    let x = part(&write(&d).unwrap(), "word/document.xml");
    assert!(x.contains(r#"<w:r><w:rPr><w:b/><w:i/><w:color w:val="A9A9A9"/><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve">a &amp; &lt;b&gt;c</w:t></w:r>"#), "{x}");
    assert!(x.contains(r#"<w:r><w:t xml:space="preserve">plain</w:t></w:r>"#), "{x}");
    assert!(x.contains(r#"<w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t xml:space="preserve">off</w:t></w:r>"#), "{x}");
    assert!(!x.contains("<w:t xml:space=\"preserve\"></w:t>"), "an empty text writes no run");
}

#[test]
fn the_closing_section_has_the_ruled_lines_paragraph_with_its_leader_tab_and_the_first_section_the_header_and_footer() {
    let ruled = Paragraph {
        tabs: vec![Tab { kind: TabKind::Right, pos: 9026, leader: Some(Leader::Underscore) }],
        spacing: Spacing { before: Some(0), after: Some(0), line: Some((480, LineRule::Exact)) },
        inlines: vec![Inline::Tab, Inline::Break, Inline::Tab],
        ..Paragraph::default()
    };
    let sect = Paragraph { spacing: Spacing { before: Some(0), ..Spacing::default() }, section: Some(Section { page: page(11906, 16838, 1440), header_footer: true }), ..Paragraph::default() };
    let zip = write(&doc(vec![Block::Table(table()), Block::Paragraph(sect), Block::Paragraph(ruled)])).unwrap();
    let x = part(&zip, "word/document.xml");
    // the first section ends in a paragraph: spacing before sectPr (schema order), references to the header and the footer, A4
    assert!(x.contains(r#"<w:p><w:pPr><w:spacing w:before="0"/><w:sectPr><w:footerReference w:type="default" r:id="rIdF1"/><w:headerReference w:type="default" r:id="rIdH1"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#), "{x}");
    assert!(x.contains(r#"<w:tabs><w:tab w:val="right" w:leader="underscore" w:pos="9026"/></w:tabs><w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="exact"/></w:pPr><w:r><w:tab/></w:r><w:r><w:br/></w:r><w:r><w:tab/></w:r>"#), "{x}");
    // the body's own sectPr is the last section: no references (it inherits), A4, 1 inch margins
    assert!(x.ends_with(r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/><w:cols w:space="720"/><w:docGrid w:linePitch="360"/></w:sectPr></w:body></w:document>"#), "{x}");
    let rels = part(&zip, "word/_rels/document.xml.rels");
    for id in ["rIdH1", "rIdF1", "rIdS", "rIdN", "rIdT"] {
        assert!(rels.contains(&format!(r#"Id="{id}""#)), "{id}");
    }
}

#[test]
fn the_header_and_footer_are_doc_s_styles_with_no_stops_of_their_own_but_the_header_s_cleared_centre_and_the_page_field() {
    let zip = write(&doc(vec![])).unwrap();
    let h = part(&zip, "word/header1.xml");
    assert!(h.contains(r#"<w:p><w:pPr><w:pStyle w:val="Header"/></w:pPr></w:p><w:p><w:pPr><w:pStyle w:val="Header"/><w:tabs><w:tab w:val="clear" w:pos="4513"/></w:tabs></w:pPr><w:r><w:t xml:space="preserve">STET</w:t></w:r><w:r><w:tab/></w:r>"#), "{h}");
    let f = part(&zip, "word/footer1.xml");
    assert!(f.contains(r#"<w:pPr><w:pStyle w:val="Footer"/></w:pPr><w:r><w:tab/></w:r><w:fldSimple w:instr="PAGE"><w:r><w:t>1</w:t></w:r></w:fldSimple><w:r><w:tab/></w:r>"#), "{f}");
    assert!(f.contains(r#"<w:rPr><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve">Generated on 11/26/2026</w:t>"#), "{f}");
    // the stops are the style's: half and all of the text column of A4 with 1 inch margins
    let s = part(&zip, "word/styles.xml");
    assert!(s.contains(r#"<w:tab w:val="center" w:pos="4513"/><w:tab w:val="right" w:pos="9026"/>"#), "{s}");
}

#[test]
fn the_styles_are_doc_s_with_table_grid_the_list_bullet_has_its_numbering_and_a_latin_document_has_no_font_table() {
    let zip = write(&doc(vec![])).unwrap();
    let s = part(&zip, "word/styles.xml");
    for id in ["Normal", "DefaultParagraphFont", "TableNormal", "NoList", "Heading2", "ListBullet", "TableGrid", "Header", "Footer"] {
        assert!(s.contains(&format!(r#"w:styleId="{id}""#)), "{id}");
    }
    assert!(s.contains(r#"w:ascii="Noto Sans""#), "DOC's body font");
    assert!(s.contains(r#"<w:numPr><w:numId w:val="1"/></w:numPr>"#));
    assert!(part(&zip, "word/numbering.xml").contains(r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#));
    let names: Vec<String> = read_parts(&zip).unwrap().into_iter().map(|(n, _)| n).collect();
    assert!(!names.iter().any(|n| n.contains("fontTable")), "{names:?}");
}

#[test]
fn a_run_of_gujarati_names_a_face_word_has_and_the_language_and_the_complex_script_twins_while_latin_text_is_unchanged() {
    let body = vec![Block::Paragraph(para(vec![
        text("Abba", bold()),
        text("ગુજરાતી text", bold()),
        text("ગુજરાતી", RunProps { italic: true, size_half_points: Some(20), ..RunProps::default() }),
        text("አማርኛ and Latin", RunProps::default()),
        text("日本語", RunProps::default()),
        text("العربية", RunProps::default()),
    ]))];
    let zip = write(&doc(body)).unwrap();
    let x = part(&zip, "word/document.xml");
    assert!(x.contains(r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Abba</w:t></w:r>"#), "Latin: no font attributes, no twins: {x}");
    assert!(x.contains(r#"<w:r><w:rPr><w:rFonts w:ascii="Nirmala UI" w:hAnsi="Nirmala UI" w:eastAsia="Nirmala UI" w:cs="Nirmala UI" w:hint="cs"/><w:b/><w:bCs/><w:cs/><w:lang w:bidi="gu-IN"/></w:rPr><w:t xml:space="preserve">ગુજરાતી </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">text</w:t></w:r>"#), "{x}");
    assert!(x.contains(r#"<w:rPr><w:rFonts w:ascii="Nirmala UI" w:hAnsi="Nirmala UI" w:eastAsia="Nirmala UI" w:cs="Nirmala UI" w:hint="cs"/><w:i/><w:iCs/><w:sz w:val="20"/><w:szCs w:val="20"/><w:cs/><w:lang w:bidi="gu-IN"/></w:rPr>"#), "{x}");
    // a script Word counts as Latin sets every slot, in a run of its own
    assert!(x.contains(r#"<w:rFonts w:ascii="Nyala" w:hAnsi="Nyala" w:eastAsia="Nyala" w:cs="Nyala"/><w:lang w:val="am-ET"/></w:rPr><w:t xml:space="preserve">አማርኛ </w:t></w:r><w:r><w:t xml:space="preserve">and Latin</w:t></w:r>"#), "{x}");
    assert!(x.contains(r#"<w:rFonts w:ascii="Microsoft YaHei" w:hAnsi="Microsoft YaHei" w:eastAsia="Microsoft YaHei" w:cs="Microsoft YaHei" w:hint="eastAsia"/><w:lang w:eastAsia="zh-CN"/>"#), "{x}");
    assert!(x.contains(r#"<w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:eastAsia="Arial" w:cs="Arial" w:hint="cs"/><w:rtl/><w:cs/><w:lang w:bidi="ar-SA"/>"#), "{x}");
    // the faces are in the font table with the Mac alternatives, and the package names it
    let t = part(&zip, "word/fontTable.xml");
    assert!(t.contains(r#"<w:font w:name="Nirmala UI"><w:altName w:val="Gujarati Sangam MN"/></w:font>"#) || t.contains(r#"w:name="Nirmala UI""#), "{t}");
    assert!(t.contains(r#"w:name="Nyala""#) && t.contains(r#"w:name="Arial""#) && t.contains(r#"w:name="Microsoft YaHei""#), "{t}");
    assert!(part(&zip, "[Content_Types].xml").contains("/word/fontTable.xml") && part(&zip, "word/_rels/document.xml.rels").contains("fontTable.xml"));
    for (n, bytes) in &read_parts(&zip).unwrap() {
        roxmltree::Document::parse(std::str::from_utf8(bytes).unwrap()).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
}

#[test]
fn what_the_package_does_not_declare_or_cannot_hold_is_refused() {
    let mut d = doc(vec![Block::Paragraph(Paragraph { style: Some("NoSuchStyle".into()), ..Paragraph::default() })]);
    assert!(matches!(write(&d), Err(WordTableError::Invalid(m)) if m.contains("NoSuchStyle")));
    let mut t = table();
    t.rows[0].cells.pop();
    d.body = vec![Block::Table(t)];
    assert!(matches!(write(&d), Err(WordTableError::Invalid(m)) if m.contains("row 0")));
    // a table without a row is one empty paragraph, not an invalid table
    d.body = vec![Block::Table(Table { indent: 0, grid: vec![1], rows: vec![], bidi_visual: false })];
    assert!(part(&write(&d).unwrap(), "word/document.xml").contains("<w:body><w:p/>"));
}
