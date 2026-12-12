//! The document job: everything a STET writer needs, decided by the core, as pure data (the seam to the writer of stage 6). The strings of the source language
//! (header phrase, footer phrase, column headers), the heading of every entry, the definition (as blocks and as the HTML Python's writer is given),
//! the passages with their badges. The writer makes no content decision and reads no clock.

use serde::{Deserialize, Serialize};

use crate::build::BuildOutput;
use crate::compat::Compat;
use crate::markdown::Block;
use crate::model::{PassageEntry, StetRequest, WordEntry};
use crate::pytext::py_strip;
use crate::strings::{label_language, labels_for, StringsError};

pub const JOB_VERSION: u32 = 1;

/// The clock, as plain parts (the core never reads time; the shell passes `now`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NowParts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobEntry {
    /// The heading: `"{w1},{w2} ({strongs})"`, or the words joined (S21: `""` as built, `", "` fixed).
    pub heading: String,
    /// The definition as paragraphs and bullet lists (what the writer maps to Word paragraphs).
    pub definition_blocks: Vec<Block>,
    #[serde(flatten)]
    pub entry: WordEntry,
}


/// The right-to-left layout of a document, decided by the shell from the catalog's `direction` of each language (the core has no catalog). Everything in it is false or
/// empty for a document none of whose languages reads right to left, and it is then left out of the job's JSON: the job, and the document written from it, are what
/// they always were.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RtlLayout {
    /// The language of the document's own words (header, footer, column titles, notices) when it is one of the right-to-left label languages (`ar`, `fa`, `ur`: the
    /// resolved label set's language).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// One entry per column of the table that holds a language's text, in the table's order (STET: the source, then the target; Passages: the first language, then the
    /// second). Empty when no column reads right to left.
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
pub struct StetDocJob {
    pub version: u32,
    pub lang0_code: String,
    pub lang1_code: String,
    pub use_increased_line_spacing: bool,
    pub header_phrase: String,
    /// The composed footer text, `"{footer_phrase} {ISO timestamp}"` (`2026-12-08 09:05:07`: the same in every language, `doc_l10n::iso_timestamp`).
    pub footer_text: String,
    pub footer_phrase: String,
    /// The clock the footer was formatted from (the writer must not read its own).
    pub now: NowParts,
    /// `[Source Reference, Target Reference, Status, OK]` in the source language.
    pub column_headers: [String; 4],
    /// The note of a bridged cell in the source language, `{}` for the bridge's label ("Text of the bridge {}.").
    #[serde(default = "default_bridge_note")]
    pub bridge_note: String,
    /// The quiet note after the number of a verse the other column has and this Bible does not ("not in this Bible"), in the source language's words (`missing_verse_note`).
    /// `None` (and left out of the JSON) unless the set prints missing-verse notes, which is then the job it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_note: Option<String>,
    pub entries: Vec<JobEntry>,
    /// The languages (codes, source first) whose verse column is empty in every passage of the document: no resource, a book that could not be read, or a text
    /// that is empty everywhere. Empty (and left out of the JSON) for a document with verse text in both columns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub empty_verse_languages: Vec<String>,
    /// The notice the writer puts under the header, one sentence per language of [`StetDocJob::empty_verse_languages`], in the label language (English unless an approved
    /// translation exists). Empty for a document with verse text in both columns, which is then the document it always was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verse_notices: Vec<String>,
    /// The line the writer puts in a verse cell that has no text (a passage the source or the target language does not have), in the label language. `None` (and left
    /// out of the JSON) for a document in which every verse cell has text, which is then the document it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_text_note: Option<String>,
    /// With `note_language_in_context` (the product default): the notes of the **target** column, in the target language's words (the fields above are then the **source** column's, in
    /// the source language's); the notice of a language with no verse text is in the language it names. `None` (and left out of the JSON) as built: every note in the source language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_notes: Option<TargetNotes>,
    /// The flags that were on when the job was made (the findings file says too).
    pub compat: Vec<String>,
    /// Right to left: set by the shell after the job is built; absent from the JSON for a document that has none.
    #[serde(default, skip_serializing_if = "RtlLayout::is_none")]
    pub rtl: RtlLayout,
}

/// The notes of the target column of a document that writes each note in the language of its column ([`StetDocJob::target_notes`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetNotes {
    /// The note of a bridged cell, `{}` for the bridge's label.
    pub bridge_note: String,
    /// The quiet note after the number of a verse the other column has and this Bible does not; `None` unless the set prints missing-verse notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_note: Option<String>,
    /// The line of a target cell with no text; `None` for a document in which every cell has text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_text_note: Option<String>,
}

