//! The words of a note that sits inside one language's text (captain, 2026-12-12, after a hand test of a two-language Passages document: the Spanish part said "not in this Bible"
//! in English).
//!
//! A note inside a language's column or text is written **in the language of that column**: the bridge note (`common_bridge_note`), the quiet note after a verse the other language
//! has and this Bible does not (`common_verse_missing_note`), the line under a passage with no text (`common_no_passage_text`) and the notice for a language with no verse text
//! (`common_stet_no_verse_text`). The document-wide words (title, header, footer, page footer, file properties, STET's column titles) stay in the first language's label set
//! ([`crate::Labeler::resolve`]); this module does not touch them.
//!
//! **The order, per note:** the column's own language (the exact tag), its parent, its approved related gateway language (the chain of [`crate::Store::chain`]: rule C, or the
//! resolver under the approval switch `draft`; so only when the tag and its parent have no words), then the document's first language (the same chain from it), then English.
//! A column in English is in its own language at once and never reads another. **The approval switch is unchanged:** approved text always; a machine draft only under the switch `draft`
//! ([`crate::Approval`]); a draft is never approved by being read.
//!
//! One code path, used by Passages and STET alike ([`Labeler::note_words`], [`Labeler::column_notes`]); each note carries the language whose words answered, the step, and whether the
//! words are a draft, so the document's cache key ([`DocumentNotes::key_suffix`]) and its `labels_used_draft` finding ([`DocumentNotes::findings`]) follow the language and the text
//! of EACH note, not of the label set.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::labeler::Labeler;
use crate::message::{Arg, Message};
use crate::store::{normalize_tag, Step};

/// The four notes that sit inside a column's text, in the order [`ColumnNotes::all`] lists them.
pub const COLUMN_NOTE_IDS: [&str; 4] = ["common_bridge_note", "common_verse_missing_note", "common_no_passage_text", "common_stet_no_verse_text"];

/// Which step of the order of a note answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteStep {
    /// The column's own language (the exact tag, or an English variant asked for as English).
    Own,
    /// A parent of the column's tag (`es-419` asked, `es` answered).
    Parent,
    /// The column's related gateway language.
    Gateway,
    /// The document's first language (or its parent or gateway): the column's language has no words for the note.
    First,
    /// English, the last resort.
    English,
}

/// A way to say, for a language, the ICU source of a note this catalog does not carry as approved text but that the document has always written in that language (STET's bridge
/// note of the twelve languages, `BRIDGE_NOTES`). Read after the approved text and before a machine draft; the language is lower case.
pub type NoteExtra<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The words of one note, resolved: the language that answered, the step, whether the text is a machine draft, and the ICU source to fill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteWords {
    pub id: String,
    /// The language whose words these are (`en` for English).
    pub language: String,
    pub step: NoteStep,
    /// Is the text a machine draft nobody has approved? Only possible under the approval switch `draft`.
    pub draft: bool,
    source: String,
}

impl NoteWords {
    /// The note with its placeholders filled, in its language; the English message when the source cannot be formatted.
    pub fn fmt(&self, args: &[(&str, Arg<'_>)]) -> String {
        Message::new(self.source.as_str()).format(&self.language, args).unwrap_or_else(|_| crate::fmt(&self.id, args))
    }

    /// A note that takes no placeholder.
    pub fn text(&self) -> String {
        self.fmt(&[])
    }

    /// The ICU source of the words (what the cache key hashes).
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn is_english(&self) -> bool {
        self.language == "en"
    }
}

/// Is the tag English (`en`, `en-gb`)? An English column is in its own language.
fn is_english(tag: &str) -> bool {
    tag == "en" || tag.starts_with("en-")
}

impl Labeler {
    /// The words of the note `id` for a column in `column`, in a document whose first language is `first` (both tags as the request gave them; an empty `column` is the first
    /// language): the order is in the module doc. `extra` is read for a language after its approved text and before its draft (see [`NoteExtra`]).
    pub fn note_words(&self, id: &str, column: &str, first: &str, extra: Option<NoteExtra<'_>>) -> NoteWords {
        let store = self.store();
        let english = || NoteWords {
            id: id.to_string(),
            language: "en".to_string(),
            step: NoteStep::English,
            draft: false,
            source: store.english().get(id).map(|e| e.message.source().to_string()).unwrap_or_else(|| id.to_string()),
        };
        let first_tag = normalize_tag(first);
        let own = {
            let c = normalize_tag(column);
            if c.is_empty() {
                first_tag.clone()
            } else {
                c
            }
        };
        if own.is_empty() || is_english(&own) {
            return NoteWords { step: NoteStep::Own, ..english() };
        }
        let read = |lang: &str| -> Option<(String, bool)> {
            if let Some(e) = store.readable_approved(lang, id) {
                return Some((e.message.source().to_string(), false));
            }
            if let Some(source) = extra.and_then(|f| f(lang)) {
                return Some((source, false));
            }
            store.readable_kind(lang, id).map(|(e, draft)| (e.message.source().to_string(), draft))
        };
        let mut tried: BTreeSet<String> = BTreeSet::new();
        let mut steps: Vec<(String, NoteStep)> = Vec::new();
        for (lang, step) in store.chain(&own) {
            steps.push((
                lang,
                match step {
                    Step::Exact => NoteStep::Own,
                    Step::Parent => NoteStep::Parent,
                    Step::Gateway => NoteStep::Gateway,
                    Step::English => NoteStep::English,
                },
            ));
        }
        if !first_tag.is_empty() && !is_english(&first_tag) {
            steps.extend(store.chain(&first_tag).into_iter().map(|(lang, _)| (lang, NoteStep::First)));
        }
        for (lang, step) in steps {
            if lang == "en" || !tried.insert(lang.clone()) {
                continue;
            }
            if let Some((source, draft)) = read(&lang) {
                return NoteWords { id: id.to_string(), language: lang, step, draft, source };
            }
        }
        english()
    }

    /// The four notes of one column ([`COLUMN_NOTE_IDS`]); `bridge_extra` is the [`NoteExtra`] of the bridge note.
    pub fn column_notes(&self, column: &str, first: &str, bridge_extra: Option<NoteExtra<'_>>) -> ColumnNotes {
        let own = |id: &str, extra: Option<NoteExtra<'_>>| self.note_words(id, column, first, extra);
        ColumnNotes {
            column: column.to_string(),
            bridge: own(COLUMN_NOTE_IDS[0], bridge_extra),
            verse_missing: own(COLUMN_NOTE_IDS[1], None),
            no_passage_text: own(COLUMN_NOTE_IDS[2], None),
            no_verse_text: own(COLUMN_NOTE_IDS[3], None),
        }
    }
}

/// The notes of one column of a document, each resolved on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnNotes {
    /// The column's language tag as the request gave it.
    pub column: String,
    pub bridge: NoteWords,
    pub verse_missing: NoteWords,
    pub no_passage_text: NoteWords,
    pub no_verse_text: NoteWords,
}

impl ColumnNotes {
    /// The note of a bridge's text, `label` being the bridge (`3-4`): the sentence alone, no leading space.
    pub fn bridge_note(&self, label: &str) -> String {
        self.bridge.fmt(&[("label", label.into())])
    }

