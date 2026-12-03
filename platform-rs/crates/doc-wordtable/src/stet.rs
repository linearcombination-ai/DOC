//! The STET document: the writer for what DOC's Python makes with python-docx's default template (`stet/domain/document_generator.py`, `stet/utils/docx_utils.py`).
//! The captain's call (round 8): STET exactly as DOC traditionally makes it, **not** DOC's look, so this is a different document model from [`crate::Document`]
//! (Passages) with its own package: a body of headings, definition paragraphs and many `Table Grid` tables, a header row that repeats, `cantSplit` text rows with a
//! checkbox cell, runs with bold and italic, a header, a footer, a section break and a closing page of ruled lines (a right tab stop with a line leader).
//!
//! Pure, like the rest of the crate: a [`StetDocument`] in, a docx out, no I/O, no clock, no panics on input. Every length is in twips. Properties are written in
//! the order the schema requires (python-docx writes some in another order, `sectPr` before `spacing` for one, which a reader may refuse; the structure comparison
//! with Python normalises the order). The package takes the container and escaping of `doc-docx` and python-docx's template settings of this crate; the styles,
//! the one numbering definition (List Bullet) and the theme fonts the template gives (Cambria for text, Calibri for headings) are written here.

use doc_docx::base::{escape, escape_attr};
use doc_docx::package::zip_files;

use crate::body::xml_text;
use crate::model::{Page, TabKind};
use crate::parts::{python_docx_settings, CT, DECL, REL, W};
use crate::WordTableError;

