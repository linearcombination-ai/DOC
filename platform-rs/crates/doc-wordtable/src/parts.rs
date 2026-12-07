//! The package: the parts of a one-section document with a header and a footer, and the minimal styles table.

use doc_docx::base::{escape, escape_attr};

use crate::body::{paragraphs_or_empty, table};
use std::collections::BTreeSet;

use crate::model::{CharStyle, Document, Inline, Look};
use crate::script;

pub(crate) const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
pub(crate) const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(crate) const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
pub(crate) const DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

fn content_types(look: &Look, fonts: bool) -> String {
    let font_table = if fonts { format!(r#"<Override PartName="/word/fontTable.xml" ContentType="{CT}.fontTable+xml"/>"#) } else { String::new() };
    let numbering = if matches!(look, Look::Doc) { format!(r#"<Override PartName="/word/numbering.xml" ContentType="{CT}.numbering+xml"/>"#) } else { String::new() };
    format!(
        r#"{DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{CT}.styles+xml"/>{numbering}<Override PartName="/word/settings.xml" ContentType="{CT}.settings+xml"/>{font_table}<Override PartName="/word/header1.xml" ContentType="{CT}.header+xml"/><Override PartName="/word/footer1.xml" ContentType="{CT}.footer+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#
    )
}

fn root_rels() -> String {
    format!(
        r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#
    )
}

fn core(title: &str) -> String {
    format!(
        r#"{DECL}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>Passages</dc:creator></cp:coreProperties>"#,
        escape(title)
    )
}

fn document_rels(look: &Look, fonts: bool) -> String {
    let font_table = if fonts { format!(r#"<Relationship Id="rIdFT" Type="{REL}/fontTable" Target="fontTable.xml"/>"#) } else { String::new() };
    let numbering = if matches!(look, Look::Doc) { format!(r#"<Relationship Id="rIdN" Type="{REL}/numbering" Target="numbering.xml"/>"#) } else { String::new() };
    format!(
        r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdS" Type="{REL}/styles" Target="styles.xml"/>{numbering}<Relationship Id="rIdT" Type="{REL}/settings" Target="settings.xml"/>{font_table}<Relationship Id="rIdH1" Type="{REL}/header" Target="header1.xml"/><Relationship Id="rIdF1" Type="{REL}/footer" Target="footer1.xml"/></Relationships>"#
    )
}

fn document(doc: &Document) -> String {
    let p = doc.page();
    format!(
        r#"{DECL}<w:document {W}><w:body>{}{}<w:sectPr><w:footerReference w:type="default" r:id="rIdF1"/><w:headerReference w:type="default" r:id="rIdH1"/><w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/><w:cols w:space="720"/><w:docGrid w:linePitch="360"/></w:sectPr></w:body></w:document>"#,
        doc.notices.iter().map(crate::body::paragraph).collect::<String>(),
        table(&doc.table),
        p.width,
        p.height,
        p.top,
        p.right,
        p.bottom,
        p.left,
        p.header,
        p.footer
    )
}

/// DOC's own settings part (`doc-docx::base`: the default tab stop only) for the DOC look; for the python-docx look, Word 2010 compatibility mode as that
/// template sets it (the line spacing and table metrics of that mode).
fn settings(look: &Look) -> String {
    match look {
        Look::Doc => format!(r#"{DECL}<w:settings {W}><w:defaultTabStop w:val="720"/></w:settings>"#),
        Look::PythonDocx { .. } => python_docx_settings(),
    }
}

/// python-docx's template settings: Word 2010 compatibility mode (the line spacing and table metrics of that mode). Shared with the STET writer.
pub(crate) fn python_docx_settings() -> String {
    format!(
        r#"{DECL}<w:settings {W}><w:defaultTabStop w:val="720"/><w:characterSpacingControl w:val="doNotCompress"/><w:compat><w:useFELayout/><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="14"/><w:compatSetting w:name="overrideTableStyleFontSizeAndJustification" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/><w:compatSetting w:name="enableOpenTypeFeatures" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/><w:compatSetting w:name="doNotFlipMirrorIndents" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/></w:compat></w:settings>"#
    )
}

/// One caller's character style.
fn char_style(c: &CharStyle) -> String {
    let id = escape_attr(&c.id);
    let mut rpr = String::new();
    if c.italic {
        rpr += "<w:i/>";
    }
    if let Some(col) = &c.color {
        rpr += &format!(r#"<w:color w:val="{}"/>"#, escape_attr(col));
    }
    let rpr = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
    format!(r#"<w:style w:type="character" w:customStyle="1" w:styleId="{id}"><w:name w:val="{id}"/><w:basedOn w:val="DefaultParagraphFont"/>{rpr}</w:style>"#)
}

/// The styles table. DOC look: `doc_look::docx::styles_xml` over the look's table (the same function DOC's own writer calls: defaults 12 pt Noto Sans, 4 pt
/// after, single spacing, the headings, `Header` and `Footer` with their centre and right tab stops, `VerseNumber`, ...) and the caller's character styles
/// appended. python-docx look: the minimal table (defaults, Normal, the default character, table and numbering styles, `Header` and `Footer` with the centre
/// and right tab stops at half and all of the usable width, no spacing).
fn styles(doc: &Document) -> String {
    let mut s = match &doc.look {
        Look::Doc => {
            let mut s = doc_look::docx::styles_xml_for(&doc_look::table::LOOK, doc.label.map(|l| l.arabic.lang));
            s.truncate(s.len().saturating_sub("</w:styles>".len()));
            s
        }
        Look::PythonDocx { fonts, header_size_half_points, .. } => {
            let font = escape_attr(&fonts.body);
            let sz = fonts.size_half_points;
            let usable = doc.look.usable_width();
            let (mid, end) = (usable / 2, usable);
            let mut s = format!(
                r#"{DECL}<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#
            );
            s += r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>"#;
            s += r#"<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#;
            s += r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#;
            s += r#"<w:style w:type="numbering" w:default="1" w:styleId="NoList"><w:name w:val="No List"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#;
            s += &format!(
                r#"<w:style w:type="paragraph" w:styleId="Header"><w:name w:val="header"/><w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:tabs><w:tab w:val="center" w:pos="{mid}"/><w:tab w:val="right" w:pos="{end}"/></w:tabs><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="{header_size_half_points}"/></w:rPr></w:style>"#
            );
            s += &format!(
                r#"<w:style w:type="paragraph" w:styleId="Footer"><w:name w:val="footer"/><w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:tabs><w:tab w:val="center" w:pos="{mid}"/><w:tab w:val="right" w:pos="{end}"/></w:tabs><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:style>"#
            );
            s
        }
    };
    for c in &doc.char_styles {
        s += &char_style(c);
    }
    s + "</w:styles>"
}

fn hdr(tag: &str, content: &str) -> String {
    format!("{DECL}<w:{tag} {W}>{content}</w:{tag}>")
}

/// The faces the document's text needs for its non-Latin scripts (`script.rs`), for the font table.
fn used_fonts(doc: &Document) -> BTreeSet<&'static str> {
    let paragraphs = doc.header.iter().chain(doc.footer.iter()).chain(doc.notices.iter()).chain(doc.table.rows.iter().flat_map(|r| r.cells.iter().flat_map(|c| c.paragraphs.iter())));
    let mut used = BTreeSet::new();
    for p in paragraphs {
        for i in &p.inlines {
            if let Inline::Text(t, _) = i {
                used.extend(script::faces_of_in([t.as_str()], p.lang));
            }
        }
    }
    used
}

/// The package's parts in archive order.
pub fn package(doc: &Document) -> Vec<(String, Vec<u8>)> {
    let x = String::into_bytes;
    let font_table = script::font_table(&used_fonts(doc), W, DECL);
    let mut parts = vec![
        ("[Content_Types].xml".into(), x(content_types(&doc.look, font_table.is_some()))),
        ("_rels/.rels".into(), x(root_rels())),
        ("docProps/core.xml".into(), x(core(&doc.title))),
        ("word/document.xml".into(), x(document(doc))),
        ("word/_rels/document.xml.rels".into(), x(document_rels(&doc.look, font_table.is_some()))),
        ("word/styles.xml".into(), x(styles(doc))),
    ];
    // the DOC look's list styles point at numbering definitions: the part DOC's own writer makes
    if matches!(doc.look, Look::Doc) {
        parts.push(("word/numbering.xml".into(), x(doc_look::docx::numbering_xml())));
    }
    parts.push(("word/settings.xml".into(), x(settings(&doc.look))));
    if let Some(t) = font_table {
        parts.push(("word/fontTable.xml".into(), x(t)));
    }
    parts.push(("word/header1.xml".into(), x(hdr("hdr", &paragraphs_or_empty(&doc.header)))));
    parts.push(("word/footer1.xml".into(), x(hdr("ftr", &paragraphs_or_empty(&doc.footer)))));
    parts
}
