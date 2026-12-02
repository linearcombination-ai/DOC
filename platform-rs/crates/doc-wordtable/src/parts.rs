//! The package: the parts of a one-section document with a header and a footer, and the minimal styles table.

use doc_docx::base::{escape, escape_attr};

use crate::body::{paragraphs_or_empty, table};
use crate::model::Document;

const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
const DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

fn content_types() -> String {
    format!(
        r#"{DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{CT}.styles+xml"/><Override PartName="/word/settings.xml" ContentType="{CT}.settings+xml"/><Override PartName="/word/header1.xml" ContentType="{CT}.header+xml"/><Override PartName="/word/footer1.xml" ContentType="{CT}.footer+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#
    )
}

fn root_rels() -> String {
    format!(
        r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#
    )
}

fn core(title: &str) -> String {
    format!(
        r#"{DECL}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>DOC</dc:creator></cp:coreProperties>"#,
        escape(title)
    )
}

fn document_rels() -> String {
    format!(
        r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdS" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="rIdT" Type="{REL}/settings" Target="settings.xml"/><Relationship Id="rIdH1" Type="{REL}/header" Target="header1.xml"/><Relationship Id="rIdF1" Type="{REL}/footer" Target="footer1.xml"/></Relationships>"#
    )
}

fn document(doc: &Document) -> String {
    let p = &doc.page;
    format!(
        r#"{DECL}<w:document {W}><w:body>{}<w:sectPr><w:footerReference w:type="default" r:id="rIdF1"/><w:headerReference w:type="default" r:id="rIdH1"/><w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/><w:cols w:space="720"/><w:docGrid w:linePitch="360"/></w:sectPr></w:body></w:document>"#,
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

/// Word 2010 compatibility mode, as the python-docx template the Passages look comes from sets it (the line spacing and table metrics of that mode).
fn settings() -> String {
    format!(
        r#"{DECL}<w:settings {W}><w:defaultTabStop w:val="720"/><w:characterSpacingControl w:val="doNotCompress"/><w:compat><w:useFELayout/><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="14"/><w:compatSetting w:name="overrideTableStyleFontSizeAndJustification" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/><w:compatSetting w:name="enableOpenTypeFeatures" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/><w:compatSetting w:name="doNotFlipMirrorIndents" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/></w:compat></w:settings>"#
    )
}

/// The minimal styles table: the document defaults (body font, size, 10 pt after each paragraph, 1.15 line spacing), Normal, the default character, table and
/// numbering styles, Header and Footer (centre and right tab stops, no spacing), and the caller's character styles.
fn styles(doc: &Document) -> String {
    let font = escape_attr(&doc.fonts.body);
    let sz = doc.fonts.size_half_points;
    let hdr_sz = doc.header_size_half_points;
    let mut s = format!(
        r#"{DECL}<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#
    );
    s += r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>"#;
    s += r#"<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#;
    s += r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#;
    s += r#"<w:style w:type="numbering" w:default="1" w:styleId="NoList"><w:name w:val="No List"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#;
    s += &format!(
        r#"<w:style w:type="paragraph" w:styleId="Header"><w:name w:val="header"/><w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:tabs><w:tab w:val="center" w:pos="4680"/><w:tab w:val="right" w:pos="9360"/></w:tabs><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="{hdr_sz}"/></w:rPr></w:style>"#
    );
    s += r#"<w:style w:type="paragraph" w:styleId="Footer"><w:name w:val="footer"/><w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:tabs><w:tab w:val="center" w:pos="4680"/><w:tab w:val="right" w:pos="9360"/></w:tabs><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:style>"#;
    for c in &doc.char_styles {
        let id = escape_attr(&c.id);
        let mut rpr = String::new();
        if c.italic {
            rpr += "<w:i/>";
        }
        if let Some(col) = &c.color {
            rpr += &format!(r#"<w:color w:val="{}"/>"#, escape_attr(col));
        }
        let rpr = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
        s += &format!(r#"<w:style w:type="character" w:customStyle="1" w:styleId="{id}"><w:name w:val="{id}"/><w:basedOn w:val="DefaultParagraphFont"/>{rpr}</w:style>"#);
    }
    s + "</w:styles>"
}

fn hdr(tag: &str, content: &str) -> String {
    format!("{DECL}<w:{tag} {W}>{content}</w:{tag}>")
}

/// The package's parts in archive order.
pub fn package(doc: &Document) -> Vec<(String, Vec<u8>)> {
    let x = String::into_bytes;
    vec![
        ("[Content_Types].xml".into(), x(content_types())),
        ("_rels/.rels".into(), x(root_rels())),
        ("docProps/core.xml".into(), x(core(&doc.title))),
        ("word/document.xml".into(), x(document(doc))),
        ("word/_rels/document.xml.rels".into(), x(document_rels())),
        ("word/styles.xml".into(), x(styles(doc))),
        ("word/settings.xml".into(), x(settings())),
        ("word/header1.xml".into(), x(hdr("hdr", &paragraphs_or_empty(&doc.header)))),
        ("word/footer1.xml".into(), x(hdr("ftr", &paragraphs_or_empty(&doc.footer)))),
    ]
}
