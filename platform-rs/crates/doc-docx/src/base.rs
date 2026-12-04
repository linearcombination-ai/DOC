//! Port of python/docx/base_docx.py: the starting document (front matter, license, header and footer parts), written from scratch.
use doc_look::docx::{numbering_xml, styles_xml, tw};
use doc_look::table::Look;
use doc_look::{IMAGE1_PNG, IMAGE2_PNG};

use crate::script;

pub const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const CT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
const LINKS: [(&str, &str); 2] = [("http://creativecommons.org/licenses/by-sa/4.0/", "rIdL1"), ("https://BibleInEveryLanguage.org", "rIdL2")];

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
pub fn escape_attr(s: &str) -> String {
    escape(s).replace('"', "&quot;")
}

pub fn runs_for(text: &str, rpr: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let hit = LINKS.iter().filter_map(|(u, id)| rest.find(u).map(|i| (i, *u, *id))).min_by_key(|(i, _, _)| *i);
        let (piece, link, after) = match hit {
            Some((i, u, id)) => (&rest[..i], Some((u, id)), &rest[i + u.len()..]),
            None => (rest, None, ""),
        };
        if !piece.is_empty() {
            let r = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
            out += &format!(r#"<w:r>{r}<w:t xml:space="preserve">{}</w:t></w:r>"#, escape(piece));
        }
        if let Some((u, id)) = link {
            out += &format!(r#"<w:hyperlink r:id="{id}" w:history="1"><w:r><w:rPr><w:rStyle w:val="PlainHyperlinkChar0"/>{rpr}</w:rPr><w:t>{}</w:t></w:r></w:hyperlink>"#, escape(u));
        }
        rest = after;
    }
    out
}

fn inline_picture(rid: &str, cx: i64, cy: i64, name: &str) -> String {
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="1" name="{name}" descr="Creative Commons BY-SA badge"/><a:graphic xmlns:a="{A}"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="1" name="{name}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    )
}

fn anchored_logo(rid: &str, docpr_id: i64) -> String {
    let (cx, cy) = (1100667, 266223);
    format!(
        r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="251658240" behindDoc="1" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="column"><wp:posOffset>-29633</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>28575</wp:posOffset></wp:positionV><wp:extent cx="{cx}" cy="{cy}"/><wp:effectExtent l="0" t="0" r="4445" b="635"/><wp:wrapNone/><wp:docPr id="{docpr_id}" name="Logo"/><wp:cNvGraphicFramePr/><a:graphic xmlns:a="{A}"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{docpr_id}" name="Logo"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#
    )
}

/// A run of plain text, or one run per piece when the text has a script the Latin face lacks (`script.rs`): each such run names a face Word has for it. Latin,
/// Greek and Cyrillic text is the one run `<w:r><w:t xml:space="preserve">..</w:t></w:r>` as it always was.
pub fn plain_runs(text: &str) -> String {
    if text.is_empty() {
        return r#"<w:r><w:t xml:space="preserve"></w:t></w:r>"#.to_string();
    }
    script::segments(text)
        .into_iter()
        .map(|seg| {
            let inner = script::rpr_inner("", "", seg.script);
            let rpr = if inner.is_empty() { String::new() } else { format!("<w:rPr>{inner}</w:rPr>") };
            format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r>"#, escape(seg.text))
        })
        .collect()
}

pub fn para(style: &str, text: &str, extra_ppr: &str, runs: Option<&str>) -> String {
    let ppr = format!(r#"<w:pPr><w:pStyle w:val="{style}"/>{extra_ppr}</w:pPr>"#);
    let body = match runs {
        Some(r) => r.to_string(),
        None if !text.is_empty() => plain_runs(text),
        None => String::new(),
    };
    format!("<w:p>{ppr}{body}</w:p>")
}

fn field(instr: &str, cached: &str, rpr: &str) -> String {
    let r = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
    format!(
        r#"<w:r>{r}<w:fldChar w:fldCharType="begin"/></w:r><w:r>{r}<w:instrText xml:space="preserve"> {instr} </w:instrText></w:r><w:r>{r}<w:fldChar w:fldCharType="separate"/></w:r><w:r>{r}<w:t>{}</w:t></w:r><w:r>{r}<w:fldChar w:fldCharType="end"/></w:r>"#,
        escape(cached)
    )
}

pub fn sect(look: &Look, cover: bool, header: &str, footer: &str, continuous: bool) -> String {
    let pg = &look.page;
    let (w, h) = if cover { (11907, 16839) } else { (tw(pg.width_in), tw(pg.height_in)) };
    let kind = if continuous { r#"<w:type w:val="continuous"/>"# } else { "" };
    format!(
        r#"<w:sectPr><w:headerReference w:type="default" r:id="{header}"/><w:footerReference w:type="default" r:id="{footer}"/>{kind}<w:pgSz w:w="{w}" w:h="{h}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/><w:cols w:space="720"/></w:sectPr>"#,
        tw(pg.top_in), tw(pg.right_in), tw(pg.bottom_in), tw(pg.left_in), tw(pg.header_in), tw(pg.footer_in)
    )
}

fn document_xml(look: &Look, title1: &str, title2: &str, title3: &str, year: i32) -> String {
    // the language strings are all Title paragraphs (the second looks like the first); an empty one is an empty Subtitle paragraph
    let mut body: Vec<String> = [title1, title2, title3].iter().map(|t| if t.is_empty() { para("Subtitle", "", "", None) } else { para("Title", t, "", None) }).collect();
    body.push(para("Subtitle", "", "", None));
    body.push(para("Subtitle", "", "", None));
    for _ in 0..3 {
        body.push(para("Normal", "", "", None));
    }
    body.push(format!(r#"<w:p><w:pPr><w:pStyle w:val="LicenseText"/></w:pPr><w:r><w:br w:type="page"/></w:r>{}</w:p>"#, runs_for(&format!("©{year} Wycliffe Associates"), "")));
    for (text, bullet) in look.license {
        let num = if *bullet != 0 { format!(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{bullet}"/></w:numPr>"#) } else { String::new() };
        let runs = match text.split_once('|') {
            Some((lead, rest)) => format!("<w:r><w:rPr><w:b/><w:bCs/></w:rPr><w:t>{}</w:t></w:r>{}", escape(lead), runs_for(rest, "")),
            None => runs_for(text, ""),
        };
        body.push(para("LicenseText", "", &num, Some(&runs)));
    }
    body.push(para("LicenseText", "", "", Some(&inline_picture("rIdI1", 658368, 228600, "CC BY-SA"))));
    body.push(para("Normal", "", "", None));
    body.push(format!(r#"<w:p><w:pPr><w:pStyle w:val="BodyText"/>{}</w:pPr></w:p>"#, sect(look, true, "rIdH1", "rIdF1", false)));
    body.push(para("PlainHyperlink", " ", "", None));
    body.push(para("Normal", "", "", None));
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {W}><w:body>{}{}</w:body></w:document>"#, body.concat(), sect(look, false, "rIdH2", "rIdF2", false))
}

fn hdr(tag: &str, content: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:{tag} {W}>{content}</w:{tag}>"#)
}

/// The running header paragraph "Book [tab] resource [tab] chapter". The resource is static text, one header part per resource title (a section per resource run).
pub fn running_header(book: &str, resource: &str) -> String {
    let tab = "<w:r><w:tab/></w:r>";
    let name = if resource.is_empty() { String::new() } else { plain_runs(resource) };
    let runs = format!(r#"{}{tab}{name}{tab}{}"#, plain_runs(book), field(r#"STYLEREF  "ULB Chapter Number"  \* MERGEFORMAT"#, "1", ""));
    para("Header", "", "", Some(&runs))
}

/// Part name of the running header written for the index-th resource title (header1 and header2 are the cover's and the default).
pub fn header_part(index: usize) -> String {
    format!("header{}.xml", index + 3)
}

/// The base parts in the order the Python writes them (name, bytes).
/// `resource_books` is the book of the running header written for each resource title (parallel to `resource_titles`; a missing entry: `book`).
pub fn build_base(look: &Look, title1: &str, title2: &str, title3: &str, book: &str, resource_titles: &[String], resource_books: &[String], year: i32, page_footer: Option<&str>) -> Vec<(String, Vec<u8>)> {
    // "Page n of N" from the footer text (the catalog message, its counters marked): the words as script-aware runs, the counters as fields. The English text gives the
    // runs this writer has always written ("Page ", the field, " of ", the field).
    let footer_text = page_footer.map_or_else(doc_look::css::english_footer, str::to_string);
    let footer_runs: String = doc_look::css::footer_parts(&footer_text)
        .into_iter()
        .map(|part| match part {
            doc_look::css::FooterPart::Text(t) => plain_runs(&t),
            doc_look::css::FooterPart::Page => field(r"PAGE  \* Arabic  \* MERGEFORMAT", "1", "<w:b/><w:bCs/>"),
            doc_look::css::FooterPart::Pages => field(r"NUMPAGES  \* Arabic  \* MERGEFORMAT", "1", "<w:b/><w:bCs/>"),
        })
        .collect();
    let page_x_of_y = para("Footer", "", r#"<w:jc w:val="center"/>"#, Some(&format!("{}{footer_runs}", anchored_logo("rIdI2", 2))));
    let x = |s: String| s.into_bytes();
    let header_overrides: String = (0..resource_titles.len()).map(|i| format!(r#"<Override PartName="/word/{}" ContentType="{CT}.header+xml"/>"#, header_part(i))).collect();
    let header_rels: String = (0..resource_titles.len()).map(|i| format!(r#"<Relationship Id="rIdHR{i}" Type="{REL}/header" Target="{}"/>"#, header_part(i))).collect();
    let decl = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let rels_head = format!(r#"{decl}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
    let mut parts: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".into(), x(format!(r#"{decl}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{CT}.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="{CT}.numbering+xml"/><Override PartName="/word/settings.xml" ContentType="{CT}.settings+xml"/><Override PartName="/word/header1.xml" ContentType="{CT}.header+xml"/><Override PartName="/word/header2.xml" ContentType="{CT}.header+xml"/>{header_overrides}<Override PartName="/word/footer1.xml" ContentType="{CT}.footer+xml"/><Override PartName="/word/footer2.xml" ContentType="{CT}.footer+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#))),
        ("_rels/.rels".into(), x(format!(r#"{rels_head}<Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#))),
        ("docProps/core.xml".into(), x(format!(r#"{decl}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>DOC</dc:title><dc:creator>DOC</dc:creator><cp:lastModifiedBy>DOC</cp:lastModifiedBy></cp:coreProperties>"#))),
        ("word/_rels/document.xml.rels".into(), x(format!(r#"{rels_head}<Relationship Id="rIdS" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="rIdN" Type="{REL}/numbering" Target="numbering.xml"/><Relationship Id="rIdT" Type="{REL}/settings" Target="settings.xml"/><Relationship Id="rIdH1" Type="{REL}/header" Target="header1.xml"/><Relationship Id="rIdH2" Type="{REL}/header" Target="header2.xml"/>{header_rels}<Relationship Id="rIdF1" Type="{REL}/footer" Target="footer1.xml"/><Relationship Id="rIdF2" Type="{REL}/footer" Target="footer2.xml"/><Relationship Id="rIdL1" Type="{REL}/hyperlink" Target="http://creativecommons.org/licenses/by-sa/4.0/" TargetMode="External"/><Relationship Id="rIdL2" Type="{REL}/hyperlink" Target="https://BibleInEveryLanguage.org" TargetMode="External"/><Relationship Id="rIdI1" Type="{REL}/image" Target="media/image1.png"/></Relationships>"#))),
        ("word/document.xml".into(), x(document_xml(look, title1, title2, title3, year))),
        ("word/styles.xml".into(), x(styles_xml(look))),
        ("word/numbering.xml".into(), x(numbering_xml())),
        ("word/settings.xml".into(), x(format!(r#"{decl}<w:settings {W}><w:defaultTabStop w:val="720"/></w:settings>"#))),
        ("word/header1.xml".into(), x(hdr("hdr", &para("Header", "", "", None)))),
        ("word/header2.xml".into(), x(hdr("hdr", &running_header(book, "")))),
        ("word/footer1.xml".into(), x(hdr("ftr", &para("Footer", "", r#"<w:jc w:val="center"/>"#, Some(&anchored_logo("rIdI3", 3)))))),
        ("word/_rels/footer1.xml.rels".into(), x(format!(r#"{rels_head}<Relationship Id="rIdI3" Type="{REL}/image" Target="media/image2.png"/></Relationships>"#))),
        ("word/footer2.xml".into(), x(hdr("ftr", &page_x_of_y))),
        ("word/_rels/footer2.xml.rels".into(), x(format!(r#"{rels_head}<Relationship Id="rIdI2" Type="{REL}/image" Target="media/image2.png"/></Relationships>"#))),
    ];
    for (i, title) in resource_titles.iter().enumerate() {
        parts.push((format!("word/{}", header_part(i)), x(hdr("hdr", &running_header(resource_books.get(i).map_or(book, String::as_str), title)))));
    }
    parts.push(("word/media/image1.png".into(), IMAGE1_PNG.to_vec()));
    parts.push(("word/media/image2.png".into(), IMAGE2_PNG.to_vec()));
    parts
}
