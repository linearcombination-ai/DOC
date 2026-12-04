//! The document job: everything a STET writer needs, decided by the core, as pure data (the seam to the writer of stage 6). The strings of the source language
//! (header phrase, footer phrase, date format, column headers), the heading of every entry, the definition (as blocks and as the HTML Python's writer is given),
//! the passages with their badges. The writer makes no content decision and reads no clock.

use serde::{Deserialize, Serialize};

use crate::build::BuildOutput;
use crate::compat::Compat;
use crate::markdown::Block;
use crate::model::{StetRequest, WordEntry};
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

/// `datetime.strftime` for the directives STET's date formats use.
pub fn strftime(fmt: &str, now: &NowParts) -> String {
    let mut out = String::new();
    let mut chars = fmt.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('d') => out.push_str(&format!("{:02}", now.day)),
            Some('m') => out.push_str(&format!("{:02}", now.month)),
            Some('Y') => out.push_str(&format!("{:04}", now.year)),
            Some('H') => out.push_str(&format!("{:02}", now.hour)),
            Some('M') => out.push_str(&format!("{:02}", now.minute)),
            Some('S') => out.push_str(&format!("{:02}", now.second)),
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StetDocJob {
    pub version: u32,
    pub lang0_code: String,
    pub lang1_code: String,
    pub use_increased_line_spacing: bool,
    pub header_phrase: String,
    /// The composed footer text, `"{footer_phrase} {formatted date}"`.
    pub footer_text: String,
    pub footer_phrase: String,
    pub date_format: String,
    /// The clock the footer was formatted from (the writer must not read its own).
    pub now: NowParts,
    /// `[Source Reference, Target Reference, Status, OK]` in the source language.
    pub column_headers: [String; 4],
    /// The note of a bridged cell in the source language, `{}` for the bridge's label ("Text of the bridge {}.").
    #[serde(default = "default_bridge_note")]
    pub bridge_note: String,
    pub entries: Vec<JobEntry>,
    /// The flags that were on when the job was made (the findings file says too).
    pub compat: Vec<String>,
}

fn default_bridge_note() -> String {
    doc_l10n::bridge_note_template().to_string()
}

pub fn heading(entry: &WordEntry, compat: &Compat) -> String {
    if !entry.strongs_numbers.is_empty() {
        format!("{} ({})", entry.words.join(","), entry.strongs_numbers)
    } else if compat.heading_separator {
        entry.words.join(", ")
    } else {
        entry.words.concat()
    }
}

/// The job for a request. `Err` is DOC's `KeyError` for a source language STET has no strings for.
pub fn build_job(req: &StetRequest, built: BuildOutput, now: &NowParts, compat: &Compat) -> Result<StetDocJob, StringsError> {
    build_job_with(&doc_l10n::Labeler::shipped(), req, built, now, compat)
}

/// [`build_job`] with the labeler that resolves the label language (a STET document's words follow its source language: [`label_language`]).
pub fn build_job_with(labeler: &doc_l10n::Labeler, req: &StetRequest, built: BuildOutput, now: &NowParts, compat: &Compat) -> Result<StetDocJob, StringsError> {
    let s = labels_for(labeler, label_language(req))?;
    let entries = built.entries.into_iter().zip(built.definition_blocks).map(|(entry, definition_blocks)| JobEntry { heading: heading(&entry, compat), definition_blocks, entry }).collect();
    Ok(StetDocJob {
        version: JOB_VERSION,
        lang0_code: req.lang0_code.clone(),
        lang1_code: req.lang1_code.clone(),
        use_increased_line_spacing: req.use_increased_line_spacing,
        header_phrase: s.header.clone(),
        footer_text: format!("{} {}", s.footer, strftime(&s.date_format, now)),
        footer_phrase: s.footer.clone(),
        date_format: s.date_format.clone(),
        now: *now,
        column_headers: s.columns.clone(),
        bridge_note: s.bridge_note.clone(),
        entries,
        compat: compat.on().into_iter().map(str::to_string).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strftime_directives() {
        let now = NowParts { year: 2026, month: 11, day: 26, hour: 9, minute: 5, second: 7 };
        assert_eq!(strftime("%m/%d/%Y %H:%M:%S", &now), "11/26/2026 09:05:07");
        assert_eq!(strftime("%d.%m.%Y 100%%", &now), "26.11.2026 100%");
    }

    #[test]
    fn headings() {
        let e = |w: &[&str], s: &str| WordEntry { words: w.iter().map(|x| x.to_string()).collect(), strongs_numbers: s.into(), ..WordEntry::default() };
        assert_eq!(heading(&e(&["a", "b"], "G5"), &Compat::as_built()), "a,b (G5)");
        assert_eq!(heading(&e(&["a", "b"], ""), &Compat::as_built()), "ab", "as built the words run together");
        assert_eq!(heading(&e(&["a", "b"], ""), &Compat::fixed()), "a, b");
    }
}
