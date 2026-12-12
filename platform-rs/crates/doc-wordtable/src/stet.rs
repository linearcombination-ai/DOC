//! The STET document: the writer for what DOC's Python makes with python-docx (`stet/domain/document_generator.py`, `stet/utils/docx_utils.py`), in **DOC's look**
//! (the captain's call, round 9, after the Word check of the python-docx look: STET looks like the Passages document and like DOC; `Look::Doc` of `doc-look`, A4, the
//! same `Header`, `Footer` and styles). Its model differs from [`crate::Document`] (Passages): a body of headings, definition paragraphs and many `Table Grid` tables, a
//! header row that repeats, `cantSplit` text rows with a checkbox cell, runs with bold and italic, a header, a footer, a section break and a closing page of ruled lines (a
//! right tab stop with a line leader).
//!
//! Pure, like the rest of the crate: a [`StetDocument`] in, a docx out, no I/O, no clock, no panics on input. Every length is in twips. Properties are written in the order
//! the schema requires. The package takes the container and escaping of `doc-docx`, the styles table, numbering and page of `doc-look`, and from this crate the script
//! fonts (`script.rs`: Gujarati and the other non-Latin scripts get a face Word really has). The table is placed so that its **cell text** starts at the left margin, where
//! the headings and the definitions start (`Table::indent`): the grid's outline stands one cell margin outside it, as in Word 2010's tables.

use doc_docx::base::{escape, escape_attr};
use doc_docx::package::zip_files;

use std::collections::BTreeSet;

use crate::body::xml_text;
use crate::model::{Look, Page, TabKind};
use crate::parts::{CT, DECL, REL, W};
use crate::script::{self, LabelLang, ScriptInfo, Slot};
use crate::WordTableError;

/// `w:rPr` of a run. `bold: Some(false)` is an explicit `<w:b w:val="0"/>` (python-docx writes it for `run.bold = False`; the marked-up source column has it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunProps {
    /// A character style id (`w:rStyle`), declared in the document's styles: DOC's `VerseNumber` for a verse number (superscript, the same style the Passages and DOC documents have).
    pub style: Option<String>,
    pub bold: Option<bool>,
    pub italic: bool,
    /// `RRGGBB`.
    pub color: Option<String>,
    /// Font size in half-points.
    pub size_half_points: Option<u32>,
    /// For the font diagnostic sample only: name this face for the run's script text, marked up in this variant (`diagnostic.rs`). `None` in every real document.
    pub forced_font: Option<ForcedFont>,
    /// The run is itself right to left (`w:rtl`), as a verse number's run is in a right-to-left column (Word 2013 lays a run out by its own direction): a run of only
    /// digits, a space and punctuation (the occurrence badge) has no script that would set it.
    pub rtl: bool,
}

/// The markup variants the font diagnostic compares: which `w:rFonts` slots and which flag a script run carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontMarkup {
    /// Only the script's own slot (`cs` or `eastAsia`), no flag: the stage 7 markup.
    OwnSlotOnly,
    /// All four slots and the hint, no `w:cs` flag.
    AllSlots,
    /// All four slots, the hint and the `w:cs` flag (complex scripts): the markup of round 10.
    AllSlotsAndFlag,
    /// No face named: no `w:rFonts`, the flag and the language (Word picks its own face).
    NoFace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForcedFont {
    pub face: String,
    pub markup: FontMarkup,
}

