//! Port of python/docx/base_docx.py: the starting document (front matter, license, header and footer parts), written from scratch.
use doc_look::docx::{numbering_xml, styles_xml_for, tw};
use doc_look::table::Look;
use doc_look::{IMAGE1_PNG, IMAGE2_PNG};

use crate::script::{self, LabelLang};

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

/// The logo's width and height (EMU) and its horizontal offset from the column's left edge in a left-to-right document: 0.03 in outside the margin.
const LOGO_CX: i64 = 1100667;
const LOGO_LEFT_OFFSET: i64 = -29633;

/// The footer's logo. `mirror` is `Some(column width in EMU)` for a right-to-left document: the picture is then anchored at the **right** end of the column, as far outside the
/// margin (0.03 in) as the left-to-right one is at the left (`posOffset` from the column's left edge: the column width less the picture's width, plus that 0.03 in). The anchor is
/// physical (`relativeFrom="column"` and an offset from its left edge, not the `inside`/`outside` or `align` values that follow the paragraph's direction), so the footer paragraph
/// being `w:bidi` does not move it again.
fn anchored_logo_at(rid: &str, docpr_id: i64, mirror: Option<i64>) -> String {
    let (cx, cy) = (LOGO_CX, 266223);
    let x_offset = mirror.map_or(LOGO_LEFT_OFFSET, |column| column - cx - LOGO_LEFT_OFFSET);
    format!(
        r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="251658240" behindDoc="1" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="column"><wp:posOffset>{x_offset}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>28575</wp:posOffset></wp:positionV><wp:extent cx="{cx}" cy="{cy}"/><wp:effectExtent l="0" t="0" r="4445" b="635"/><wp:wrapNone/><wp:docPr id="{docpr_id}" name="Logo"/><wp:cNvGraphicFramePr/><a:graphic xmlns:a="{A}"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{docpr_id}" name="Logo"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#
    )
}

/// A run of plain text, or one run per piece when the text has a script the Latin face lacks (`script.rs`): each such run names a face Word has for it. Latin,
/// Greek and Cyrillic text is the one run `<w:r><w:t xml:space="preserve">..</w:t></w:r>` as it always was.
pub fn plain_runs(text: &str) -> String {
    plain_runs_in(text, None)
}

/// [`plain_runs`] for a document with a label language: Arabic-script pieces carry the language's face and `w:lang` ([`script::segments_in`]).
pub fn plain_runs_in(text: &str, label: Option<&'static LabelLang>) -> String {
    if text.is_empty() {
        return r#"<w:r><w:t xml:space="preserve"></w:t></w:r>"#.to_string();
    }
    script::segments_in(text, label)
        .into_iter()
        .map(|seg| {
            let inner = script::rpr_inner("", "", seg.script);
            let rpr = if inner.is_empty() { String::new() } else { format!("<w:rPr>{inner}</w:rPr>") };
            format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r>"#, escape(seg.text))
        })
        .collect()
}

pub fn para(style: &str, text: &str, extra_ppr: &str, runs: Option<&str>) -> String {
    para_in(style, text, extra_ppr, runs, None)
}

/// The paragraph property that makes a paragraph right to left (`w:bidi`). The schema puts it after `w:tabs` and before `w:spacing`, `w:ind` and `w:jc`, so it is written
/// straight after `w:pStyle` (and `w:keepNext`, `w:numPr`), before a `w:jc`.
pub const BIDI: &str = "<w:bidi/>";

