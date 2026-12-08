//! The document model: plain data, built by the caller (a shell crate mapping an app's job), written by [`crate::write`]. Every length is in twips (1/20 pt),
//! every font size in half-points, as WordprocessingML has them; converting from EMU or points is the mapping's business.

use doc_docx::script::LabelLang;

/// Properties of a run. Only what the table documents need; the serialisation writes them in the order the schema requires.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunProps {
    /// A character style id (`w:rStyle`), declared in [`Document::char_styles`].
    pub style: Option<String>,
    pub italic: bool,
    /// `RRGGBB`.
    pub color: Option<String>,
    /// Font size in half-points (`w:sz`).
    pub size_half_points: Option<u32>,
    /// `w:vertAlign` superscript (a verse number).
    pub superscript: bool,
    /// `w:rtl`: the run is itself right to left (a verse number in a right-to-left column: Word 2013 lays a run out by its own direction). Written after `w:vertAlign`; not
    /// written twice when the run's script row already has it.
    pub rtl: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    /// Text; a `\n` is written as a line break (`w:br`).
    Text(String, RunProps),
    Tab(RunProps),
    /// A simple field (`w:fldSimple`) such as `PAGE`, with the text Word shows until it updates the field.
    Field { instr: String, cached: String, props: RunProps },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKind {
    Left,
    Center,
    Right,
    /// `w:val="clear"`: removes the stop the paragraph's style has at this position.
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabStop {
    pub kind: TabKind,
    pub pos: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paragraph {
    /// A paragraph style id the look declares (`Header` or `Footer`, or any style of DOC's look).
    pub style: Option<String>,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    pub tabs: Vec<TabStop>,
    /// `w:bidi`: the paragraph's base direction is right to left (its text starts at the right, its tab stops and its alignment are read from the right). Written
    /// only when true, so a left-to-right document is written exactly as before.
    pub bidi: bool,
    /// The right-to-left language (`ar`, `fa`, `ur`) of the paragraph's text, when it is one of them: its Arabic-script runs carry that language's face and `w:lang`
    /// instead of the table's "Arabic" row (`doc_docx::script::segments_in`). `None` for every other language: the runs are written as they always were.
    pub lang: Option<&'static LabelLang>,
    pub inlines: Vec<Inline>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub width: u32,
    /// A cell with no paragraph is written with one empty paragraph (the schema requires one).
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// `w:trPr/w:cantSplit`: Word keeps the row on one page.
    pub cant_split: bool,
}

/// A borderless, fixed-layout table (no table style: the look is the cell paragraphs').
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// The column widths (`w:tblGrid`).
    pub grid: Vec<u32>,
    pub rows: Vec<Row>,
    /// `w:bidiVisual`: the table's columns run right to left, the first column of the grid at the right margin. Written only when true.
    pub bidi_visual: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharStyle {
    /// `w:styleId` and `w:name`.
    pub id: String,
    pub italic: bool,
    pub color: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub width: u32,
    pub height: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
    pub header: u32,
    pub footer: u32,
}

/// The body font and sizes of the python-docx look (see [`Look::PythonDocx`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fonts {
    pub body: String,
    /// The body size in half-points (`w:sz` of the document defaults).
    pub size_half_points: u32,
}

/// Where the fonts, sizes, paragraph and character styles and the page come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    /// DOC's look (`doc-look`: the table of 29 styles the converged DOC writer reads, the page of "Proposed DOC format.docx"). Passages uses it. Only the
    /// *look* is taken: the table, the keep-together rules and the reference styles are the caller's, and none of DOC's paragraph or interleaving rules apply.
    Doc,
    /// python-docx's default template (Cambria body text, A4 as the caller says): the look the Python Passages output had, kept for a table document that must
    /// not take DOC's (STET, stage 6).
    PythonDocx { page: Page, fonts: Fonts, header_size_half_points: u32 },
}

impl Look {
    /// The page of the look, in twips.
    pub fn page(&self) -> Page {
        match self {
            Look::Doc => {
                let p = &doc_look::table::LOOK.page;
                let tw = |inches: f64| u32::try_from(doc_look::docx::tw(inches)).unwrap_or(0);
                Page { width: tw(p.width_in), height: tw(p.height_in), top: tw(p.top_in), right: tw(p.right_in), bottom: tw(p.bottom_in), left: tw(p.left_in), header: tw(p.header_in), footer: tw(p.footer_in) }
            }
            Look::PythonDocx { page, .. } => *page,
        }
    }

    /// The width between the margins, in twips: what the columns of a table share and where the footer's right tab stop is.
    pub fn usable_width(&self) -> u32 {
        let p = self.page();
        p.width.saturating_sub(p.left).saturating_sub(p.right)
    }

    /// Whether the look declares this paragraph style (`Header` and `Footer` for every look).
    pub fn has_paragraph_style(&self, id: &str) -> bool {
        match self {
            Look::Doc => doc_look::table::LOOK.style(id).is_some_and(|s| s.kind == "paragraph"),
            Look::PythonDocx { .. } => id == "Header" || id == "Footer",
        }
    }

    /// Whether the look itself declares this character style (the caller's own are [`Document::char_styles`]).
    pub fn has_char_style(&self, id: &str) -> bool {
        match self {
            Look::Doc => doc_look::table::LOOK.style(id).is_some_and(|s| s.kind == "character"),
            Look::PythonDocx { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// `dc:title` of the package.
    pub title: String,
    pub look: Look,
    /// Character styles the caller adds to the look's (Passages: the two reference styles).
    pub char_styles: Vec<CharStyle>,
    /// The right-to-left label language of the document (`ar`, `fa`, `ur`), if it has one: the document defaults' `w:lang w:bidi` is its tag (so text typed into the
    /// document is that language's). `None` writes `ar-SA` as always.
    pub label: Option<&'static LabelLang>,
    pub header: Vec<Paragraph>,
    pub footer: Vec<Paragraph>,
    /// Paragraphs above the table, in the body (Passages: the notice for a language with no verse text). Empty for a document that has none, which is then
    /// written as it always was.
    pub notices: Vec<Paragraph>,
    pub table: Table,
}

impl Document {
    pub fn page(&self) -> Page {
        self.look.page()
    }
}