    /// The note of a bridge as a template with `{}` for the label (the form STET's writer takes).
    pub fn bridge_template(&self) -> String {
        self.bridge.fmt(&[("label", "{}".into())])
    }

    /// The quiet note after a verse number: "not in this Bible".
    pub fn verse_missing_text(&self) -> String {
        self.verse_missing.text()
    }

    /// The line under a reference whose passage has no text.
    pub fn no_passage_text(&self) -> String {
        self.no_passage_text.text()
    }

    /// The notice for a language with no verse text; `shown` is [`crate::language_shown`].
    pub fn no_verse_text(&self, shown: &str) -> String {
        self.no_verse_text.fmt(&[("language", shown.into())])
    }

    /// The four notes, in the order of [`COLUMN_NOTE_IDS`].
    pub fn all(&self) -> [&NoteWords; 4] {
        [&self.bridge, &self.verse_missing, &self.no_passage_text, &self.no_verse_text]
    }
}

/// The notes of every column of a document: what its cache key and its draft finding follow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentNotes {
    pub columns: Vec<ColumnNotes>,
}

impl DocumentNotes {
    /// Does any note of the document come from a machine draft?
    pub fn uses_draft(&self) -> bool {
        self.columns.iter().flat_map(|c| c.all()).any(|n| n.draft)
    }

    /// `_n<8 hex>` over the id, language, draft mark and words of every note that is not English, column by column; nothing when every note is English, so such a document has the key it
    /// would have without this module. A draft is never the same cache entry as approved text (the mark is in the hash), a changed word or another language is another key.
    pub fn key_suffix(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        let mut any = false;
        for (i, c) in self.columns.iter().enumerate() {
            for n in c.all().into_iter().filter(|n| !n.is_english()) {
                any = true;
                hasher.update([i as u8, 0]);
                hasher.update(n.id.as_bytes());
                hasher.update([0]);
                hasher.update(n.language.as_bytes());
                hasher.update([0, u8::from(n.draft), 0]);
                hasher.update(n.source().as_bytes());
                hasher.update([0]);
            }
        }
        if !any {
            return String::new();
        }
        format!("_n{}", hasher.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect::<String>())
    }

    /// The info findings for the notes that are machine drafts: `labels_used_draft`, one per language of a draft (as [`crate::LabelSet::draft_finding`]), naming the column that
    /// reads it and the notes. `already` is the label languages a set's own finding named, so a language is not said twice.
    pub fn findings(&self, already: &[&str]) -> Vec<serde_json::Value> {
        let mut seen: Vec<String> = already.iter().map(|s| (*s).to_string()).collect();
        let mut out = Vec::new();
        for c in &self.columns {
            for n in c.all().into_iter().filter(|n| n.draft) {
                if seen.contains(&n.language) {
                    continue;
                }
                seen.push(n.language.clone());
                let notes: Vec<&str> = self.columns.iter().flat_map(|c| c.all()).filter(|m| m.draft && m.language == n.language).map(|m| m.id.as_str()).collect::<BTreeSet<_>>().into_iter().collect();
                let message = crate::fmt("finding_labels_used_draft", &[("language", n.language.as_str().into())]);
                out.push(serde_json::json!({"code": "labels_used_draft", "severity": "info", "lang": c.column, "label_language": n.language, "notes": notes, "message": message}));
            }
        }
        out
    }
}
