//! The document model: plain data, built by the caller (a shell crate mapping an app's job), written by [`crate::write`]. Every length is in twips (1/20 pt),
//! every font size in half-points, as WordprocessingML has them; converting from EMU or points is the mapping's business.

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabStop {
    pub kind: TabKind,
    pub pos: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paragraph {
    /// A paragraph style id: `Header` or `Footer` (the two this crate declares).
    pub style: Option<String>,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    pub tabs: Vec<TabStop>,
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

/// The body font. The Word look of Passages is python-docx's default template, whose body font is the theme's minor font: Cambria.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fonts {
    pub body: String,
    /// The body size in half-points (`w:sz` of the document defaults).
    pub size_half_points: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// `dc:title` of the package.
    pub title: String,
    pub page: Page,
    pub fonts: Fonts,
    /// The size of the `Header` paragraph style in half-points.
    pub header_size_half_points: u32,
    pub char_styles: Vec<CharStyle>,
    pub header: Vec<Paragraph>,
    pub footer: Vec<Paragraph>,
    pub table: Table,
}
