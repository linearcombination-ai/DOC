//! The style table: 29 styles, the page and the license text, as `static` data. Port of python/docxgen/profiles_p3.py (`PROPOSED`) and
//! profile_look.py (`LOOK`); the field names and the order of the styles are the Python's, so `serde_json::to_string(&LOOK)` is the dump the golden
//! `tests/golden/look.json` holds. Change a look here and both the docx and the PDF follow.

use serde::Serialize;

/// A line height: `("exact", 15.0)` is 15 pt, `("auto", 1.08)` is 1.08 times the font's.
pub type Line = (&'static str, f64);

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Style {
    pub id: &'static str,
    pub name: &'static str,
    /// `paragraph` or `character`
    pub kind: &'static str,
    pub based_on: Option<&'static str>,
    pub next: Option<&'static str>,
    /// The CSS selector of the PDF side (None: a docx-only style).
    pub css: Option<&'static str>,
    pub font: Option<&'static str>,
    pub size_pt: Option<f64>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub color: Option<&'static str>,
    /// `left`, `center`, `right` or `both`
    pub align: Option<&'static str>,
    pub before_pt: Option<f64>,
    pub after_pt: Option<f64>,
    pub line: Option<Line>,
    pub left_in: Option<f64>,
    pub first_line_in: Option<f64>,
    pub hanging_in: Option<f64>,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub outline: Option<i64>,
    /// `bullet` or `number`
    pub list_kind: Option<&'static str>,
    pub list_left_in: f64,
    pub contextual_spacing: bool,
    /// (alignment, twips)
    pub tabs: &'static [(&'static str, i64)],
    pub q_format: bool,
    pub vert_align: Option<&'static str>,
    pub keep_with_next_default: bool,
}

impl Style {
    pub const DEFAULT: Style = Style {
        id: "",
        name: "",
        kind: "paragraph",
        based_on: Some("Normal"),
        next: None,
        css: None,
        font: None,
        size_pt: None,
        bold: None,
        italic: None,
        underline: None,
        color: None,
        align: None,
        before_pt: None,
        after_pt: None,
        line: None,
        left_in: None,
        first_line_in: None,
        hanging_in: None,
        keep_next: false,
        keep_lines: false,
        outline: None,
        list_kind: None,
        list_left_in: 0.25,
        contextual_spacing: false,
        tabs: &[],
        q_format: true,
        vert_align: None,
        keep_with_next_default: false,
    };
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Page {
    pub width_in: f64,
    pub height_in: f64,
    pub top_in: f64,
    pub bottom_in: f64,
    pub left_in: f64,
    pub right_in: f64,
    pub header_in: f64,
    pub footer_in: f64,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Look {
    pub name: &'static str,
    /// The document default family
    pub font: &'static str,
    pub size_pt: f64,
    pub line: Line,
    pub after_pt: f64,
    pub styles: &'static [Style],
    pub page: Page,
    /// The license block of the front matter: (text, bullet numId or 0). `|` splits a bold lead-in from the rest.
    pub license: &'static [(&'static str, i64)],
}

impl Look {
    pub fn style(&self, id: &str) -> Option<&'static Style> {
        self.styles.iter().find(|s| s.id == id)
    }
}

const BLACK: Option<&str> = Some("000000");
const D: Style = Style::DEFAULT;