/// `w:rPr` of a run. `bold: Some(false)` is an explicit `<w:b w:val="0"/>` (python-docx writes it for `run.bold = False`; the marked-up source column has it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunProps {
    pub bold: Option<bool>,
    pub italic: bool,
    /// `RRGGBB`.
    pub color: Option<String>,
    /// Font size in half-points.
    pub size_half_points: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    /// Text in one run (an empty text writes no run). A `\n` is a `w:br` of its own run, as python-docx's `add_run` writes it.
    Text(String, RunProps),
    Tab,
    Break,
    /// A simple field (`w:fldSimple`), such as `PAGE`, with the text Word shows until it updates the field.
    Field { instr: String, cached: String, props: RunProps },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leader {
    /// `w:leader="underscore"`: python-docx's `WD_TAB_LEADER.LINES`.
    Underscore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tab {
    pub kind: TabKind,
    pub pos: u32,
    pub leader: Option<Leader>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineRule {
    Auto,
    Exact,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spacing {
    pub before: Option<u32>,
    pub after: Option<u32>,
    /// With [`LineRule::Auto`] in 240ths of a line (480 is double spacing); with [`LineRule::Exact`] in twips.
    pub line: Option<(u32, LineRule)>,
}

impl Spacing {
    fn is_empty(&self) -> bool {
        self.before.is_none() && self.after.is_none() && self.line.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

/// A section end: the properties of the section the paragraph closes. `header_footer` writes the references to the document's one header and footer; a section
/// without them inherits the previous section's (the closing page does).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub page: Page,
    pub header_footer: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paragraph {
    /// `Heading1`, `ListBullet`, `Header` or `Footer`: the styles this package declares.
    pub style: Option<String>,
    pub tabs: Vec<Tab>,
    pub spacing: Spacing,
    pub align: Option<Align>,
    /// The paragraph carries the end of a section (an empty paragraph, as python-docx's `add_section` leaves it).
    pub section: Option<Section>,
    pub inlines: Vec<Inline>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub width: u32,
    /// `w:vAlign="center"`.
    pub centered: bool,
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// `w:tblHeader`: the row repeats at the top of every page the table runs onto.
    pub header: bool,
    /// `w:cantSplit`: Word keeps the row on one page.
    pub cant_split: bool,
}

/// A `Table Grid` table, centred, fixed layout, `tblW` auto (what python-docx's `add_table` and the generator's settings make).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub grid: Vec<u32>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Paragraph(Paragraph),
    Table(Table),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StetDocument {
    /// `dc:title` of the package.
    pub title: String,
    pub header: Vec<Paragraph>,
    pub footer: Vec<Paragraph>,
    pub body: Vec<Block>,
    /// The page of the last section (the closing page of ruled lines); the earlier sections' pages are their [`Section`]s'.
    pub page: Page,
}

const PARAGRAPH_STYLES: [&str; 4] = ["Heading1", "ListBullet", "Header", "Footer"];

fn rpr(p: &RunProps) -> String {
    let mut s = String::new();
    match p.bold {
        Some(true) => s += "<w:b/>",
        Some(false) => s += r#"<w:b w:val="0"/>"#,
        None => {}
    }
    if p.italic {
        s += "<w:i/>";
    }
    if let Some(c) = &p.color {
        s += &format!(r#"<w:color w:val="{}"/>"#, escape_attr(c));
    }
    if let Some(sz) = p.size_half_points {
        s += &format!(r#"<w:sz w:val="{sz}"/>"#);
    }
    if s.is_empty() {
        s
    } else {
        format!("<w:rPr>{s}</w:rPr>")
    }
}

fn run_text(text: &str, props: &RunProps) -> String {
    let pr = rpr(props);
    let mut out = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out += "<w:r><w:br/></w:r>";
        }
        if !line.is_empty() {
            out += &format!(r#"<w:r>{pr}<w:t xml:space="preserve">{}</w:t></w:r>"#, xml_text(line));
        }
    }
    out
}

fn inline(i: &Inline) -> String {
    match i {
        Inline::Text(t, p) => run_text(t, p),
        Inline::Tab => "<w:r><w:tab/></w:r>".to_string(),
        Inline::Break => "<w:r><w:br/></w:r>".to_string(),
        Inline::Field { instr, cached, props } => format!(r#"<w:fldSimple w:instr="{}"><w:r>{}<w:t>{}</w:t></w:r></w:fldSimple>"#, escape_attr(instr), rpr(props), xml_text(cached)),
    }
}

fn sect_pr(s: &Section) -> String {
    let p = &s.page;
    let refs = if s.header_footer { r#"<w:footerReference w:type="default" r:id="rIdF1"/><w:headerReference w:type="default" r:id="rIdH1"/>"# } else { "" };
    format!(
        r#"<w:sectPr>{refs}<w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/><w:cols w:space="720"/><w:docGrid w:linePitch="360"/></w:sectPr>"#,
        p.width, p.height, p.top, p.right, p.bottom, p.left, p.header, p.footer
    )
}

fn paragraph(p: &Paragraph) -> String {
    // pPr in schema order: pStyle, tabs, spacing, jc, sectPr
    let mut ppr = String::new();
    if let Some(st) = &p.style {
        ppr += &format!(r#"<w:pStyle w:val="{}"/>"#, escape_attr(st));
    }
    if !p.tabs.is_empty() {
        let tabs: String = p
            .tabs
            .iter()
            .map(|t| {
                let kind = match t.kind {
                    TabKind::Left => "left",
                    TabKind::Center => "center",
                    TabKind::Right => "right",
                };
                let leader = match t.leader {
                    Some(Leader::Underscore) => r#" w:leader="underscore""#,
                    None => "",
                };
                format!(r#"<w:tab w:val="{kind}"{leader} w:pos="{}"/>"#, t.pos)
            })
            .collect();
        ppr += &format!("<w:tabs>{tabs}</w:tabs>");
    }
    if !p.spacing.is_empty() {
        let mut a = String::new();
        if let Some(b) = p.spacing.before {
            a += &format!(r#" w:before="{b}""#);
        }
        if let Some(b) = p.spacing.after {
            a += &format!(r#" w:after="{b}""#);
        }
        if let Some((l, rule)) = p.spacing.line {
            a += &format!(r#" w:line="{l}" w:lineRule="{}""#, if rule == LineRule::Exact { "exact" } else { "auto" });
        }
        ppr += &format!("<w:spacing{a}/>");
    }
    match p.align {
        Some(Align::Center) => ppr += r#"<w:jc w:val="center"/>"#,
        Some(Align::Left) => ppr += r#"<w:jc w:val="left"/>"#,
        None => {}
    }
    if let Some(s) = &p.section {
        ppr += &sect_pr(s);
    }
    let ppr = if ppr.is_empty() { String::new() } else { format!("<w:pPr>{ppr}</w:pPr>") };
    let body: String = p.inlines.iter().map(inline).collect();
    format!("<w:p>{ppr}{body}</w:p>")
}

/// The paragraphs of a cell, header or footer: at least one (the schema requires it).
fn paragraphs_or_empty(ps: &[Paragraph]) -> String {
    if ps.is_empty() {
        "<w:p/>".to_string()
    } else {
        ps.iter().map(paragraph).collect()
    }
}

fn cell(c: &Cell) -> String {
    let valign = if c.centered { r#"<w:vAlign w:val="center"/>"# } else { "" };
    format!(r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>{valign}</w:tcPr>{}</w:tc>"#, c.width, paragraphs_or_empty(&c.paragraphs))
}

fn row(r: &Row) -> String {
    let mut pr = String::new();
    if r.cant_split {
        pr += "<w:cantSplit/>";
    }
    if r.header {
        pr += "<w:tblHeader/>";
    }
    let pr = if pr.is_empty() { String::new() } else { format!("<w:trPr>{pr}</w:trPr>") };
    format!("<w:tr>{pr}{}</w:tr>", r.cells.iter().map(cell).collect::<String>())
}

/// A table with no row is not valid WordprocessingML; it is written as one empty paragraph.
fn table(t: &Table) -> String {
    if t.rows.is_empty() {
        return "<w:p/>".to_string();
    }
    let grid: String = t.grid.iter().map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#)).collect();
    format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="0" w:type="auto"/><w:jc w:val="center"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{}</w:tbl>"#,
        t.rows.iter().map(row).collect::<String>()
    )
}

fn validate(doc: &StetDocument) -> Result<(), WordTableError> {
    let bad = |m: String| Err(WordTableError::Invalid(m));
    let mut paras: Vec<&Paragraph> = doc.header.iter().chain(doc.footer.iter()).collect();
    for b in &doc.body {
        match b {
            Block::Paragraph(p) => paras.push(p),
            Block::Table(t) => {
                if t.grid.is_empty() && !t.rows.is_empty() {
                    return bad("a table with rows has no columns".into());
                }
                for (i, r) in t.rows.iter().enumerate() {
                    if r.cells.len() != t.grid.len() {
                        return bad(format!("row {i} has {} cells, the grid has {} columns", r.cells.len(), t.grid.len()));
                    }
                    paras.extend(r.cells.iter().flat_map(|c| c.paragraphs.iter()));
                }
            }
        }
    }
    for p in paras {
        if let Some(st) = &p.style {
            if !PARAGRAPH_STYLES.contains(&st.as_str()) {
                return bad(format!("paragraph style `{st}` is not declared by the STET package"));
            }
        }
    }
    Ok(())
}

fn content_types() -> String {
    format!(
        r#"{DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{CT}.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="{CT}.numbering+xml"/><Override PartName="/word/settings.xml" ContentType="{CT}.settings+xml"/><Override PartName="/word/header1.xml" ContentType="{CT}.header+xml"/><Override PartName="/word/footer1.xml" ContentType="{CT}.footer+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#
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
        r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdS" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="rIdN" Type="{REL}/numbering" Target="numbering.xml"/><Relationship Id="rIdT" Type="{REL}/settings" Target="settings.xml"/><Relationship Id="rIdH1" Type="{REL}/header" Target="header1.xml"/><Relationship Id="rIdF1" Type="{REL}/footer" Target="footer1.xml"/></Relationships>"#
    )
}

fn document(doc: &StetDocument) -> String {
    let body: String = doc
        .body
        .iter()
        .map(|b| match b {
            Block::Paragraph(p) => paragraph(p),
            Block::Table(t) => table(t),
        })
        .collect();
    format!(r#"{DECL}<w:document {W}><w:body>{body}{}</w:body></w:document>"#, sect_pr(&Section { page: doc.page, header_footer: false }))
}

/// python-docx's default template, the parts STET uses: the defaults (the theme's minor font, Cambria 11 pt, 10 pt after, 1.15 lines), Normal, Heading 1 (the major
/// font, Calibri 14 pt bold, blue 365F91, 24 pt before, keep with next), List Bullet (numbering 1), Table Grid (single 0.5 pt borders, no spacing), Header and Footer
/// (centre stop 4680 and right stop 9360, no spacing). The theme fonts are written as the faces they resolve to.
fn styles() -> String {
    let mut s = format!(
        r#"{DECL}<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Cambria" w:hAnsi="Cambria"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#
    );
    s += r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>"#;
    s += r#"<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#;
    s += r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#;
    s += r#"<w:style w:type="numbering" w:default="1" w:styleId="NoList"><w:name w:val="No List"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#;
    s += r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="480" w:after="0"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:b/><w:bCs/><w:color w:val="365F91"/><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr></w:style>"#;
    s += r#"<w:style w:type="paragraph" w:styleId="ListBullet"><w:name w:val="List Bullet"/><w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr><w:contextualSpacing/></w:pPr></w:style>"#;
    s += r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:basedOn w:val="TableNormal"/><w:uiPriority w:val="59"/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tblBorders><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#;
    for (id, name) in [("Header", "header"), ("Footer", "footer")] {
        s += &format!(
            r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:tabs><w:tab w:val="center" w:pos="4680"/><w:tab w:val="right" w:pos="9360"/></w:tabs><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:style>"#
        );
    }
    s + "</w:styles>"
}

/// The one numbering definition the template's List Bullet style points at (`numId` 1, abstract 8: a bullet in Symbol, 0.25 inch hanging indent).
fn numbering() -> String {
    format!(
        r#"{DECL}<w:numbering {W}><w:abstractNum w:abstractNumId="8"><w:nsid w:val="FFFFFF89"/><w:multiLevelType w:val="singleLevel"/><w:tmpl w:val="29761A62"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:pStyle w:val="ListBullet"/><w:lvlText w:val="&#xF0B7;"/><w:lvlJc w:val="left"/><w:pPr><w:tabs><w:tab w:val="num" w:pos="360"/></w:tabs><w:ind w:left="360" w:hanging="360"/></w:pPr><w:rPr><w:rFonts w:ascii="Symbol" w:hAnsi="Symbol" w:hint="default"/></w:rPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="8"/></w:num></w:numbering>"#
    )
}

fn hdr(tag: &str, content: &str) -> String {
    format!("{DECL}<w:{tag} {W}>{content}</w:{tag}>")
}

/// The package's parts in archive order.
pub fn parts(doc: &StetDocument) -> Result<Vec<(String, Vec<u8>)>, WordTableError> {
    validate(doc)?;
    let x = String::into_bytes;
    Ok(vec![
        ("[Content_Types].xml".into(), x(content_types())),
        ("_rels/.rels".into(), x(root_rels())),
        ("docProps/core.xml".into(), x(core(&doc.title))),
        ("word/document.xml".into(), x(document(doc))),
        ("word/_rels/document.xml.rels".into(), x(document_rels())),
        ("word/styles.xml".into(), x(styles())),
        ("word/numbering.xml".into(), x(numbering())),
        ("word/settings.xml".into(), x(python_docx_settings())),
        ("word/header1.xml".into(), x(hdr("hdr", &paragraphs_or_empty(&doc.header)))),
        ("word/footer1.xml".into(), x(hdr("ftr", &paragraphs_or_empty(&doc.footer)))),
    ])
}

/// The document as a docx (a zip archive, every part deflated).
pub fn write(doc: &StetDocument) -> Result<Vec<u8>, WordTableError> {
    Ok(zip_files(&parts(doc)?)?)
}
