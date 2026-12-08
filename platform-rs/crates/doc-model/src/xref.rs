//! What a dead cross-reference link is counted as (captain, 2026-12-08): a Translation Notes reference to another note and a Translation Words link in a note are
//! links only when their target is in the document; the others are plain text and are reported as `xref_dead_in_output`, one finding per language and resource
//! type of the target (`tn`, `tw`) with the count and a few samples, never one per link. The readers count the references they could not make a link of
//! (the note is not in the repository, its book is not requested); the interleaver counts the links whose target the finished document lacks.

use crate::model::{Finding, FindingCode, Severity};

/// How many dead links a finding shows as samples.
pub const MAX_SAMPLES: usize = 3;
/// How many characters of a link's text a sample shows.
const SAMPLE_TEXT_CHARS: usize = 60;

/// `...-ch-001-v-005`: the id of a note (the readers' `note_anchor_id`).
pub fn is_note_id(id: &str) -> bool {
    let b = id.as_bytes();
    let n = b.len();
    n > 13 && &b[n - 13..n - 10] == b"-ch" && b[n - 10] == b'-' && b[n - 9..n - 6].iter().all(u8::is_ascii_digit) && &b[n - 6..n - 3] == b"-v-" && b[n - 3..].iter().all(u8::is_ascii_digit)
}

/// The resource type of the target an id names: a note (`tn`) or a Translation Words entry (`tw`).
pub fn target_resource(id: &str) -> &'static str {
    if is_note_id(id) {
        "tn"
    } else {
        "tw"
    }
}

/// The document language an id begins with (`es-419-066-ch-001-v-005` is `es-419`, not `es`): the longest of `langs` followed by a hyphen.
pub fn lang_of_id<'a>(id: &str, langs: &'a [String]) -> Option<&'a str> {
    langs.iter().filter(|l| id.strip_prefix(l.as_str()).is_some_and(|rest| rest.starts_with('-'))).max_by_key(|l| l.len()).map(String::as_str)
}

/// The dead links of a document, counted: one entry per (language, resource type of the target), in the order the first dead link of each is met.
#[derive(Default)]
pub struct Dead {
    entries: Vec<DeadEntry>,
}

struct DeadEntry {
    lang: Option<String>,
    resource: &'static str,
    count: u32,
    samples: Vec<String>,
}

impl Dead {
    pub fn add(&mut self, lang: Option<&str>, resource: &'static str, sample: String) {
        let at = match self.entries.iter().position(|e| e.lang.as_deref() == lang && e.resource == resource) {
            Some(i) => i,
            None => {
                self.entries.push(DeadEntry { lang: lang.map(str::to_string), resource, count: 0, samples: Vec::new() });
                self.entries.len() - 1
            }
        };
        let e = &mut self.entries[at];
        e.count += 1;
        if e.samples.len() < MAX_SAMPLES && !e.samples.contains(&sample) {
            e.samples.push(sample);
        }
    }

    /// The findings: `xref_dead_in_output`, `lang`, `resource`, `count`, `samples`.
    pub fn findings(self) -> Vec<Finding> {
        self.entries
            .into_iter()
            .map(|e| {
                let mut f = Finding::new(FindingCode::XrefDeadInOutput, Severity::Info).resource(e.resource).detail(e.samples.join("; ")).counted(e.count, e.samples);
                if let Some(l) = &e.lang {
                    f = f.lang(l);
                }
                f
            })
            .collect()
    }
}

/// A sample as it reads: the link's text and where it pointed.
pub fn sample(text: &str, target: &str) -> String {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(SAMPLE_TEXT_CHARS).collect();
    format!("{text} ({target})")
}
