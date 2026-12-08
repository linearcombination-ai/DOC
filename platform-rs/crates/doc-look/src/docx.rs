//! `word/styles.xml` and `word/numbering.xml` from the table (port of style_table.py `styles_xml`, `numbering_xml`).

use crate::round;
use crate::table::{Look, Style};

/// Inches to twips (Python `round(inches * 1440)`).
pub fn tw(inches: f64) -> i64 {
    round(inches * 1440.0)
}

fn hp(points: f64) -> i64 {
    round(points * 2.0)
}

/// Style ids whose `w:style` carries `w:customStyle` (Word's own names do not).
const CUSTOM_IDS: [&str; 13] = [
    "LicenseText", "PlainHyperlink", "PlainHyperlinkChar0", "UlbText", "IndentedText", "IndentedDefinitionText", "LineSpace", "UlbPoetry1", "UlbPoetry2", "UlbChapterNumber", "VerseNumber", "NoteText",
    "NoteCaller",
];

fn num_id(s: &Style) -> i64 {
    let bullet = s.list_kind == Some("bullet");
    if s.id.ends_with('2') && bullet {
        3
    } else if bullet {
        1
    } else {
        2
    }
}

fn ppr(s: &Style) -> String {
    let mut x = String::new();
    if s.keep_next {
        x += "<w:keepNext/>";
    }
    if s.keep_lines {
        x += "<w:keepLines/>";
    }
    if s.list_kind.is_some() {
        x += &format!(r#"<w:numPr><w:numId w:val="{}"/></w:numPr>"#, num_id(s));
    }
    if !s.tabs.is_empty() {
        x += "<w:tabs>";
        for (a, p) in s.tabs {
            x += &format!(r#"<w:tab w:val="{a}" w:pos="{p}"/>"#);
        }
        x += "</w:tabs>";
    }
    let mut sp = String::new();
    if let Some(b) = s.before_pt {
        sp += &format!(r#" w:before="{}""#, round(b * 20.0));
    }
    if let Some(a) = s.after_pt {
        sp += &format!(r#" w:after="{}""#, round(a * 20.0));
    }
    if let Some((rule, v)) = s.line {
        let n = if rule != "auto" { round(v * 20.0) } else { round(v * 240.0) };
        sp += &format!(r#" w:line="{n}" w:lineRule="{rule}""#);
    }
    if !sp.is_empty() {
        x += &format!("<w:spacing{sp}/>");
    }
    let mut ind = String::new();
    if let Some(v) = s.left_in {
        ind += &format!(r#" w:left="{}""#, tw(v));
    }
    if let Some(v) = s.first_line_in {
        ind += &format!(r#" w:firstLine="{}""#, tw(v));
    }
    if let Some(v) = s.hanging_in {
        ind += &format!(r#" w:hanging="{}""#, tw(v));
    }
    if !ind.is_empty() {
        x += &format!("<w:ind{ind}/>");
    }
    if s.contextual_spacing {
        x += "<w:contextualSpacing/>";
    }
    if let Some(a) = s.align {
        x += &format!(r#"<w:jc w:val="{a}"/>"#);
    }
    if let Some(o) = s.outline {
        x += &format!(r#"<w:outlineLvl w:val="{o}"/>"#);
    }
    if x.is_empty() {
        String::new()
    } else {
        format!("<w:pPr>{x}</w:pPr>")
    }
}

fn rpr(s: &Style) -> String {
    let mut x = String::new();
    if let Some(f) = s.font.filter(|f| !f.is_empty()) {
        x += &format!(r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/>"#);
    }
    if let Some(b) = s.bold {
        x += if b { "<w:b/><w:bCs/>" } else { r#"<w:b w:val="0"/><w:bCs w:val="0"/>"# };
    }
    if let Some(i) = s.italic {
        x += if i { "<w:i/><w:iCs/>" } else { r#"<w:i w:val="0"/><w:iCs w:val="0"/>"# };
    }
    if let Some(c) = s.color.filter(|c| !c.is_empty()) {
        x += &format!(r#"<w:color w:val="{c}"/>"#);
    }
    if let Some(z) = s.size_pt {
        x += &format!(r#"<w:sz w:val="{0}"/><w:szCs w:val="{0}"/>"#, hp(z));
    }
    if s.underline == Some(true) {
        x += r#"<w:u w:val="single"/>"#;
    }
    if let Some(v) = s.vert_align.filter(|v| !v.is_empty()) {
        x += &format!(r#"<w:vertAlign w:val="{v}"/>"#);
    }
    if x.is_empty() {
        String::new()
    } else {
        format!("<w:rPr>{x}</w:rPr>")
    }
}

pub fn styles_xml(p: &Look) -> String {
    styles_xml_for(p, None)
}

/// `styles.xml` for a document whose complex-script language is `bidi_lang` (`w:lang w:bidi` of the document defaults: `fa-IR`, `ur-PK`, `ar`), so text typed or pasted into
/// it and every run with no language of its own is that language's. `None` writes the table's default (`ar-SA`), exactly [`styles_xml`].
pub fn styles_xml_for(p: &Look, bidi_lang: Option<&str>) -> String {
    let bidi = bidi_lang.unwrap_or("ar-SA").replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    let w = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
    let mut out = format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {w}>"#);
    out += &format!(
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="{bidi}"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="{after}" w:line="{line}" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        f = p.font,
        sz = hp(p.size_pt),
        after = round(p.after_pt * 20.0),
        line = round(p.line.1 * 240.0)
    );
    out += r#"<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style><w:style w:type="numbering" w:default="1" w:styleId="NoList"><w:name w:val="No List"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#;
    for s in p.styles {
        let default = if s.id == "Normal" { r#" w:default="1""# } else { "" };
        let custom = if CUSTOM_IDS.contains(&s.id) { r#" w:customStyle="1""# } else { "" };
        out += &format!(r#"<w:style w:type="{}"{default}{custom} w:styleId="{}"><w:name w:val="{}"/>"#, s.kind, s.id, s.name);
        if let Some(b) = s.based_on.filter(|b| !b.is_empty() && s.id != "Normal") {
            out += &format!(r#"<w:basedOn w:val="{b}"/>"#);
        }
        if let Some(n) = s.next.filter(|n| !n.is_empty()) {
            out += &format!(r#"<w:next w:val="{n}"/>"#);
        }
        if s.q_format {
            out += "<w:qFormat/>";
        }
        out += &ppr(s);
        out += &rpr(s);
        out += "</w:style>";
    }
    out += "</w:styles>";
    out
}

/// Four abstract definitions (bullet, number, bullet 2, an unstyled bullet) and the `w:num`s that point at them; the generator appends one more `w:num`
/// per `<ol>` so a numbered list restarts at 1.
pub fn numbering_xml() -> String {
    let w = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
    let lvl = |fmt: &str, text: &str, left: i64, style: &str, font: &str| -> String {
        let rpr = if font.is_empty() { String::new() } else { format!(r#"<w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:hint="default"/></w:rPr>"#) };
        let st = if style.is_empty() { String::new() } else { format!(r#"<w:pStyle w:val="{style}"/>"#) };
        format!(r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="{fmt}"/>{st}<w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{left}" w:hanging="360"/></w:pPr>{rpr}</w:lvl>"#)
    };
    // the Symbol-font bullet character (U+F0B7, a private-use code point Word draws as a round bullet)
    let bullet = "\u{f0b7}";
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering {w}><w:abstractNum w:abstractNumId="0"><w:nsid w:val="5A000000"/><w:multiLevelType w:val="singleLevel"/>{a}</w:abstractNum><w:abstractNum w:abstractNumId="1"><w:nsid w:val="5A000001"/><w:multiLevelType w:val="singleLevel"/>{b}</w:abstractNum><w:abstractNum w:abstractNumId="2"><w:nsid w:val="5A000002"/><w:multiLevelType w:val="singleLevel"/>{c}</w:abstractNum><w:abstractNum w:abstractNumId="3"><w:nsid w:val="5A000003"/><w:multiLevelType w:val="singleLevel"/>{d}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="3"><w:abstractNumId w:val="2"/></w:num><w:num w:numId="4"><w:abstractNumId w:val="3"/></w:num><w:num w:numId="5"><w:abstractNumId w:val="3"/></w:num></w:numbering>"#,
        a = lvl("bullet", bullet, 360, "ListBullet", "Symbol"),
        b = lvl("decimal", "%1.", 360, "ListNumber", ""),
        c = lvl("bullet", bullet, 720, "ListBullet2", "Symbol"),
        d = lvl("bullet", bullet, 720, "", "Symbol"),
    )
}
