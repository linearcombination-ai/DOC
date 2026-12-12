//! STET's typed structures (`stet/domain/model.py`) and the findings the core reports.

use serde::{Deserialize, Serialize};

/// `PassageReferenceDto`: one reference of a word entry, parsed (`stet/domain/parser.py`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassageRefDto {
    pub lang0_code: String,
    pub lang1_code: String,
    /// `""` when the book name was not found (Python's `None` becomes an empty code in the model; no text is looked up for it).
    pub book_code: String,
    pub book_name: String,
    pub chapter_num: i64,
    pub source_reference: String,
    pub target_reference: String,
    pub verse_refs: Vec<String>,
    /// Set for a reference from a marked-up fourth column: the verse text as written, with its `<b>` markup.
    pub source_text_with_bolding: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordEntryDto {
    pub words: Vec<String>,
    pub strongs_numbers: String,
    /// The definition as markdown source (`- ` bullet lines, plain lines), built from the second cell's paragraphs.
    pub definition: String,
    pub passage_ref_dtos: Vec<PassageRefDto>,
    pub bolded_phrases: Vec<String>,
}

/// One verse of a cell (`verse_numbers_shown`): the text of its number (the found verse's own label as the source wrote it), its paragraphs, and what the cell says about it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerseCell {
    /// The text of the verse's number. For a placeholder, the number that was asked for.
    pub number: String,
    pub paragraphs: Vec<String>,
    /// The verse the other language's cell has and this Bible does not: the number and a quiet note, no text (`missing_verse_note`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub missing: bool,
    /// The label (`19-20`) of the bridge whose text this is: a note under the verse names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge: Option<String>,
    /// The verse that was found, `(key, written label)`: two cells with the same one are one verse found by two asked numbers (a bridge asked by each of its members).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<(String, String)>,
}

/// `PassageEntry`: a reference with its verse text in both languages and its occurrence badge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassageEntry {
    pub source_reference: String,
    /// The verse text STET prints, the verse's paragraphs run together (as built nothing between them). For a marked-up reference: the text as written, with its `<b>` markup.
    pub source_text: String,
    pub target_reference: String,
    pub target_text: String,
    /// The paragraphs behind `source_text` (empty for a marked-up reference): DOC's writer keeps the white space at the edges of the sidecar's paragraphs in the
    /// source column (a space before and after each verse, two between poetry lines) and none in the target's; the writer needs the paragraphs to decide.
    #[serde(default)]
    pub source_paragraphs: Vec<String>,
    #[serde(default)]
    pub target_paragraphs: Vec<String>,
    pub source_text_with_bolding: Option<String>,
    /// The badge `(i/n)`: `i`-th time this source reference occurs in the document, of `n` (shown when `n > 1`).
    pub occurrence_index: i64,
    pub occurrence_total: i64,
    /// The labels (`19-20`) of the bridges the source text comes from, when a verse of the reference is part of a bridge and the lookup found it there
    /// (`bridge_aware_lookup`): the cell shows a note naming them. Empty when no text is a bridge's (and for every `as_built` document).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_bridges: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub target_bridges: Vec<String>,
    /// The verses of the source cell, each with its number, when the document prints them (`verse_numbers_shown`; empty otherwise and for a marked-up reference, whose text is the file's own).
    /// The writer prints a number in front of each. `source_paragraphs` stays the flat text of the same verses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_verses: Vec<VerseCell>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub target_verses: Vec<VerseCell>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordEntry {
    pub words: Vec<String>,
    pub strongs_numbers: String,
    /// The definition as HTML (what `mistune.markdown` makes of the definition source).
    pub definition: String,
    pub passage_entries: Vec<PassageEntry>,
    pub bolded_phrases: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    /// The document cannot be made as asked (the job fails).
    Error,
}

/// What the core reports instead of staying silent where DOC's Python is (the platform's rule: findings are the only channel for "what was left out").
/// One per entry of `<key>.findings.json`; `code` is a stable machine name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// Where: the source file's row (`table 1, row 7`) or the reference as the document prints it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

impl Finding {
    pub fn new(code: &str, severity: Severity, message: impl Into<String>) -> Finding {
        Finding { code: code.to_string(), severity, message: message.into(), lang: None, location: None }
    }
    pub fn at(mut self, location: impl Into<String>) -> Finding {
        self.location = Some(location.into());
        self
    }
    pub fn for_lang(mut self, lang: &str) -> Finding {
        self.lang = Some(lang.to_string());
        self
    }
}

/// The request as the browser sends it (`StetDocumentRequest`; the address is not part of the content or of the key).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StetRequest {
    pub lang0_code: String,
    pub lang1_code: String,
    #[serde(default)]
    pub use_increased_line_spacing: bool,
}
