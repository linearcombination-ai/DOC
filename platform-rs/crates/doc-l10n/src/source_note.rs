//! The words of the in-document note about a chapter whose source text has a problem a reader can see (task `doc-rs-findings-notes-doc`, captain, 2026-12-08).
//!
//! Five plain sentences, all DOC's own words (no Bible text, no resource content, nothing a source repository wrote): the general one ("This comes from the source
//! resource, not from DOC. DOC printed the text as the resource has it.") and one per effect a reader sees: verses printed run together, a chapter printed without
//! verse numbers, verses missing, repeated or out of order, the text after a note that was not closed printed in the note. They are **read outside every label group** (like `common_stet_no_verse_text` and
//! `common_no_passage_text`: a language must not lose its approved labels because these have no approved translation yet): [`Labeler::source_note_words`] gives the
//! approved sentence of the label language when the catalog has one, else, only under the approval switch `draft`, its machine draft, else English.
//!
//! The words never name a tool and never say "error", "bug" or "fix"; the pointer to where a source problem is corrected is a deployment setting of the findings panel
//! only and is never in a document.

use serde::{Deserialize, Serialize};

use crate::labeler::Labeler;
use crate::message::Message;

/// The five ids, in the order of [`SourceNoteWords`]'s fields.
pub const SOURCE_NOTE_IDS: [&str; 5] = ["common_source_note_general", "common_source_note_run_together", "common_source_note_no_verse_numbers", "common_source_note_verses_irregular", "common_source_note_unclosed_note"];

/// The sentences of one document's chapter notes, in one language, resolved: plain data that can travel to the child that parses the books.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceNoteWords {
    /// The language whose words these are (`en` after a fallback to English).
    pub language: String,
    pub general: String,
    pub run_together: String,
    pub no_verse_numbers: String,
    pub irregular: String,
    pub unclosed_note: String,
    /// Is any of the five sentences a machine draft nobody has approved? Only possible under the approval switch `draft`.
    #[serde(default)]
    pub draft: bool,
}

impl SourceNoteWords {
    /// The note for a chapter in which these effects apply, in the order run together, no verse numbers, missing/repeated/out of order, unclosed note: the general sentence,
    /// then one sentence for each effect (up to four when several apply, in that order). `None` when no effect applies.
    pub fn note(&self, run_together: bool, no_verse_numbers: bool, irregular: bool, unclosed_note: bool) -> Option<String> {
        let effects: Vec<&str> = [(run_together, &self.run_together), (no_verse_numbers, &self.no_verse_numbers), (irregular, &self.irregular), (unclosed_note, &self.unclosed_note)].into_iter().filter(|(on, _)| *on).map(|(_, s)| s.as_str()).collect();
        if effects.is_empty() {
            return None;
        }
        let mut sentences = vec![self.general.as_str()];
        sentences.extend(effects);
        Some(sentences.join(self.joiner()))
    }

    /// What goes between two sentences: a space, except in Chinese, which writes none (its sentences end with their own full stop).
    pub fn joiner(&self) -> &'static str {
        if self.language == "zh" || self.language.starts_with("zh-") {
            ""
        } else {
            " "
        }
    }

    /// Eight hex digits that follow the words: the cache key of a document that carries the notes holds them, so a changed sentence, a draft later approved or another label
    /// language is another key.
    pub fn version(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(b"source-notes-v2");
        for part in [self.language.as_str(), &self.general, &self.run_together, &self.no_verse_numbers, &self.irregular, &self.unclosed_note] {
            hasher.update([0]);
            hasher.update(part.as_bytes());
        }
        hasher.update([0]);
        hasher.update([u8::from(self.draft)]);
        hasher.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect()
    }
}

impl Labeler {
    /// The sentences of the chapter notes in `label_language` (the language of the document's first label set): the approved text, else, with the approval switch on, the
    /// machine draft, else the English catalog's.
    pub fn source_note_words(&self, label_language: &str) -> SourceNoteWords {
        let store = self.store();
        let english_label = label_language.is_empty() || label_language.eq_ignore_ascii_case("en");
        let (mut draft, mut native) = (false, false);
        let mut get = |id: &str| -> String {
            let english = || store.english().get(id).and_then(|e| e.message.plain()).unwrap_or(id).to_string();
            if english_label {
                return english();
            }
            match store.readable_kind(label_language, id) {
                Some((entry, is_draft)) => match Message::new(entry.message.source()).format(label_language, &[]) {
                    Ok(text) => {
                        draft |= is_draft;
                        native = true;
                        text
                    }
                    Err(_) => english(),
                },
                None => english(),
            }
        };
        let [general, run_together, no_verse_numbers, irregular, unclosed_note] = SOURCE_NOTE_IDS.map(|id| get(id));
        // a language with none of the five readable answers in English, and says so
        let language = if native { label_language.to_string() } else { "en".to_string() };
        SourceNoteWords { language, general, run_together, no_verse_numbers, irregular, unclosed_note, draft }
    }
}