impl ForcedFont {
    fn rfonts(&self, s: &ScriptInfo) -> String {
        let f = escape_attr(&self.face);
        let hint = match s.slot {
            Slot::ComplexScript => r#" w:hint="cs""#,
            Slot::EastAsian => r#" w:hint="eastAsia""#,
            Slot::HAnsi => "",
        };
        match (self.markup, s.slot) {
            (FontMarkup::NoFace, _) => String::new(),
            (FontMarkup::OwnSlotOnly, Slot::ComplexScript) => format!(r#"<w:rFonts w:cs="{f}"/>"#),
            (FontMarkup::OwnSlotOnly, Slot::EastAsian) => format!(r#"<w:rFonts w:eastAsia="{f}" w:hint="eastAsia"/>"#),
            _ => format!(r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"{hint}/>"#),
        }
    }

    fn tail(&self, s: &ScriptInfo) -> String {
        let cs = matches!(self.markup, FontMarkup::AllSlotsAndFlag | FontMarkup::NoFace) && s.slot == Slot::ComplexScript;
        format!("{}{}{}", if script::is_rtl(s) { "<w:rtl/>" } else { "" }, if cs { "<w:cs/>" } else { "" }, script::lang(s))
    }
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
    /// A paragraph style of DOC's look (`Heading2`, `ListBullet`, `Header`, `Footer`, ...).
    pub style: Option<String>,
    pub tabs: Vec<Tab>,
    pub spacing: Spacing,
    pub align: Option<Align>,
    /// `w:bidi`: the paragraph's base direction is right to left (written after the tabs and before the spacing, as the schema orders them). Only when true.
    pub bidi: bool,
    /// The right-to-left language (`ar`, `fa`, `ur`) of the paragraph's text, when it is one of them: its Arabic-script runs name that language's face and `w:lang`
    /// (`script::segments_in`). `None` writes every run as it always was.
    pub lang: Option<&'static LabelLang>,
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

/// A `Table Grid` table, fixed layout, as wide as its grid (`tblW` dxa), its left edge `indent` twips from the margin (negative: outside it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub indent: i32,
    pub grid: Vec<u32>,
    pub rows: Vec<Row>,
    /// `w:bidiVisual` (after `w:tblStyle`, before `w:tblW`): the columns run right to left, the first column of the grid at the right margin. Only when true.
    /// The indent is symmetric (the outline stands one cell margin outside the text on both sides), so it places the table the same way from either margin.
    pub bidi_visual: bool,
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
    /// The right-to-left label language of the document (`ar`, `fa`, `ur`), if any: the document defaults' `w:lang w:bidi` is its tag. `None` writes `ar-SA`.
    pub label: Option<&'static LabelLang>,
    pub header: Vec<Paragraph>,
    pub footer: Vec<Paragraph>,
    pub body: Vec<Block>,
    /// The page of the last section (the closing page of ruled lines); the earlier sections' pages are their [`Section`]s'.
    pub page: Page,
}

/// `w:rPr` in schema order. `script` is the script of the run's text when it needs a font of its own (`script.rs`): `w:rFonts` first, the `Cs` twins of bold, italic and
/// size for a complex script (what Word reads for such text), `w:rtl` and `w:lang` last.
fn rpr(p: &RunProps, script: Option<&ScriptInfo>) -> String {
    let complex = script.is_some_and(|s| s.slot == Slot::ComplexScript);
    let mut s = String::new();
    if let Some(st) = &p.style {
        s += &format!(r#"<w:rStyle w:val="{}"/>"#, escape_attr(st));
    }
    if let Some(sc) = script {
        s += &match &p.forced_font {
            Some(f) => f.rfonts(sc),
            None => script::rfonts(sc),
        };
    }
    match p.bold {
        Some(true) => s += if complex { "<w:b/><w:bCs/>" } else { "<w:b/>" },
        Some(false) => s += if complex { r#"<w:b w:val="0"/><w:bCs w:val="0"/>"# } else { r#"<w:b w:val="0"/>"# },
        None => {}
    }
    if p.italic {
        s += if complex { "<w:i/><w:iCs/>" } else { "<w:i/>" };
    }
    if let Some(c) = &p.color {
        s += &format!(r#"<w:color w:val="{}"/>"#, escape_attr(c));
    }
    if let Some(sz) = p.size_half_points {
        s += &format!(r#"<w:sz w:val="{sz}"/>"#);
        if complex {
            s += &format!(r#"<w:szCs w:val="{sz}"/>"#);
        }
    }
    if p.rtl && !script.is_some_and(script::is_rtl) {
        s += "<w:rtl/>";
    }
    if let Some(sc) = script {
        s += &match &p.forced_font {
            Some(f) => f.tail(sc),
            None => script::tail(sc),
        };
    }
    if s.is_empty() {
        s
    } else {
        format!("<w:rPr>{s}</w:rPr>")
    }
}

fn run_text(text: &str, props: &RunProps, lang: Option<&'static LabelLang>) -> String {
    let mut out = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out += "<w:r><w:br/></w:r>";
        }
        for seg in script::segments_in(line, lang) {
            out += &format!(r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#, rpr(props, seg.script), xml_text(seg.text));
        }
    }
    out
}

fn inline(i: &Inline, lang: Option<&'static LabelLang>) -> String {
    match i {
        Inline::Text(t, p) => run_text(t, p, lang),
        Inline::Tab => "<w:r><w:tab/></w:r>".to_string(),
        Inline::Break => "<w:r><w:br/></w:r>".to_string(),
        Inline::Field { instr, cached, props } => format!(r#"<w:fldSimple w:instr="{}"><w:r>{}<w:t>{}</w:t></w:r></w:fldSimple>"#, escape_attr(instr), rpr(props, None), xml_text(cached)),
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
    // pPr in schema order: pStyle, tabs, bidi, spacing, jc, sectPr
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
                    TabKind::Clear => "clear",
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
    if p.bidi {
        ppr += "<w:bidi/>";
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
    let body: String = p.inlines.iter().map(|i| inline(i, p.lang)).collect();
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
    let width: u32 = t.grid.iter().sum();
    format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/>{visual}<w:tblW w:w="{width}" w:type="dxa"/><w:tblInd w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{}</w:tbl>"#,
        t.indent,
        t.rows.iter().map(row).collect::<String>(),
        visual = if t.bidi_visual { "<w:bidiVisual/>" } else { "" }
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
            if !Look::Doc.has_paragraph_style(st) {
                return bad(format!("paragraph style `{st}` is not declared by DOC's look"));
            }
        }
    }
    Ok(())
}

fn content_types(fonts: bool) -> String {
    let font_table = if fonts { format!(r#"<Override PartName="/word/fontTable.xml" ContentType="{CT}.fontTable+xml"/>"#) } else { String::new() };
    format!(
        r#"{DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{CT}.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="{CT}.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="{CT}.numbering+xml"/><Override PartName="/word/settings.xml" ContentType="{CT}.settings+xml"/>{font_table}<Override PartName="/word/header1.xml" ContentType="{CT}.header+xml"/><Override PartName="/word/footer1.xml" ContentType="{CT}.footer+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#
    )
}

fn root_rels() -> String {
    format!(
        r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#
    )
}

fn core(title: &str) -> String {
    format!(
        r#"{DECL}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>STET</dc:creator></cp:coreProperties>"#,
        escape(title)
    )
}

fn document_rels(fonts: bool) -> String {
    let font_table = if fonts { format!(r#"<Relationship Id="rIdFT" Type="{REL}/fontTable" Target="fontTable.xml"/>"#) } else { String::new() };
    format!(
        r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdS" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="rIdN" Type="{REL}/numbering" Target="numbering.xml"/><Relationship Id="rIdT" Type="{REL}/settings" Target="settings.xml"/>{font_table}<Relationship Id="rIdH1" Type="{REL}/header" Target="header1.xml"/><Relationship Id="rIdF1" Type="{REL}/footer" Target="footer1.xml"/></Relationships>"#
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

/// DOC's styles table (`doc_look::docx::styles_xml`, the function DOC's own writer calls) and the one table style STET adds: `Table Grid` (single 0.5 pt borders, no
/// paragraph spacing inside the table, 108-twip cell margins).
fn styles(label: Option<&'static LabelLang>) -> String {
    let mut s = doc_look::docx::styles_xml_for(&doc_look::table::LOOK, label.map(|l| l.arabic.lang));
    s.truncate(s.len().saturating_sub("</w:styles>".len()));
    s += r#"<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/><w:basedOn w:val="TableNormal"/><w:uiPriority w:val="59"/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tblBorders><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#;
    s + "</w:styles>"
}

/// DOC's settings (the default tab stop) and Word 2013's layout (compatibility mode 15), the mode in which a table's left edge is where `tblInd` puts it: the text
/// of the first cell then starts at the margin when the indent is one cell margin outside it, in every Word since 2013, whatever mode the file would otherwise open in.
fn settings() -> String {
    format!(
        r#"{DECL}<w:settings {W}><w:defaultTabStop w:val="720"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#
    )
}

/// The faces the text of the document needs for its non-Latin scripts, for the font table.
fn used_fonts(doc: &StetDocument) -> BTreeSet<&'static str> {
    let mut paras: Vec<&Paragraph> = doc.header.iter().chain(doc.footer.iter()).collect();
    for b in &doc.body {
        match b {
            Block::Paragraph(p) => paras.push(p),
            Block::Table(t) => paras.extend(t.rows.iter().flat_map(|r| r.cells.iter().flat_map(|c| c.paragraphs.iter()))),
        }
    }
    let mut used = BTreeSet::new();
    for p in paras {
        for i in &p.inlines {
            if let Inline::Text(t, _) = i {
                used.extend(script::faces_of_in([t.as_str()], p.lang));
            }
        }
    }
    used
}

fn hdr(tag: &str, content: &str) -> String {
    format!("{DECL}<w:{tag} {W}>{content}</w:{tag}>")
}

/// The package's parts in archive order.
pub fn parts(doc: &StetDocument) -> Result<Vec<(String, Vec<u8>)>, WordTableError> {
    validate(doc)?;
    let x = String::into_bytes;
    let font_table = script::font_table(&used_fonts(doc), W, DECL);
    let fonts = font_table.is_some();
    let mut parts = vec![
        ("[Content_Types].xml".into(), x(content_types(fonts))),
        ("_rels/.rels".into(), x(root_rels())),
        ("docProps/core.xml".into(), x(core(&doc.title))),
        ("word/document.xml".into(), x(document(doc))),
        ("word/_rels/document.xml.rels".into(), x(document_rels(fonts))),
        ("word/styles.xml".into(), x(styles(doc.label))),
        ("word/numbering.xml".into(), x(doc_look::docx::numbering_xml())),
        ("word/settings.xml".into(), x(settings())),
    ];
    if let Some(t) = font_table {
        parts.push(("word/fontTable.xml".into(), x(t)));
    }
    parts.push(("word/header1.xml".into(), x(hdr("hdr", &paragraphs_or_empty(&doc.header)))));
    parts.push(("word/footer1.xml".into(), x(hdr("ftr", &paragraphs_or_empty(&doc.footer)))));
    Ok(parts)
}

/// The document as a docx (a zip archive, every part deflated).
pub fn write(doc: &StetDocument) -> Result<Vec<u8>, WordTableError> {
    Ok(zip_files(&parts(doc)?)?)
}
