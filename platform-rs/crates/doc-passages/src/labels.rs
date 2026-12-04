//! The labels of a Passages document: which language's words it is written in.
//!
//! Captain's rule (round 13): a document of several languages writes each language's sections in that language, a single-language document in its language. A Passages
//! document has two columns, one per language: **the bridge note of a cell is in the language of the column it stands in**. The document's own words (the title in the
//! file's properties, the header line, the footer) belong to no column and are in the **first language's** labels (the language the request names first).
//!
//! Each language's set is resolved on its own ([`doc_l10n::Labeler::resolve`]): the exact tag, its parent, the approved related gateway language, English; whole set or
//! nothing. A set that is English is read from the English catalog, so a document whose labels are English is byte for byte what it was.

use doc_l10n::{key_suffix, Group, LabelSet, Labeler};
use serde_json::Value;

use crate::model::PassagesRequest;

/// The label sets of a Passages request.
#[derive(Clone, Debug)]
pub struct DocLabels {
    /// The set of `lang0`: the document's header, footer and title, and the bridge notes of the first column.
    pub first: LabelSet,
    /// The set of `lang1`, when the request has a second language: the bridge notes of the second column.
    pub second: Option<LabelSet>,
}

impl DocLabels {
    pub fn resolve(labeler: &Labeler, req: &PassagesRequest) -> DocLabels {
        DocLabels {
            first: labeler.resolve(Group::Passages, &req.lang0_code),
            second: req.lang1_code.as_deref().filter(|c| !c.is_empty()).map(|c| labeler.resolve(Group::Passages, c)),
        }
    }

    /// `_l<8 hex>` for each distinct non-English set, first language first; empty when every label is English (the key is then what it always was).
    pub fn key_suffix(&self) -> String {
        key_suffix(std::iter::once(&self.first).chain(self.second.as_ref()))
    }

    /// The info findings for a language whose labels fell back (see [`LabelSet::finding`]).
    pub fn findings(&self) -> Vec<Value> {
        std::iter::once(&self.first).chain(self.second.as_ref()).filter_map(|s| s.finding(Group::Passages)).collect()
    }

    /// The set of the column `i` (0 or 1).
    pub fn column(&self, i: usize) -> &LabelSet {
        match (i, &self.second) {
            (1, Some(s)) => s,
            _ => &self.first,
        }
    }
}