pub static LOOK: Look = Look {
    name: "proposed-look",
    font: "Noto Sans",
    size_pt: 12.0,
    line: ("auto", 1.0),
    after_pt: 4.0,
    page: Page { width_in: 210.0 / 25.4, height_in: 297.0 / 25.4, top_in: 1.0, bottom_in: 1.0, left_in: 1.0, right_in: 1.0, header_in: 0.5, footer_in: 0.5 },
    styles: &[
        Style { id: "Normal", name: "Normal", based_on: None, css: Some("p"), ..D },
        Style { id: "Title", name: "Title", next: Some("BodyText"), css: Some("h1.title"), bold: Some(true), color: BLACK, size_pt: Some(16.0), align: Some("center"), before_pt: Some(15.0), after_pt: Some(8.0), keep_next: true, keep_lines: true, ..D },
        Style { id: "Subtitle", name: "Subtitle", based_on: Some("Title"), next: Some("BodyText"), size_pt: Some(14.0), before_pt: Some(12.0), ..D },
        Style { id: "Heading2", name: "heading 2", next: Some("BodyText"), css: Some("h2"), bold: Some(true), color: BLACK, size_pt: Some(13.0), before_pt: Some(8.0), after_pt: Some(0.0), keep_next: true, keep_lines: true, outline: Some(1), ..D },
        Style { id: "Heading3", name: "heading 3", next: Some("BodyText"), css: Some("h3"), bold: Some(true), color: BLACK, size_pt: Some(12.0), before_pt: Some(8.0), after_pt: Some(0.0), keep_next: true, keep_lines: true, outline: Some(2), ..D },
        Style { id: "Heading4", name: "heading 4", next: Some("BodyText"), css: Some("h4"), bold: Some(true), color: BLACK, size_pt: Some(12.0), before_pt: Some(4.0), after_pt: Some(0.0), left_in: Some(0.2), keep_next: true, keep_lines: true, outline: Some(3), ..D },
        Style { id: "Heading5", name: "heading 5", next: Some("BodyText"), css: Some("h5"), bold: Some(true), color: BLACK, size_pt: Some(12.0), before_pt: Some(10.0), after_pt: Some(0.0), keep_next: true, keep_lines: true, outline: Some(4), ..D },
        Style { id: "BodyText", name: "Body Text", first_line_in: Some(0.25), ..D },
        Style { id: "ListBullet", name: "List Bullet", list_kind: Some("bullet"), contextual_spacing: true, q_format: false, ..D },
        Style { id: "ListBullet2", name: "List Bullet 2", list_kind: Some("bullet"), contextual_spacing: true, q_format: false, tabs: &[("clear", 720)], left_in: Some(0.0), first_line_in: Some(0.0), ..D },
        Style { id: "ListNumber", name: "List Number", list_kind: Some("number"), contextual_spacing: true, q_format: false, left_in: Some(0.5), ..D },
        Style { id: "LicenseText", name: "License Text", size_pt: Some(10.0), after_pt: Some(0.0), q_format: false, ..D },
        Style { id: "Header", name: "header", tabs: &[("center", 4513), ("right", 9026)], after_pt: Some(0.0), q_format: false, ..D },
        Style { id: "Footer", name: "footer", tabs: &[("center", 4513), ("right", 9026)], after_pt: Some(0.0), q_format: false, ..D },
        Style { id: "PlainHyperlink", name: "PlainHyperlink", color: BLACK, underline: Some(true), ..D },
        Style { id: "PlainHyperlinkChar0", name: "PlainHyperlinkChar", kind: "character", based_on: Some("DefaultParagraphFont"), color: BLACK, underline: Some(true), ..D },
        // Heading 1: no space before; the extra line above comes from a "Line space" paragraph (the sample's way)
        Style { id: "Heading1", name: "heading 1", next: Some("BodyText"), css: Some("h1.resource-title"), bold: Some(true), color: BLACK, size_pt: Some(16.0), align: Some("center"), before_pt: Some(0.0), after_pt: Some(8.0), keep_next: true, keep_lines: true, outline: Some(0), ..D },
        Style { id: "LineSpace", name: "Line space", css: Some("p.line-space"), line: Some(("exact", 15.0)), after_pt: Some(0.0), ..D },
        Style { id: "IndentedDefinitionText", name: "Indented definition text", css: Some("p.indented"), left_in: Some(0.2), after_pt: Some(4.0), ..D },
        Style { id: "UlbText", name: "ULB Text", css: Some("p.ulb-text"), line: Some(("exact", 15.0)), after_pt: Some(4.0), ..D },
        Style { id: "UlbPoetry1", name: "ULB Poetry 1", css: Some("p.ulb-poetry-1"), line: Some(("exact", 15.0)), after_pt: Some(0.0), ..D },
        Style { id: "UlbPoetry2", name: "ULB Poetry 2", css: Some("p.ulb-poetry-2"), line: Some(("exact", 15.0)), after_pt: Some(0.0), first_line_in: Some(0.5), ..D },
        Style { id: "UlbChapterNumber", name: "ULB Chapter Number", css: Some("p.ulb-chapter-num"), size_pt: Some(31.5), line: Some(("exact", 30.0)), after_pt: Some(0.0), keep_next: true, bold: Some(false), ..D },
        Style { id: "VerseNumber", name: "Verse Number", kind: "character", based_on: Some("DefaultParagraphFont"), css: Some("sup.vn"), vert_align: Some("superscript"), ..D },
        Style { id: "ListNumber2", name: "List Number 2", css: Some("li.num-2"), list_kind: Some("number"), contextual_spacing: true, q_format: false, left_in: Some(0.5), ..D },
        Style { id: "ListNumber3", name: "List Number 3", css: Some("li.num-3"), list_kind: Some("number"), contextual_spacing: true, q_format: false, left_in: Some(0.75), ..D },
        Style { id: "ListBullet3", name: "List Bullet 3", css: Some("li.bullet-3"), list_kind: Some("bullet"), contextual_spacing: true, q_format: false, left_in: Some(0.5), ..D },
        // a footnote or cross reference of a Bible chapter: its note under the text (9 pt, as Python's `.footnotes` 0.75 em) and its caller, in the text and at the head of the note
        Style { id: "NoteText", name: "Note Text", css: Some("p.doc-note"), size_pt: Some(9.0), after_pt: Some(2.0), ..D },
        Style { id: "NoteCaller", name: "Note Caller", kind: "character", based_on: Some("DefaultParagraphFont"), css: Some("sup.doc-note-caller"), vert_align: Some("superscript"), ..D },
    ],
    license: LICENSE,
};

