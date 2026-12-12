//! The labels of a Passages document: which language's words it is written in.
//!
//! Captain's rule (round 13): a document of several languages writes each language's sections in that language, a single-language document in its language. A Passages
//! document has two columns, one per language: **the bridge note of a cell is in the language of the column it stands in**. The document's own words (the title in the
//! file's properties, the header line, the footer) belong to no column and are in the **first language's** labels (the language the request names first).
//!
//! **Notes inside a column** (flag `note_language_in_context`, the product default, captain 2026-12-12): every note that sits inside a language's text (the bridge note, the note of a missing
//! verse, the line of a passage with no text, the notice for a language with no verse text) is in the language of its column, by the order of [`doc_l10n::Labeler::note_words`]; see
//! [`DocLabels::notes`].
//!
//! Each language's set is resolved on its own ([`doc_l10n::Labeler::resolve`]): the exact tag, its parent, the approved related gateway language, English; whole set or
//! nothing. A set that is English is read from the English catalog, so a document whose labels are English is byte for byte what it was.

use doc_l10n::{key_suffix, ColumnNotes, DocumentNotes, Group, LabelSet, Labeler};
use serde_json::Value;

use crate::compat::Compat;
use crate::model::PassagesRequest;

/// The label sets of a Passages request.
#[derive(Clone, Debug)]
pub struct DocLabels {
    /// The set of `lang0`: the document's header, footer and title, and the bridge notes of the first column.
    pub first: LabelSet,
    /// The set of `lang1`, when the request has a second language: the bridge notes of the second column.
    pub second: Option<LabelSet>,
    /// With `note_language_in_context` (the product default): the notes that sit inside each column's text (the bridge note, the quiet note of a missing verse, the line of a passage with no
    /// text, the notice for a language with no verse text), each resolved in the language of its column ([`doc_l10n::Labeler::column_notes`]: the column's language, its parent, its
    /// gateway, the first language, English). Then the second set is not read for any word of the document (its only word was the bridge note), and the cache key and the draft finding
    /// follow these notes, one by one. `None` is the notes as they were: the bridge note from the column's own label set, the other notes in the label language of the set.
    pub notes: Option<DocumentNotes>,
}

impl DocLabels {
    pub fn resolve(labeler: &Labeler, req: &PassagesRequest) -> DocLabels {
        DocLabels {
            first: labeler.resolve(Group::Passages, &req.lang0_code),
            second: req.lang1_code.as_deref().filter(|c| !c.is_empty()).map(|c| labeler.resolve(Group::Passages, c)),
            notes: None,
        }
    }

    /// [`DocLabels::resolve`] under `compat`: with `note_language_in_context` the notes of each column are resolved in the column's language.
    pub fn resolve_with(labeler: &Labeler, req: &PassagesRequest, compat: &Compat) -> DocLabels {
        let mut labels = DocLabels::resolve(labeler, req);
        if compat.note_language_in_context {
            let second = req.lang1_code.as_deref().filter(|c| !c.is_empty());
            let columns: Vec<ColumnNotes> = std::iter::once(req.lang0_code.as_str()).chain(second).map(|c| labeler.column_notes(c, &req.lang0_code, None)).collect();
            labels.notes = Some(DocumentNotes { columns });
        }
        labels
    }

    /// The sets that write a word of the document: the first language's always; the second's only when the notes are not resolved by their column (it carried the bridge note).
    fn used_sets(&self) -> impl Iterator<Item = &LabelSet> {
        std::iter::once(&self.first).chain(self.second.as_ref().filter(|_| self.notes.is_none()))
    }

    /// `_l<8 hex>` for each distinct non-English set, first language first; empty when every label is English (the key is then what it always was). With the notes resolved by their
    /// column, then `_n<8 hex>` of the notes that are not English: their language, their words and whether they are a draft (nothing when all are English).
    pub fn key_suffix(&self) -> String {
        format!("{}{}", key_suffix(self.used_sets()), self.notes.as_ref().map(DocumentNotes::key_suffix).unwrap_or_default())
    }

    /// The info findings for a language whose labels fell back (see [`LabelSet::finding`]), and, with the notes resolved by their column, for a language whose notes are machine drafts.
    pub fn findings(&self) -> Vec<Value> {
        let mut out: Vec<Value> = self.used_sets().flat_map(|s| s.findings(Group::Passages)).collect();
        if let Some(notes) = &self.notes {
            let said: Vec<&str> = self.used_sets().filter(|s| s.draft).map(|s| s.language.as_str()).collect();
            out.extend(notes.findings(&said));
        }
        out
    }

    /// The notes of the column `i` (0 or 1) when they are resolved by their column.
    pub fn notes_of(&self, i: usize) -> Option<&ColumnNotes> {
        self.notes.as_ref().and_then(|n| n.columns.get(i))
    }

    /// The set of the column `i` (0 or 1).
    pub fn column(&self, i: usize) -> &LabelSet {
        match (i, &self.second) {
            (1, Some(s)) => s,
            _ => &self.first,
        }
    }
}
