//! Serialisation of paragraphs, runs, cells, rows and the table. Property order follows the WordprocessingML schema (a reader may refuse another order):
//! `pPr`: pStyle, keepNext, keepLines, pageBreakBefore, tabs, bidi; `rPr`: rStyle, i, color, sz, vertAlign, rtl; `tblPr`: bidiVisual, tblW, tblLayout, tblLook.

use doc_docx::base::{escape, escape_attr};

use crate::model::{Cell, Document, Inline, Paragraph, Row, RunProps, Table, TabKind};
use crate::script::{self, LabelLang, ScriptInfo, Slot};
use crate::WordTableError;

/// XML 1.0 forbids most control characters; a verse text that carries one must not make the document unreadable.
pub(crate) fn xml_text(s: &str) -> String {
    let clean: String = s.chars().filter(|c| matches!(*c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')).collect();
    escape(&clean)
}

/// `w:rPr` of a run in schema order. `script` is the script of the run's text when it needs a font of its own (`script.rs`): its `w:rFonts` follows the style,
/// its `w:lang` comes last, and a complex script's italic and size are also written as `iCs` and `szCs` (what Word reads for such text).
fn rpr(p: &RunProps, script: Option<&ScriptInfo>) -> String {
    let complex = script.is_some_and(|s| s.slot == Slot::ComplexScript);
    let mut s = String::new();
    if let Some(st) = &p.style {
        s += &format!(r#"<w:rStyle w:val="{}"/>"#, escape_attr(st));
    }
    if let Some(sc) = script {
        s += &script::rfonts(sc);
    }
    if p.italic {
        s += "<w:i/>";
        if complex {
            s += "<w:iCs/>";
        }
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
    if p.superscript {
        s += r#"<w:vertAlign w:val="superscript"/>"#;
    }
    if p.rtl && !script.is_some_and(script::is_rtl) {
        s += "<w:rtl/>";
    }
    if let Some(sc) = script {
        s += &script::tail(sc);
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
            out += &format!("<w:r>{}<w:br/></w:r>", rpr(props, None));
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
        Inline::Tab(p) => format!("<w:r>{}<w:tab/></w:r>", rpr(p, None)),
        Inline::Field { instr, cached, props } => {
            format!(r#"<w:fldSimple w:instr="{}"><w:r>{}<w:t>{}</w:t></w:r></w:fldSimple>"#, escape_attr(instr), rpr(props, None), xml_text(cached))
        }
    }
}

pub fn paragraph(p: &Paragraph) -> String {
    let mut ppr = String::new();
    if let Some(st) = &p.style {
        ppr += &format!(r#"<w:pStyle w:val="{}"/>"#, escape_attr(st));
    }
    if p.keep_next {
        ppr += "<w:keepNext/>";
    }
    if p.keep_lines {
        ppr += "<w:keepLines/>";
    }
    if p.page_break_before {
        ppr += "<w:pageBreakBefore/>";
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
                format!(r#"<w:tab w:val="{kind}" w:pos="{}"/>"#, t.pos)
            })
            .collect();
        ppr += &format!("<w:tabs>{tabs}</w:tabs>");
    }
    if p.bidi {
        ppr += "<w:bidi/>";
    }
    let ppr = if ppr.is_empty() { String::new() } else { format!("<w:pPr>{ppr}</w:pPr>") };
    let body: String = p.inlines.iter().map(|i| inline(i, p.lang)).collect();
    format!("<w:p>{ppr}{body}</w:p>")
}

/// The paragraphs of a header or footer part: at least one (the schema requires it).
pub fn paragraphs_or_empty(ps: &[Paragraph]) -> String {
    if ps.is_empty() {
        "<w:p/>".to_string()
    } else {
        ps.iter().map(paragraph).collect()
    }
}

fn cell(c: &Cell) -> String {
    format!(r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc>"#, c.width, paragraphs_or_empty(&c.paragraphs))
}

fn row(r: &Row) -> String {
    let pr = if r.cant_split { "<w:trPr><w:cantSplit/></w:trPr>" } else { "" };
    format!("<w:tr>{pr}{}</w:tr>", r.cells.iter().map(cell).collect::<String>())
}

/// The table; a table with no row is not valid WordprocessingML, so it is written as one empty paragraph.
pub fn table(t: &Table) -> String {
    if t.rows.is_empty() {
        return "<w:p/>".to_string();
    }
    let grid: String = t.grid.iter().map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#)).collect();
    format!(
        r#"<w:tbl><w:tblPr>{visual}<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{}</w:tbl>"#,
        t.rows.iter().map(row).collect::<String>(),
        visual = if t.bidi_visual { "<w:bidiVisual/>" } else { "" }
    )
}

/// What cannot be written as a valid document: a row whose cells do not match the grid, an undeclared style.
pub fn validate(doc: &Document) -> Result<(), WordTableError> {
    let bad = |m: String| Err(WordTableError::Invalid(m));
    if doc.table.grid.is_empty() && !doc.table.rows.is_empty() {
        return bad("a table with rows has no columns".into());
    }
    for (i, r) in doc.table.rows.iter().enumerate() {
        if r.cells.len() != doc.table.grid.len() {
            return bad(format!("row {i} has {} cells, the grid has {} columns", r.cells.len(), doc.table.grid.len()));
        }
    }
    let declared = |id: &str| doc.char_styles.iter().any(|s| s.id == id) || doc.look.has_char_style(id);
    let paras = doc.header.iter().chain(doc.footer.iter()).chain(doc.table.rows.iter().flat_map(|r| r.cells.iter().flat_map(|c| c.paragraphs.iter())));
    for p in paras {
        if let Some(st) = &p.style {
            if !doc.look.has_paragraph_style(st) {
                return bad(format!("paragraph style `{st}` is not declared by the look"));
            }
        }
        for i in &p.inlines {
            let props = match i {
                Inline::Text(_, p) | Inline::Tab(p) | Inline::Field { props: p, .. } => p,
            };
            if let Some(s) = &props.style {
                if !declared(s) {
                    return bad(format!("character style `{s}` is not declared"));
                }
            }
        }
    }
    Ok(())
}