fn default_bridge_note() -> String {
    doc_l10n::bridge_note_template().to_string()
}

/// The languages whose verse column is empty in every passage of `entries`, source first, each with the number of verse cells that are empty (every passage of that
/// column). A column counts as empty when no passage of the document has text in it: a source passage with marked-up text from the Word file has text, so it is not
/// empty. A document with no passage has no empty column to speak of. When both columns are the same language it is named once.
pub fn empty_verse_columns(entries: &[JobEntry], lang0: &str, lang1: &str) -> Vec<(String, usize)> {
    let passages: Vec<&PassageEntry> = entries.iter().flat_map(|e| e.entry.passage_entries.iter()).collect();
    let mut out: Vec<(String, usize)> = Vec::new();
    if passages.is_empty() {
        return out;
    }
    if !passages.iter().any(|p| source_has_text(p)) {
        out.push((lang0.to_string(), passages.len()));
    }
    if !passages.iter().any(|p| target_has_text(p)) && !out.iter().any(|(l, _)| l == lang1) {
        out.push((lang1.to_string(), passages.len()));
    }
    out
}

fn has_text(paragraphs: &[String]) -> bool {
    paragraphs.iter().any(|p| !py_strip(p).is_empty())
}

/// Whether the source cell of a passage has text (a source passage with marked-up text from the Word file has text).
pub fn source_has_text(p: &PassageEntry) -> bool {
    has_text(&p.source_paragraphs) || p.source_text_with_bolding.as_deref().is_some_and(|m| !m.is_empty())
}

/// Whether the target cell of a passage has text.
pub fn target_has_text(p: &PassageEntry) -> bool {
    has_text(&p.target_paragraphs)
}

/// The heading of an entry: its words and, when it has one, its Strong's number in parentheses. As built the words are joined by `,` with a Strong's number and by nothing
/// without one (`loveloved`); with `heading_separator` (S21) they are joined by a comma and a space in both cases (`love, loved`).
pub fn heading(entry: &WordEntry, compat: &Compat) -> String {
    let words = if compat.heading_separator {
        entry.words.join(", ")
    } else if entry.strongs_numbers.is_empty() {
        entry.words.concat()
    } else {
        entry.words.join(",")
    };
    if entry.strongs_numbers.is_empty() {
        words
    } else {
        format!("{words} ({})", entry.strongs_numbers)
    }
}

/// The job for a request. `Err` is DOC's `KeyError` for a source language STET has no strings for.
pub fn build_job(req: &StetRequest, built: BuildOutput, now: &NowParts, compat: &Compat) -> Result<StetDocJob, StringsError> {
    build_job_with(&doc_l10n::Labeler::shipped(), req, built, now, compat)
}

/// [`build_job`] with the labeler that resolves the label language (a STET document's words follow its source language: [`label_language`]).
pub fn build_job_with(labeler: &doc_l10n::Labeler, req: &StetRequest, built: BuildOutput, now: &NowParts, compat: &Compat) -> Result<StetDocJob, StringsError> {
    build_job_named(labeler, req, built, now, compat, &|_| None)
}

