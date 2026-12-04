#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The look of the Passages document (stage 3b): DOC's look from `doc-look` (font, sizes, page, styles), and the footer the captain asked for, the page number
//! on the centre tab stop and the "Generated on" time on the right one. The 16 keep-together tests and the writer's own tests prove the rest.

mod support;

use doc_passages_handler::docx::passages_docx;
use roxmltree::{Document, Node};
use support::*;

fn make(lang0: &[P], lang1: &[P]) -> Vec<u8> {
    passages_docx(&job(lang0, lang1)).unwrap()
}

fn attr<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name && a.namespace() == Some(W)).map(|a| a.value())
}

/// The tab stops a paragraph has in the end: those of its style (`styleId`) and its own, in position order, a `clear` taking a stop away.
fn effective_tabs(styles: &Document, p: Node) -> Vec<(String, i64)> {
    let tabs_of = |pr: Option<Node>| -> Vec<(String, i64)> {
        pr.and_then(|pr| kids(pr, "tabs").first().copied()).map(|t| kids(t, "tab").iter().map(|x| (attr(*x, "val").unwrap().to_string(), attr(*x, "pos").unwrap().parse().unwrap())).collect()).unwrap_or_default()
    };
    let ppr = kids(p, "pPr").first().copied();
    let style = ppr.and_then(|pr| kids(pr, "pStyle").first().copied()).and_then(|s| attr(s, "val")).unwrap();
    let style_el = styles.descendants().find(|n| is(*n, "style") && attr(*n, "styleId") == Some(style)).unwrap();
    let mut all = tabs_of(kids(style_el, "pPr").first().copied());
    for (kind, pos) in tabs_of(ppr) {
        if kind == "clear" {
            all.retain(|(_, p)| *p != pos);
        } else {
            all.retain(|(_, p)| *p != pos);
            all.push((kind, pos));
        }
    }
    all.sort_by_key(|(_, pos)| *pos);
    all
}

#[test]
fn the_footer_has_the_page_number_on_the_centre_stop_and_the_time_on_the_right_stop_and_no_stop_between() {
    let docx = make(&[passage("Psalm 1:1-2", verse(1)), passage("John 3:16", verse(16))], &[passage("Salmo 1:1-2", verse(1)), passage("Juan 3:16", verse(16))]);
    let styles_xml = part(&docx, "word/styles.xml");
    let styles = Document::parse(&styles_xml).unwrap();
    let footer_xml = part(&docx, "word/footer1.xml");
    let footer = Document::parse(&footer_xml).unwrap();
    let ps: Vec<Node> = footer.descendants().filter(|n| is(*n, "p")).collect();
    assert_eq!(ps.len(), 1, "{footer_xml}");
    let usable = 11906 - 2 * 1440;
    // exactly two stops, the centre at half of the text width and the right at all of it: before, the style's stops and the paragraph's own (python-docx's A4 positions)
    // both applied, and the time came to rest on a second centre stop, next to the number
    assert_eq!(effective_tabs(&styles, ps[0]), vec![("center".to_string(), usable / 2), ("right".to_string(), usable)], "{styles_xml}");
    // the content, in order: tab, page number, tab, the time
    let items: Vec<String> = ps[0]
        .children()
        .filter(|c| is(*c, "r") || is(*c, "fldSimple"))
        .map(|c| {
            if is(c, "fldSimple") {
                format!("field:{}", attr(c, "instr").unwrap())
            } else if kids(c, "tab").len() == 1 {
                "tab".to_string()
            } else {
                format!("text:{}", text(c))
            }
        })
        .collect();
    assert_eq!(items, ["tab", "field:PAGE", "tab", "text:Generated on 2026-11-26 12:00:00"], "{footer_xml}");
}