/// [`BIDI`] when the document has a right-to-left label language and the paragraph's text starts in a right-to-left script ([`script::starts_rtl`]), else nothing: a
/// paragraph of any other document, or a left-to-right paragraph of this one, is written as before.
pub fn bidi_for(text: &str, label: Option<&'static LabelLang>) -> &'static str {
    if label.is_some() && script::starts_rtl(text) {
        BIDI
    } else {
        ""
    }
}

/// [`para`] for a document with a label language: the runs of `text` carry its face and `w:lang`, and a paragraph that starts right to left is `w:bidi` (`extra_ppr` is
/// written after it: a `w:jc` follows `w:bidi` in the schema's order, the properties before it, `w:keepNext` and the like, are not given here).
pub fn para_in(style: &str, text: &str, extra_ppr: &str, runs: Option<&str>, label: Option<&'static LabelLang>) -> String {
    let bidi = if runs.is_none() { bidi_for(text, label) } else { "" };
    let ppr = format!(r#"<w:pPr><w:pStyle w:val="{style}"/>{bidi}{extra_ppr}</w:pPr>"#);
    let body = match runs {
        Some(r) => r.to_string(),
        None if !text.is_empty() => plain_runs_in(text, label),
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

fn document_xml(look: &Look, title1: &str, title2: &str, title3: &str, year: i32, label: Option<&'static LabelLang>) -> String {
    // the language strings are all Title paragraphs (the second looks like the first); an empty one is an empty Subtitle paragraph. A line that starts in Latin and has an Arabic-script
    // name in parentheses before Arabic-script text (`Urdu (اردو): …`) has the name fenced with left-to-right marks (`doc_look::html::fence_title_line`: Word's bidi has no paired brackets)
    let mut body: Vec<String> = [title1, title2, title3].iter().map(|t| if t.is_empty() { para("Subtitle", "", "", None) } else { para_in("Title", &doc_look::html::fence_title_line(t), "", None, label) }).collect();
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
    running_header_in(book, resource, None, true)
}

/// [`running_header`] for a document with a label language: Arabic-script text carries the language's face and `w:lang`, and the book name goes to the right-hand tab stop and
/// the chapter to the start of the line (the mirror of the left-to-right order). The paragraph itself stays left to right, on purpose: its tab stops (`Header` style: centre
/// 4513, right 9026 twips) are measured from the left margin and mean what they say, whereas in a `w:bidi` paragraph Word reads tab positions and `left`/`right` alignment from
/// the right margin and as start/end, which this writer cannot check without Word. A left-to-right paragraph with the fields in the other order puts the same text in the same
/// places whichever way Word would have read the tabs.
///
/// `chapter_slot`: whether the document has a paragraph in the chapter style ("ULB Chapter Number", the Bible's chapter numbers). Only then does the chapter slot hold the
/// `STYLEREF` field; a document with no Bible text (Translation Words, Notes, Questions or the Bible Commentary alone) has no such paragraph, and Word shows "Error! No text of
/// specified style in document." in a `STYLEREF` field with no paragraph in the style to read. Without the field the slot is empty (the two tabs stay, so the book and the
/// resource name keep their places).
pub fn running_header_in(book: &str, resource: &str, label: Option<&'static LabelLang>, chapter_slot: bool) -> String {
    let tab = "<w:r><w:tab/></w:r>";
    let name = if resource.is_empty() { String::new() } else { plain_runs_in(resource, label) };
    let chapter = if chapter_slot { field(r#"STYLEREF  "ULB Chapter Number"  \* MERGEFORMAT"#, "1", "") } else { String::new() };
    // a right-to-left document (the label set has a label language) has the book at the right, the start edge, and the chapter at the left: the same two tabs, the fields in the
    // other order
    let runs = if label.is_some() { format!("{chapter}{tab}{name}{tab}{}", plain_runs_in(book, label)) } else { format!("{}{tab}{name}{tab}{chapter}", plain_runs_in(book, label)) };
    para("Header", "", "", Some(&runs))
}

/// Part name of the running header written for the index-th resource title (header1 and header2 are the cover's and the default).
pub fn header_part(index: usize) -> String {
    format!("header{}.xml", index + 3)
}

/// The base parts in the order the Python writes them (name, bytes).
/// `resource_books` is the book of the running header written for each resource title (parallel to `resource_titles`; a missing entry: `book`).
pub fn build_base(look: &Look, title1: &str, title2: &str, title3: &str, book: &str, resource_titles: &[String], resource_books: &[String], year: i32, page_footer: Option<&str>) -> Vec<(String, Vec<u8>)> {
    build_base_in(look, title1, title2, title3, book, resource_titles, resource_books, year, page_footer, None)
}

/// [`build_base`] for a document with a right-to-left label language ([`script::label_language`]): the title page, the running headers and the footer name its Arabic-script
/// face and `w:lang`, a title or footer paragraph that starts right to left is `w:bidi`, and the styles' default bidi language is the language's. With `None` it is
/// [`build_base`], byte for byte.
#[allow(clippy::too_many_arguments)]
pub fn build_base_in(look: &Look, title1: &str, title2: &str, title3: &str, book: &str, resource_titles: &[String], resource_books: &[String], year: i32, page_footer: Option<&str>, label: Option<&'static LabelLang>) -> Vec<(String, Vec<u8>)> {
    build_base_full(look, title1, title2, title3, book, resource_titles, resource_books, year, page_footer, None, label, true)
}

/// The size of the "Generated on" run of the footer: 10 pt, as in the STET and Passages footers (the page number keeps the style's 12 pt).
pub const GENERATED_HALF_POINTS: u32 = 20;

/// Runs of `text` at a given size (script-aware like [`plain_runs_in`]).
fn sized_runs_in(text: &str, label: Option<&'static LabelLang>, half_points: u32) -> String {
    let size = format!(r#"<w:sz w:val="{half_points}"/><w:szCs w:val="{half_points}"/>"#);
    script::segments_in(text, label)
        .into_iter()
        .map(|seg| format!(r#"<w:r><w:rPr>{}</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#, script::rpr_inner("", &size, seg.script), escape(seg.text)))
        .collect()
}

/// [`build_base_in`] with the "Generated on" line of the footer (`generated_on`: the whole text as printed, [`doc_l10n::Labeler::generated_on`]). The page footer paragraph then
/// has the Passages and STET footer's shape: **a tab, the page text, a tab, the line at 10 pt**. The `Footer` style's centre stop (half the usable width) and right stop (all of it)
/// place them: "Page n of N" stays on the centre line where the proposed format has it (the paragraph is no longer `jc=center`: a centred line would shift the tab stops) and the line ends at the
/// right margin. In a right-to-left document the paragraph is `w:bidi`, the stops are read from the right, so the logo (at the right) and the line (at the left) swap sides.
/// The first section's footer (the title page: the logo only) is not changed. With `None` it is [`build_base_in`], byte for byte.
/// `chapter_slot` is [`running_header_in`]'s: `true` writes the chapter field in every running header (what the other builders do), `false` leaves the slot empty.
#[allow(clippy::too_many_arguments)]
pub fn build_base_full(look: &Look, title1: &str, title2: &str, title3: &str, book: &str, resource_titles: &[String], resource_books: &[String], year: i32, page_footer: Option<&str>, generated_on: Option<&str>, label: Option<&'static LabelLang>, chapter_slot: bool) -> Vec<(String, Vec<u8>)> {
    // "Page n of N" from the footer text (the catalog message, its counters marked): the words as script-aware runs, the counters as fields. The English text gives the
    // runs this writer has always written ("Page ", the field, " of ", the field).
    let footer_text = page_footer.map_or_else(doc_look::css::english_footer, str::to_string);
    let footer_runs: String = doc_look::css::footer_parts(&footer_text)
        .into_iter()
        .map(|part| match part {
            doc_look::css::FooterPart::Text(t) => plain_runs_in(&t, label),
            doc_look::css::FooterPart::Page => field(r"PAGE  \* Arabic  \* MERGEFORMAT", "1", "<w:b/><w:bCs/>"),
            doc_look::css::FooterPart::Pages => field(r"NUMPAGES  \* Arabic  \* MERGEFORMAT", "1", "<w:b/><w:bCs/>"),
        })
        .collect();
    // the footer of a right-to-left label set is a right-to-left paragraph, so Word orders "Page n of N" (words and the two counters) from the right
    let footer_ppr = format!("{}{}", bidi_for(&footer_text, label), if generated_on.is_some() { "" } else { r#"<w:jc w:val="center"/>"# });
    let tab = "<w:r><w:tab/></w:r>";
    let footer_runs = match generated_on {
        Some(line) => format!("{tab}{footer_runs}{tab}{}", sized_runs_in(line, label, GENERATED_HALF_POINTS)),
        None => footer_runs,
    };
    // a right-to-left document has its logo at the right end of the footer (the column's width in EMU, 635 per twip: the cover is A4, the rest the look's page)
    let column = |page_width_tw: i64| label.map(|_| (page_width_tw - tw(look.page.left_in) - tw(look.page.right_in)) * 635);
    let page_x_of_y = para("Footer", "", &footer_ppr, Some(&format!("{}{footer_runs}", anchored_logo_at("rIdI2", 2, column(tw(look.page.width_in))))));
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
        ("word/document.xml".into(), x(document_xml(look, title1, title2, title3, year, label))),
        ("word/styles.xml".into(), x(styles_xml_for(look, label.map(|l| l.arabic.lang)))),
        ("word/numbering.xml".into(), x(numbering_xml())),
        ("word/settings.xml".into(), x(format!(r#"{decl}<w:settings {W}><w:defaultTabStop w:val="720"/></w:settings>"#))),
        ("word/header1.xml".into(), x(hdr("hdr", &para("Header", "", "", None)))),
        ("word/header2.xml".into(), x(hdr("hdr", &running_header_in(book, "", label, chapter_slot)))),
        ("word/footer1.xml".into(), x(hdr("ftr", &para("Footer", "", r#"<w:jc w:val="center"/>"#, Some(&anchored_logo_at("rIdI3", 3, column(11907))))))),
        ("word/_rels/footer1.xml.rels".into(), x(format!(r#"{rels_head}<Relationship Id="rIdI3" Type="{REL}/image" Target="media/image2.png"/></Relationships>"#))),
        ("word/footer2.xml".into(), x(hdr("ftr", &page_x_of_y))),
        ("word/_rels/footer2.xml.rels".into(), x(format!(r#"{rels_head}<Relationship Id="rIdI2" Type="{REL}/image" Target="media/image2.png"/></Relationships>"#))),
    ];
    for (i, title) in resource_titles.iter().enumerate() {
        parts.push((format!("word/{}", header_part(i)), x(hdr("hdr", &running_header_in(resource_books.get(i).map_or(book, String::as_str), title, label, chapter_slot)))));
    }
    parts.push(("word/media/image1.png".into(), IMAGE1_PNG.to_vec()));
    parts.push(("word/media/image2.png".into(), IMAGE2_PNG.to_vec()));
    parts
}
