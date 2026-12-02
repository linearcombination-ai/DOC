#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Each thing the reader reports, and each way it refuses a file, on a small synthetic Word file: the structure python-docx drops silently must be a finding.

use std::io::Write;

use doc_wordread::{marked_blocks, read_rg, read_stet, Column4, Finding, ReadError, Severity};

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

fn docx(body: &str, styles: Option<&str>) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("[Content_Types].xml", o).unwrap();
        z.write_all(br#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#).unwrap();
        z.start_file("_rels/.rels", o).unwrap();
        z.write_all(br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).unwrap();
        z.start_file("word/document.xml", o).unwrap();
        z.write_all(format!(r#"<?xml version="1.0"?><w:document {NS}><w:body>{body}</w:body></w:document>"#).as_bytes()).unwrap();
        if let Some(st) = styles {
            z.start_file("word/_rels/document.xml.rels", o).unwrap();
            z.write_all(br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#).unwrap();
            z.start_file("word/styles.xml", o).unwrap();
            z.write_all(format!(r#"<?xml version="1.0"?><w:styles {NS}>{st}</w:styles>"#).as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

const STYLES: &str = r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/></w:style>
<w:style w:type="paragraph" w:styleId="Odd"><w:name w:val="STET Definition Bullet"/></w:style>
<w:style w:type="character" w:styleId="Chr"><w:name w:val="Some Character"/></w:style>"#;

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t>{}</w:t></w:r></w:p>", esc(text))
}
fn ps(style: &str, text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}
fn tc(inner: &str) -> String {
    format!("<w:tc>{inner}</w:tc>")
}
fn tr(cells: &[String]) -> String {
    format!("<w:tr>{}</w:tr>", cells.concat())
}
fn tbl(rows: &[String]) -> String {
    format!("<w:tbl>{}</w:tbl>", rows.concat())
}
fn row3(w: &str, d: &str, v: &str) -> String {
    tr(&[tc(&p(w)), tc(&p(d)), tc(&p(v))])
}
fn has(f: &[Finding], code: &str) -> bool {
    f.iter().any(|x| x.code == code)
}
fn stet(body: &str) -> doc_wordread::Read<doc_wordread::SourceTable> {
    read_stet(&docx(body, Some(STYLES))).unwrap()
}

// ---- how text is read (python-docx 1.2.0) ----

#[test]
fn text_is_the_direct_runs_and_hyperlinks_with_tabs_breaks_and_hyphens() {
    let para = r#"<w:p><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c</w:t><w:br w:type="page"/><w:cr/><w:noBreakHyphen/><w:ptab/></w:r><w:hyperlink><w:r><w:t>link</w:t></w:r></w:hyperlink></w:p>"#;
    let r = stet(&tbl(&[tr(&[tc(para), tc(&p("d")), tc(&p("v"))])]));
    assert_eq!(r.value.tables[0].rows[0].cells[0], "a\tb\nc\n-\tlink");
}

#[test]
fn a_cell_is_its_paragraphs_joined_by_a_newline_and_a_span_repeats_the_cell() {
    let spanned = r#"<w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>x</w:t></w:r></w:p><w:p><w:r><w:t>y</w:t></w:r></w:p></w:tc>"#;
    let r = stet(&tbl(&[format!("<w:tr>{spanned}{}</w:tr>", tc(&p("v")))]));
    let row = &r.value.tables[0].rows[0];
    assert_eq!(row.cells, vec!["x\ny", "x\ny", "v"]);
    assert!(has(&r.findings, "merged_cells"));
}

#[test]
fn a_vertical_merge_takes_the_text_of_the_cell_above() {
    let first = tr(&[tc(&p("w1")), r#"<w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p><w:r><w:t>shared</w:t></w:r></w:p></w:tc>"#.to_string(), tc(&p("v1"))]);
    let second = tr(&[tc(&p("w2")), r#"<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc>"#.to_string(), tc(&p("v2"))]);
    let r = stet(&tbl(&[first, second]));
    assert_eq!(r.value.tables[0].rows[1].cells, vec!["w2", "shared", "v2"]);
    assert!(has(&r.findings, "merged_cells"));
}

#[test]
fn the_style_name_of_a_paragraph_is_the_user_interface_name_and_a_missing_style_is_the_default() {
    let body = tbl(&[tr(&[tc(&p("w")), tc(&format!("{}{}{}{}", ps("Heading1", "h"), ps("ListParagraph", "l"), p("n"), ps("Nope", "m"))), tc(&p("v"))])]);
    let r = stet(&body);
    let styles: Vec<Option<&str>> = r.value.tables[0].rows[0].definition.iter().map(|x| x.style.as_deref()).collect();
    assert_eq!(styles, vec![Some("Heading 1"), Some("List Paragraph"), Some("Normal"), Some("Normal")]);
    assert!(has(&r.findings, "style_id_not_found"), "a style id the styles part lacks is said");
}

// ---- findings of the STET shape ----

#[test]
fn no_table_is_a_finding() {
    assert!(has(&stet(&p("nothing here")).findings, "no_table"));
}

#[test]
fn several_tables_are_read_in_order_and_said() {
    let r = stet(&format!("{}{}", tbl(&[row3("a", "b", "c")]), tbl(&[row3("d", "e", "f")])));
    assert_eq!(r.value.tables.len(), 2);
    assert!(has(&r.findings, "several_tables"));
}

#[test]
fn a_row_with_other_than_three_or_four_cells_is_a_finding() {
    let r = stet(&tbl(&[tr(&[tc(&p("only")), tc(&p("two"))]), row3("a", "b", "c")]));
    let f: Vec<_> = r.findings.iter().filter(|x| x.code == "row_cell_count").collect();
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].location.as_deref(), Some("table 1, row 1"));
}

#[test]
fn text_outside_the_table_a_nested_table_and_a_content_control_are_findings() {
    let nested = tc(&format!("{}{}", p("w"), tbl(&[row3("n", "n", "n")])));
    let sdt = tc(&format!("<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>", p("hidden")));
    let r = stet(&format!("{}{}", tbl(&[tr(&[nested, sdt, tc(&p("v"))])]), p("a stray note")));
    assert!(has(&r.findings, "nested_table_not_read"));
    assert!(has(&r.findings, "cell_content_control_not_read"));
    assert!(has(&r.findings, "body_text_outside_table"));
    assert_eq!(r.value.tables[0].rows[0].cells[0], "w", "the nested table's text is not the cell's, as in python-docx");
}

#[test]
fn an_empty_paragraph_after_the_table_is_not_a_finding() {
    let r = stet(&format!("{}<w:p/>", tbl(&[row3("a", "b", "c")])));
    assert!(!has(&r.findings, "body_text_outside_table"));
}

#[test]
fn an_unexpected_body_element_is_a_finding() {
    let r = stet(&format!("{}<w:altChunk/>", tbl(&[row3("a", "b", "c")])));
    assert!(has(&r.findings, "body_element_not_read"));
}

#[test]
fn text_inside_tracked_insertions_and_smart_tags_is_not_read_and_is_said() {
    let para = r#"<w:p><w:r><w:t>seen</w:t></w:r><w:ins><w:r><w:t>lost</w:t></w:r></w:ins><w:smartTag><w:r><w:t>lost too</w:t></w:r></w:smartTag></w:p>"#;
    let r = stet(&tbl(&[tr(&[tc(para), tc(&p("d")), tc(&p("v"))])]));
    assert_eq!(r.value.tables[0].rows[0].cells[0], "seen");
    let f = r.findings.iter().find(|x| x.code == "text_outside_runs").unwrap();
    assert!(f.message.contains("2 piece(s)") && f.message.contains("ins") && f.message.contains("smartTag"), "{}", f.message);
}

#[test]
fn a_break_type_python_docx_refuses_is_a_finding() {
    let para = r#"<w:p><w:r><w:t>a</w:t><w:br w:type="sideways"/></w:r></w:p>"#;
    assert!(has(&stet(&tbl(&[tr(&[tc(para), tc(&p("d")), tc(&p("v"))])])).findings, "unknown_break_type"));
}

#[test]
fn styles_are_reported_when_the_part_or_the_default_is_missing_and_when_a_style_is_not_a_bullet() {
    let body = tbl(&[tr(&[tc(&p("w")), tc(&ps("Odd", "d")), tc(&p("v"))])]);
    let ok = stet(&body);
    let f = ok.findings.iter().find(|x| x.code == "definition_style_read_as_plain").unwrap();
    assert!(f.message.contains("STET Definition Bullet"));
    let none = read_stet(&docx(&body, None)).unwrap();
    assert!(has(&none.findings, "no_styles_part"));
    assert_eq!(none.value.tables[0].rows[0].definition[0].style, None);
    let no_default = read_stet(&docx(&body, Some(r#"<w:style w:type="paragraph" w:styleId="Odd"><w:name w:val="Odd"/></w:style>"#))).unwrap();
    let no_default_plain = read_stet(&docx(&tbl(&[tr(&[tc(&p("w")), tc(&p("d")), tc(&p("v"))])]), Some(r#"<w:style w:type="paragraph" w:styleId="Odd"><w:name w:val="Odd"/></w:style>"#))).unwrap();
    assert_eq!(no_default.value.tables[0].rows[0].definition[0].style.as_deref(), Some("Odd"));
    assert!(has(&no_default_plain.findings, "no_default_paragraph_style"));
}

// ---- the fourth cell ----

fn row4(col3: &str, col4: &str) -> String {
    tr(&[tc(&p("word")), tc(&p("def")), tc(&p(col3)), tc(&p(col4))])
}

#[test]
fn the_fourth_cell_is_a_bold_list_or_marked_up_blocks_or_absent_per_row() {
    let marked = "<r>Matyu 8:13</r><v>text with <b>bold</b> words</v>";
    let r = stet(&tbl(&[row4("Matyu 1:1", "kamap pikinini, kisim yumi"), row4("Matyu 8:13", marked), row4("Matyu 2:2", ""), row3("a", "b", "c")]));
    let rows = &r.value.tables[0].rows;
    assert_eq!(rows[0].column4(), Column4::BoldList { phrases: vec!["kamap pikinini".into(), "kisim yumi".into()] });
    assert!(!rows[0].column3_ignored());
    assert_eq!(rows[1].column4(), Column4::Marked { blocks: vec![doc_wordread::MarkedBlock { reference: "Matyu 8:13".into(), verse_markup: "text with <b>bold</b> words".into() }] });
    assert!(rows[1].column3_ignored(), "a marked-up row's third cell is ignored");
    assert_eq!(rows[2].column4(), Column4::Absent);
    assert_eq!(rows[3].column4(), Column4::Absent);
    let shapes = r.findings.iter().find(|x| x.code == "column4_shapes").unwrap();
    assert!(shapes.message.contains("1 with a bold-word list") && shapes.message.contains("1 with marked-up passages (1 of them have a third cell that is ignored)"), "{}", shapes.message);
}

#[test]
fn a_bold_list_keeps_empty_items_as_python_does() {
    let r = stet(&tbl(&[row4("x", "a, b,, c,")]));
    assert_eq!(r.value.tables[0].rows[0].column4(), Column4::BoldList { phrases: vec!["a".into(), "b".into(), "".into(), "c".into(), "".into()] });
}

#[test]
fn a_marked_cell_without_a_block_text_between_blocks_and_mixed_shapes_are_findings() {
    let r = stet(&tbl(&[
        row4("x", "<r>Matyu 1:1</r> no verse tag"),
        row4("x", "<r>A 1:1</r><v>one</v> stray words <r>B 2:2</r><v>two</v>"),
        row4("x", "bold, but <r>A 1:1</r><v>one</v> follows"),
    ]));
    let codes: Vec<(&str, Option<&str>)> = r.findings.iter().filter(|x| x.code.starts_with("column4_") && x.code != "column4_shapes").map(|x| (x.code.as_str(), x.location.as_deref())).collect();
    assert_eq!(
        codes,
        vec![("column4_marked_no_block", Some("table 1, row 1")), ("column4_unmatched_text", Some("table 1, row 2")), ("column4_mixed_shapes", Some("table 1, row 3"))]
    );
}

#[test]
fn marked_blocks_follow_the_python_pattern() {
    // <r>(.*?)</r>\s*<v>(.*?)</v> with DOTALL: lazy, whitespace allowed between the tags, a verse may span lines
    let (blocks, rest) = marked_blocks("<r> A 1:1 </r>\n  <v>line one\nline two</v><r>B 2:2</r><v>x</v>tail");
    assert_eq!(blocks.len(), 2);
    assert_eq!((blocks[0].reference.as_str(), blocks[0].verse_markup.as_str()), ("A 1:1", "line one\nline two"));
    assert_eq!(rest, "tail");
    // a </r> not followed by <v> does not end the block: the lazy match goes on to the next </r>
    let (blocks, _) = marked_blocks("<r>one</r> <b>no</b> </r><v>v</v>");
    assert_eq!(blocks.len(), 1);
    assert!(blocks[0].reference.starts_with("one</r>"));
}

// ---- the Reviewer's Guide shape ----

fn rg(body: &str) -> doc_wordread::Read<doc_wordread::RgParagraphs> {
    read_rg(&docx(body, None)).unwrap()
}

#[test]
fn only_body_level_paragraphs_are_read_not_the_table_of_contents_or_tables() {
    let toc = format!(r#"<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/></w:docPartObj></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#, p("1 Intro"));
    let r = rg(&format!("{}{toc}{}{}", p("title"), tbl(&[row3("t", "t", "t")]), p("  after  ")));
    assert_eq!(r.value.paragraphs, vec!["title", "  after  "]);
    let f: Vec<&str> = r.findings.iter().map(|x| x.code.as_str()).collect();
    assert_eq!(f, vec!["table_not_read", "table_of_contents_not_read"]);
    assert_eq!(r.findings.iter().find(|x| x.code == "table_of_contents_not_read").unwrap().severity, Severity::Info);
}

#[test]
fn another_content_control_an_unknown_element_lost_text_and_an_empty_body_are_findings() {
    let r = rg(&format!(r#"<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt><w:customXml/><w:p><w:r><w:t>a</w:t></w:r><w:ins><w:r><w:t>b</w:t></w:r></w:ins></w:p>"#, p("hidden")));
    assert_eq!(r.value.paragraphs, vec!["a"]);
    for code in ["content_control_not_read", "body_element_not_read", "text_outside_runs"] {
        assert!(has(&r.findings, code), "{code}");
    }
    assert!(has(&rg("").findings, "no_paragraphs"));
}

// ---- files that cannot be read ----

#[test]
fn files_that_are_not_word_files_are_refused_with_a_reason() {
    assert!(matches!(read_stet(b"not a zip"), Err(ReadError::NotZip(_))));
    let empty_zip = {
        let mut buf = std::io::Cursor::new(Vec::new());
        zip::ZipWriter::new(&mut buf).finish().unwrap();
        buf.into_inner()
    };
    assert!(matches!(read_rg(&empty_zip), Err(ReadError::MissingPart(p)) if p == "word/document.xml"));
    let broken = {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"<w:document").unwrap();
            z.finish().unwrap();
        }
        buf.into_inner()
    };
    assert!(matches!(read_stet(&broken), Err(ReadError::Xml { .. })));
    let other_root = {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"<html/>").unwrap();
            z.finish().unwrap();
        }
        buf.into_inner()
    };
    assert!(matches!(read_stet(&other_root), Err(ReadError::NotWordprocessingMl { .. })));
}