#[test]
fn the_look_is_docs_own_noto_sans_a4_one_inch_and_the_columns_fill_the_text_width() {
    let docx = make(&[passage("Psalm 1:1-2", poetry(2))], &[passage("Salmo 1:1-2", poetry(2))]);
    let styles = part(&docx, "word/styles.xml");
    assert!(styles.contains(r#"w:ascii="Noto Sans""#) && !styles.contains("Cambria"), "the body font is DOC's");
    assert!(styles.contains(r#"<w:sz w:val="24"/><w:szCs w:val="24"/>"#), "12 pt");
    for id in ["Heading1", "Heading2", "Heading3", "VerseNumber", "AvailableReference", "UnavailableReference"] {
        assert!(styles.contains(&format!(r#"w:styleId="{id}""#)), "{id}");
    }
    let xml = part(&docx, "word/document.xml");
    assert!(xml.contains(r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>"#), "{xml}");
    let doc = Document::parse(&xml).unwrap();
    let tbl = doc.descendants().find(|n| is(*n, "tbl")).unwrap();
    let grid: Vec<i64> = kids(kids(tbl, "tblGrid")[0], "gridCol").iter().map(|c| attr(*c, "w").unwrap().parse().unwrap()).collect();
    assert_eq!(grid, [4513, 4513]);
    // a row's cells have the grid's widths
    let tcw: Vec<i64> = kids(kids(tbl, "tr")[0], "tc").iter().map(|c| attr(kids(*c, "tcPr")[0], "w").map_or_else(|| attr(kids(kids(*c, "tcPr")[0], "tcW")[0], "w").unwrap().parse().unwrap(), |_| 0)).collect();
    assert_eq!(tcw, [4513, 4513]);
    // one language: the whole text width
    let one = part(&make(&[passage("Psalm 1:1-2", verse(1))], &[]), "word/document.xml");
    assert!(one.contains(r#"<w:gridCol w:w="9026"/>"#), "{one}");
    // verse numbers are DOC's character style, not direct formatting; the reference styles and the keep-together properties are as before
    assert!(xml.contains(r#"<w:rStyle w:val="VerseNumber"/>"#) && !xml.contains("<w:vertAlign"), "{xml}");
    assert!(xml.contains(r#"<w:rStyle w:val="AvailableReference"/>"#) && xml.contains("<w:keepNext/><w:keepLines/>"));
    // header: a blank line, then the text, in the Header style of the look; neither header nor footer sets a colour (DOC's own text colour: no grey chrome)
    let header = part(&docx, "word/header1.xml");
    assert!(!header.contains("w:color") && !part(&docx, "word/footer1.xml").contains("w:color"), "header and footer take DOC's text colour");
    assert!(header.contains(r#"<w:pStyle w:val="Header"/>"#) && header.contains("Passages: English/French"), "{header}");
}

#[test]
fn the_unavailable_reference_style_is_still_italic_light_grey() {
    let styles = part(&make(&[unavailable("Jude 1:3")], &[passage("Judas 1:3", verse(3))]), "word/styles.xml");
    assert!(styles.contains(r#"w:styleId="UnavailableReference"><w:name w:val="UnavailableReference"/><w:basedOn w:val="DefaultParagraphFont"/><w:rPr><w:i/><w:color w:val="C8C8C8"/></w:rPr>"#), "{styles}");
}

/// The notice above the table for a language with no verse text: one paragraph per language, before the table, in the bridge note's quiet look and italic; a job
/// with no notice is the document the writer made before (byte for byte).
#[test]
fn the_notice_is_a_quiet_italic_paragraph_above_the_table_and_a_document_without_one_is_unchanged() {
    let plain = support::job(&[support::passage("Jude 1:3", support::verse(3))], &[support::passage("Jude 1:3", Vec::new())]);
    let mut noticed = plain.clone();
    noticed.empty_verse_languages = vec!["gu".into()];
    noticed.verse_notices = vec!["No verse text was found for Gujarati (gu), so its verse cells are empty.".into()];
    let before = doc_passages_handler::docx::passages_docx(&plain).unwrap();
    let after = doc_passages_handler::docx::passages_docx(&noticed).unwrap();
    assert_ne!(before, after);
    let xml = support::part(&after, "word/document.xml");
    let body_start = xml.find("<w:body>").unwrap();
    let tbl = xml.find("<w:tbl>").unwrap();
    let note = xml.find("No verse text was found for Gujarati (gu)").unwrap();
    assert!(body_start < note && note < tbl, "the notice is the first thing in the body, above the table");
    let run = &xml[xml[..note].rfind("<w:r>").unwrap()..note];
    assert!(run.contains("<w:i/>") && run.contains("767676") && run.contains(r#"<w:sz w:val="18"/>"#), "{run}");
    // nothing else changed: the document without the notice paragraph is the plain one
    let strip = |s: &str| s.replacen(&xml[body_start + 8..tbl], "", 1);
    assert_eq!(strip(&xml), support::part(&before, "word/document.xml"));
    assert_eq!(support::part(&after, "word/styles.xml"), support::part(&before, "word/styles.xml"));
}
