//! The document job (the seam to the writer): everything the Passages docx writer needs, decided by the core, as pure data. **Paragraphs, not HTML**: a
//! cell is a list of paragraphs, each a list of runs (the verse number as a superscript marker, text, the bridge note), and the keep-together plan is
//! computed over those same paragraphs.

use serde::{Deserialize, Serialize};

use crate::build::{bridge_note_with, Built, Passage, Row};
use crate::labels::DocLabels;
use crate::compat::Compat;
use crate::model::PassagesRequest;
use crate::planner::{column_widths_on, plan_row_on, Page, RowPlan};

pub const JOB_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NowParts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// One run of a cell paragraph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "text", rename_all = "snake_case")]
pub enum Run {
    /// A verse number (superscript, character style `versemarker` as in DOC's HTML).
    Marker(String),
    Text(String),
    /// The note under a verse that is a bridge's text (italic).
    Note(String),
}

impl Run {
    pub fn text(&self) -> &str {
        match self {
            Run::Marker(t) | Run::Text(t) | Run::Note(t) => t,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobParagraph {
    pub runs: Vec<Run>,
}

impl JobParagraph {
    /// What the planner measures and Word shows: the text of all runs.
    pub fn len(&self) -> usize {
        self.runs.iter().map(|r| r.text().chars().count()).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobCell {
    pub reference_text: String,
    pub is_available: bool,
    /// The passage's paragraphs after the reference line (none when the passage is not available).
    pub paragraphs: Vec<JobParagraph>,
    /// The quiet line under the reference of a passage that was asked for as available and has no text (a book the language's text does not have, a verse it does not
    /// have, a language with no Bible text in the catalog), in the label language of the cell's column. `None` (and left out of the JSON) for every other cell, which is
    /// then the cell it always was: a document with text in every cell has no such line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_text_note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRow {
    /// One entry per column; `None` is an empty cell (a passage with no counterpart in the other language).
    pub cells: Vec<Option<JobCell>>,
    pub plan: RowPlan,
}


/// The right-to-left layout of a document, decided by the shell from the catalog's `direction` of each language (the core has no catalog). Everything in it is false or
/// empty for a document none of whose languages reads right to left, and it is then left out of the job's JSON: the job, and the document written from it, are what
/// they always were.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RtlLayout {
    /// The language of the document's own words (header, footer, column titles, notices) when it is one of the right-to-left label languages (`ar`, `fa`, `ur`: the
    /// first language's resolved label set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// One entry per column of the table that holds a language's text, in the table's order (Passages: the first language, then the second). Empty when no column reads right to left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<RtlColumn>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RtlColumn {
    /// The language code of the column.
    pub lang: String,
    /// Whether the language reads right to left.
    pub rtl: bool,
}

impl RtlLayout {
    pub fn is_none(&self) -> bool {
        self.label.is_none() && self.columns.iter().all(|c| !c.rtl)
    }

    /// Whether column `i` reads right to left.
    pub fn column_rtl(&self, i: usize) -> bool {
        self.columns.get(i).is_some_and(|c| c.rtl)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassagesDocJob {
    pub version: u32,
    /// The document's title (the file's properties) when its labels are not English; `None` is "Passages", as it always was (not written to the job file then).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_text: Option<String>,
    pub header_text: String,
    /// `Generated on %Y-%m-%d %H:%M:%S` (English only, as built, register P19).
    pub footer_text: String,
    pub now: NowParts,
    pub has_lang1: bool,
    /// Column widths in EMU.
    pub column_widths: Vec<i64>,
    pub rows: Vec<JobRow>,
    /// The languages (codes, first column first) with no verse text in any cell of their column in the whole document. Empty (and left out of the JSON) for a
    /// document with verse text in every column, which is then the job it always was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub empty_verse_languages: Vec<String>,
    /// The notice the writer puts above the table, one sentence per language of [`PassagesDocJob::empty_verse_languages`], in that language's label set (English
    /// unless an approved translation exists). Empty for a document with verse text in every column.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verse_notices: Vec<String>,
    /// The flags that were on when the job was made (as the findings file says too).
    pub compat: Vec<String>,
    /// Right to left: set by the shell after the job is built; absent from the JSON for a document that has none.
    #[serde(default, skip_serializing_if = "RtlLayout::is_none")]
    pub rtl: RtlLayout,
}

/// The columns of `rows` with no verse text at all: `(column, number of cells)`. A column is empty when it has cells and none of them has a text run (a verse number
/// or a bridge's note is not text; a passage that is not available has no paragraphs); a column with no cell at all (no passage of that language) has nothing to
/// say. A column with some empty cells and some text is not empty.
pub fn empty_verse_columns(rows: &[JobRow], columns: usize) -> Vec<(usize, usize)> {
    (0..columns)
        .filter_map(|col| {
            let cells: Vec<&JobCell> = rows.iter().filter_map(|r| r.cells.get(col).and_then(Option::as_ref)).collect();
            let has_text = cells.iter().any(|c| c.paragraphs.iter().any(|p| p.runs.iter().any(|r| matches!(r, Run::Text(t) if !t.trim().is_empty()))));
            (!cells.is_empty() && !has_text).then_some((col, cells.len()))
        })
        .collect()
}

/// The paragraphs of a passage's cell, the way `html4docx` lays out DOC's concatenated verse spans: every verse starts with its marker in the paragraph
/// the text is in, its first paragraph continues that paragraph, and each further paragraph (a poetry line, a continuation) opens a new one; the next verse
/// carries on in the last paragraph.
pub fn cell_paragraphs(p: &Passage) -> Vec<JobParagraph> {
    cell_paragraphs_with(p, &doc_l10n::LabelSet::english(doc_l10n::Group::Passages))
}

/// [`cell_paragraphs`] with the label set of the cell's language: a bridge's note is in that language. The notes are where DOC's Python-compatible set puts them (after the text, in its line).
pub fn cell_paragraphs_with(p: &Passage, labels: &doc_l10n::LabelSet) -> Vec<JobParagraph> {
    cell_paragraphs_for(p, labels, &Compat::baseline())
}

/// [`cell_paragraphs_with`] under `compat`: a verse prints its number (the found verse's label, with the chapter in front of a new chapter's first verse), a bridge's note stands on a line
/// of its own after the text when `notes_own_line` is on, and a verse the other language has and this Bible does not is its number and a quiet note on a line of its own.
pub fn cell_paragraphs_for(p: &Passage, labels: &doc_l10n::LabelSet, compat: &Compat) -> Vec<JobParagraph> {
    cell_paragraphs_noted(p, labels, None, compat)
}

/// [`cell_paragraphs_for`] with the notes of the cell's column resolved in that column's language (`note_language_in_context`: [`DocLabels::notes_of`]); `None` reads them as built (the bridge
/// note from `labels`, the note of a missing verse in the language of `labels`).
pub fn cell_paragraphs_noted(p: &Passage, labels: &doc_l10n::LabelSet, notes: Option<&doc_l10n::ColumnNotes>, compat: &Compat) -> Vec<JobParagraph> {
    let mut out: Vec<JobParagraph> = Vec::new();
    let mut cur = JobParagraph { runs: Vec::new() };
    for v in &p.verses {
        if v.missing {
            if !cur.is_empty() {
                out.push(std::mem::replace(&mut cur, JobParagraph { runs: Vec::new() }));
            }
            out.push(JobParagraph { runs: vec![Run::Marker(v.number()), Run::Note(format!(" {}", notes.map_or_else(|| doc_l10n::verse_missing_note(&labels.language), doc_l10n::ColumnNotes::verse_missing_text)))] });
            continue;
        }
        cur.runs.push(Run::Marker(v.number()));
        for (i, text) in v.paragraphs.iter().enumerate() {
            if i == 0 {
                cur.runs.push(Run::Text(text.clone()));
            } else {
                out.push(std::mem::replace(&mut cur, JobParagraph { runs: vec![Run::Text(text.clone())] }));
            }
        }
        if let Some((a, b)) = v.bridge {
            let note = match notes {
                Some(n) => format!(" {}", n.bridge_note(&format!("{a}-{b}"))),
                None => bridge_note_with(labels, a, b),
            };
            if compat.notes_own_line {
                out.push(std::mem::replace(&mut cur, JobParagraph { runs: Vec::new() }));
                cur.runs.push(Run::Note(note.trim_start().to_string()));
                out.push(std::mem::replace(&mut cur, JobParagraph { runs: Vec::new() }));
            } else {
                cur.runs.push(Run::Note(note));
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn job_cell(p: &Passage, labels: &doc_l10n::LabelSet, notes: Option<&doc_l10n::ColumnNotes>, compat: &Compat) -> JobCell {
    let paragraphs = if p.is_available { cell_paragraphs_noted(p, labels, notes, compat) } else { Vec::new() };
    // an available passage with nothing to show says so under its reference; one that is not available is already marked (its reference is light grey italic)
    let no_text_note = (p.is_available && !paragraphs.iter().any(|q| q.runs.iter().any(|r| matches!(r, Run::Text(t) if !t.trim().is_empty())))).then(|| notes.map_or_else(|| doc_l10n::no_passage_text_note(&labels.language), doc_l10n::ColumnNotes::no_passage_text));
    JobCell { reference_text: p.localized_reference.clone(), is_available: p.is_available, paragraphs, no_text_note }
}

pub fn build_job(req: &PassagesRequest, built: &Built, now: &NowParts, compat: &Compat) -> PassagesDocJob {
    build_job_on(Page::DOC_LOOK, req, built, now, compat)
}

/// [`build_job`] with the labeler that resolves the label languages (the document's words follow the request's languages: see [`crate::labels`]).
pub fn build_job_with(labeler: &doc_l10n::Labeler, req: &PassagesRequest, built: &Built, now: &NowParts, compat: &Compat) -> PassagesDocJob {
    build_job_labeled(Page::DOC_LOOK, &DocLabels::resolve_with(labeler, req, compat), req, built, now, compat)
}

/// [`build_job`] planned on `page` (the Python oracle's decisions are those of [`Page::PYTHON`]).
pub fn build_job_on(page: Page, req: &PassagesRequest, built: &Built, now: &NowParts, compat: &Compat) -> PassagesDocJob {
    build_job_labeled(page, &DocLabels::resolve_with(&doc_l10n::Labeler::shipped(), req, compat), req, built, now, compat)
}

/// [`build_job_on`] with the label sets of the request resolved.
pub fn build_job_labeled(page: Page, labels: &DocLabels, req: &PassagesRequest, built: &Built, now: &NowParts, compat: &Compat) -> PassagesDocJob {
    let widths = column_widths_on(page, built.has_lang1);
    let rows: Vec<JobRow> = built
        .rows
        .iter()
        .enumerate()
        .map(|(i, Row { lang0, lang1 })| {
            let mut cells = vec![lang0.as_ref().map(|p| job_cell(p, labels.column(0), labels.notes_of(0), compat))];
            if built.has_lang1 {
                cells.push(lang1.as_ref().map(|p| job_cell(p, labels.column(1), labels.notes_of(1), compat)));
            }
            // the lengths the planner sees: the reference line, then the passage's paragraphs
            let lengths: Vec<(usize, Vec<usize>)> = cells
                .iter()
                .enumerate()
                .filter_map(|(col, c)| {
                    c.as_ref().map(|c| {
                        let mut l = vec![c.reference_text.chars().count()];
                        l.extend(c.paragraphs.iter().map(JobParagraph::len));
                        (col, l)
                    })
                })
                .collect();
            let refs: Vec<(usize, &[usize])> = lengths.iter().map(|(c, l)| (*c, l.as_slice())).collect();
            JobRow { plan: plan_row_on(page, &refs, &widths, i), cells }
        })
        .collect();
    // DOC's add_header tests only `if lang1_name:`, independent of whether a second column exists
    let header_text = match &req.lang1_name {
        Some(n1) if !n1.is_empty() => labels.first.fmt("passages_header_pair", &[("first", req.lang0_name.as_str().into()), ("second", n1.as_str().into())]),
        _ => labels.first.fmt("passages_header_single", &[("first", req.lang0_name.as_str().into())]),
    };
    // a language with no verse text in its column: named once (one language in both columns), its notice in its own label set
    let columns = if built.has_lang1 { 2 } else { 1 };
    let mut empty_verse_languages: Vec<String> = Vec::new();
    let mut verse_notices: Vec<String> = Vec::new();
    for (col, _cells) in empty_verse_columns(&rows, columns) {
        let (code, name, set) = if col == 0 { (req.lang0_code.as_str(), Some(req.lang0_name.as_str()), &labels.first) } else { (req.lang1_code.as_deref().unwrap_or(""), req.lang1_name.as_deref(), labels.second.as_ref().unwrap_or(&labels.first)) };
        if !empty_verse_languages.iter().any(|c| c == code) {
            empty_verse_languages.push(code.to_string());
            let shown = doc_l10n::language_shown(name, code);
            verse_notices.push(match labels.notes_of(col) {
                Some(n) => n.no_verse_text(&shown),
                None => doc_l10n::no_verse_text_notice(&set.language, &shown),
            });
        }
    }
    PassagesDocJob {
        version: JOB_VERSION,
        title_text: (!labels.first.is_english()).then(|| labels.first.text("passages_title")),
        header_text,
        footer_text: labels.first.fmt(
            "passages_generated_on",
            &[("timestamp", doc_l10n::iso_timestamp(now.year, now.month, now.day, now.hour, now.minute, now.second).as_str().into())],
        ),
        now: *now,
        has_lang1: built.has_lang1,
        column_widths: widths,
        rows,
        empty_verse_languages,
        verse_notices,
        compat: compat.on().into_iter().map(str::to_string).collect(),
        rtl: RtlLayout::default(),
    }
}