/// The license block (python/docxgen/base_docx.py `LICENSE`).
pub const LICENSE: &[(&str, i64)] = &[
    ("Released under a Creative Commons Attribution-ShareAlike 4.0 International License.", 0),
    ("", 0),
    ("To view a copy of the CC BY-SA 4.0 license visit http://creativecommons.org/licenses/by-sa/4.0/", 0),
    ("", 0),
    ("Below is a human-readable summary of (and not a substitute for) the license.", 0),
    ("You are free to:", 0),
    ("Share|— copy and redistribute the material in any medium or format.", 4),
    ("Adapt|— remix, transform, and build upon the material for any purpose, even commercially.", 4),
    ("The licensor cannot revoke these freedoms as long as you follow the license terms.", 0),
    ("Under the following conditions:", 0),
    ("Attribution|— You must attribute the work as follows: “Original work available at https://BibleInEveryLanguage.org.” Attribution statements in derivative works should not in any way suggest that we endorse you or your use of this work.", 5),
    ("ShareAlike|— If you remix, transform, or build upon the material, you must distribute your contributions under the same license as the original.", 5),
    ("No additional restrictions|— You may not apply legal terms or technological measures that legally restrict others from doing anything the license permits.", 5),
    ("Notices:", 0),
    ("You do not have to comply with the license for elements of the material in the public domain or where your use is permitted by an applicable exception or limitation.", 0),
    ("", 0),
    ("No warranties are given. The license may not give you all of the permissions necessary for your intended use. For example, other rights such as publicity, privacy, or moral rights may limit how you use the material.", 0),
    ("", 0),
];

/// The look as the JSON the `look` op returns (the shape of tests/golden/look.json).
pub fn look_json() -> String {
    serde_json::to_string(&LOOK).unwrap_or_else(|_| "{}".to_string())
}