/// [`build_job_with`] with the names the notice gives a language with no verse text: `name(code)` is its display name (`Gujarati`), or `None` for the code alone.
pub fn build_job_named(labeler: &doc_l10n::Labeler, req: &StetRequest, built: BuildOutput, now: &NowParts, compat: &Compat, name: &dyn Fn(&str) -> Option<String>) -> Result<StetDocJob, StringsError> {
    let s = labels_for(labeler, label_language(req))?;
    let entries: Vec<JobEntry> = built.entries.into_iter().zip(built.definition_blocks).map(|(entry, definition_blocks)| JobEntry { heading: heading(&entry, compat), definition_blocks, entry }).collect();
    let empty = empty_verse_columns(&entries, &req.lang0_code, &req.lang1_code);
    // a verse cell with no text says so (the whole column's notice is above the table; a cell of a column that has text elsewhere has only this line)
    let any_cell_without_text = entries.iter().flat_map(|e| e.entry.passage_entries.iter()).any(|p| !source_has_text(p) || !target_has_text(p));
    // with `note_language_in_context` each note is in the language of its column: the source column's in the source language, the target column's in the target language, and the notice
    // of a language with no verse text in the language it names (the shared resolver, `doc_l10n::Labeler::note_words`); the header, footer and column titles stay in the source language
    let notes = compat.note_language_in_context.then(|| crate::strings::document_notes(labeler, req));
    let (source_notes, target_notes) = match &notes {
        Some(n) => (n.columns.first(), n.columns.get(1)),
        None => (None, None),
    };
    let no_text_note = any_cell_without_text.then(|| source_notes.map_or_else(|| s.no_passage_note.clone(), doc_l10n::ColumnNotes::no_passage_text));
    let verse_notices = empty
        .iter()
        .map(|(lang, _)| {
            let shown = match name(lang) {
                Some(n) if !n.is_empty() && n != *lang => format!("{n} ({lang})"),
                _ => lang.clone(),
            };
            match (source_notes, target_notes) {
                (Some(src), Some(tgt)) => (if *lang == req.lang0_code { src } else { tgt }).no_verse_text(&shown),
                _ => s.no_verse_note.replace("{}", &shown),
            }
        })
        .collect();
    Ok(StetDocJob {
        version: JOB_VERSION,
        lang0_code: req.lang0_code.clone(),
        lang1_code: req.lang1_code.clone(),
        use_increased_line_spacing: req.use_increased_line_spacing,
        header_phrase: s.header.clone(),
        footer_text: format!("{} {}", s.footer, doc_l10n::iso_timestamp(now.year, now.month, now.day, now.hour, now.minute, now.second)),
        footer_phrase: s.footer.clone(),
        now: *now,
        column_headers: s.columns.clone(),
        bridge_note: source_notes.map_or_else(|| s.bridge_note.clone(), doc_l10n::ColumnNotes::bridge_template),
        missing_note: compat.missing_verse_note.then(|| source_notes.map_or_else(|| s.missing_note.clone(), doc_l10n::ColumnNotes::verse_missing_text)),
        entries,
        empty_verse_languages: empty.into_iter().map(|(l, _)| l).collect(),
        verse_notices,
        no_text_note,
        target_notes: target_notes.map(|t| TargetNotes {
            bridge_note: t.bridge_template(),
            missing_note: compat.missing_verse_note.then(|| t.verse_missing_text()),
            no_text_note: any_cell_without_text.then(|| t.no_passage_text()),
        }),
        compat: compat.on().into_iter().map(str::to_string).collect(),
        rtl: RtlLayout::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_footer_time_is_iso_in_every_language() {
        let now = NowParts { year: 2026, month: 11, day: 6, hour: 9, minute: 5, second: 7 };
        assert_eq!(doc_l10n::iso_timestamp(now.year, now.month, now.day, now.hour, now.minute, now.second), "2026-11-06 09:05:07");
    }

    fn passage(source: &[&str], target: &[&str], marked: Option<&str>) -> PassageEntry {
        let own = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        PassageEntry {
            source_reference: "Mark 1:1".into(),
            source_text: source.concat(),
            target_reference: "Marcos 1:1".into(),
            target_text: target.concat(),
            source_paragraphs: own(source),
            target_paragraphs: own(target),
            source_text_with_bolding: marked.map(str::to_string),
            occurrence_index: 1,
            occurrence_total: 1,
            source_bridges: Vec::new(),
            target_bridges: Vec::new(),
            source_verses: Vec::new(),
            target_verses: Vec::new(),
        }
    }

    fn entries(passages: Vec<PassageEntry>) -> Vec<JobEntry> {
        vec![JobEntry { heading: "w".into(), definition_blocks: Vec::new(), entry: WordEntry { words: vec!["w".into()], passage_entries: passages, ..WordEntry::default() } }]
    }

    /// A column is empty only when no passage of the document has text in it; a column with some empty cells is not (the findings say which), and neither is a
    /// document with no passage at all.
    #[test]
    fn a_column_is_empty_only_when_every_cell_of_it_is() {
        let full = entries(vec![passage(&["a"], &["b"], None), passage(&["c"], &["d"], None)]);
        assert!(empty_verse_columns(&full, "gu", "en").is_empty(), "text in both columns: no notice");
        let partly = entries(vec![passage(&["a"], &["b"], None), passage(&[], &[], None), passage(&["  "], &["d"], None)]);
        assert!(empty_verse_columns(&partly, "gu", "en").is_empty(), "some cells empty in a filled column: no notice");
        let target_empty = entries(vec![passage(&["a"], &[], None), passage(&["c"], &[" "], None)]);
        assert_eq!(empty_verse_columns(&target_empty, "gu", "en"), vec![("en".to_string(), 2)], "blank text is no text");
        let source_empty = entries(vec![passage(&[], &["b"], None), passage(&[], &["d"], None), passage(&[], &["e"], None)]);
        assert_eq!(empty_verse_columns(&source_empty, "gu", "en"), vec![("gu".to_string(), 3)]);
        let both = entries(vec![passage(&[], &[], None)]);
        assert_eq!(empty_verse_columns(&both, "gu", "en"), vec![("gu".to_string(), 1), ("en".to_string(), 1)], "the source is named first");
        assert_eq!(empty_verse_columns(&both, "en", "en"), vec![("en".to_string(), 1)], "one language in both columns is named once");
        let marked = entries(vec![passage(&[], &["b"], Some("<b>God</b>"))]);
        assert!(empty_verse_columns(&marked, "gu", "en").is_empty(), "a marked-up reference carries its text from the Word file");
        assert!(empty_verse_columns(&entries(Vec::new()), "gu", "en").is_empty() && empty_verse_columns(&[], "gu", "en").is_empty(), "no passage, no empty column");
    }

    /// The message is in the catalog, parses, and the notice reads it: the language's name in English words, `{}` in the template; the label languages that have no
    /// approved translation of it (all of them) write English, and a document whose columns are both full carries nothing.
    #[test]
    fn the_notice_is_a_catalog_message_in_english_for_every_label_language() {
        // `fmt` answers with the id itself when the message does not exist or does not format: this is the sentence, so it exists and parses
        assert_eq!(doc_l10n::fmt("common_stet_no_verse_text", &[("language", "Gujarati (gu)".into())]), "No Bible text is available for Gujarati (gu) in the source catalog, so its verse cells are empty.");
        assert_eq!(doc_l10n::fmt("common_stet_no_verse_text", &[("language", "{}".into())]), "No Bible text is available for {} in the source catalog, so its verse cells are empty.");
        let built = |lang0: &str| {
            let req = StetRequest { lang0_code: lang0.into(), lang1_code: "en".into(), use_increased_line_spacing: false };
            let b = BuildOutput { entries: entries(vec![passage(&["a"], &[], None)]).into_iter().map(|j| j.entry).collect(), definition_blocks: vec![Vec::new()], findings: Vec::new() };
            let now = NowParts { year: 2026, month: 12, day: 4, hour: 0, minute: 0, second: 0 };
            build_job_named(&doc_l10n::Labeler::shipped(), &req, b, &now, &Compat::as_built(), &|c| (c == "en").then(|| "English".to_string())).unwrap()
        };
        for lang0 in ["en", "es-419", "gu"] {
            let job = built(lang0);
            assert_eq!(job.verse_notices, vec!["No Bible text is available for English (en) in the source catalog, so its verse cells are empty.".to_string()], "{lang0}: English words");
            assert_eq!(job.empty_verse_languages, vec!["en".to_string()]);
        }
        // a name that is the code itself, or none, is the code alone
        let req = StetRequest { lang0_code: "en".into(), lang1_code: "en".into(), use_increased_line_spacing: false };
        let b = BuildOutput { entries: entries(vec![passage(&[], &[], None)]).into_iter().map(|j| j.entry).collect(), definition_blocks: vec![Vec::new()], findings: Vec::new() };
        let now = NowParts { year: 2026, month: 12, day: 4, hour: 0, minute: 0, second: 0 };
        let job = build_job_named(&doc_l10n::Labeler::shipped(), &req, b, &now, &Compat::as_built(), &|_| None).unwrap();
        assert_eq!(job.verse_notices, vec!["No Bible text is available for en in the source catalog, so its verse cells are empty.".to_string()]);
    }

    #[test]
    fn headings() {
        let e = |w: &[&str], s: &str| WordEntry { words: w.iter().map(|x| x.to_string()).collect(), strongs_numbers: s.into(), ..WordEntry::default() };
        assert_eq!(heading(&e(&["a", "b"], "G5"), &Compat::as_built()), "a,b (G5)");
        assert_eq!(heading(&e(&["a", "b"], ""), &Compat::as_built()), "ab", "as built the words run together");
        assert_eq!(heading(&e(&["a", "b"], ""), &Compat::fixed()), "a, b");
        // S21: a comma and a space in both cases, so `love, loved` whether or not the entry has Strong's numbers
        assert_eq!(heading(&e(&["love", "loved"], ""), &Compat::fixed()), "love, loved");
        assert_eq!(heading(&e(&["love", "loved"], "G25"), &Compat::fixed()), "love, loved (G25)");
        assert_eq!(heading(&e(&["love"], ""), &Compat::fixed()), "love");
        assert_eq!(heading(&e(&["love"], "G25"), &Compat::fixed()), "love (G25)");
        assert_eq!(heading(&e(&["love", "loved"], ""), &Compat::product()), "love, loved", "the product default");
    }
}
