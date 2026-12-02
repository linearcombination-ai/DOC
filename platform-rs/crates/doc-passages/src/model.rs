//! Passages' typed structures (`passages/reviewers_guide/model.py`, `passages/domain/model.py`) and the findings the core reports.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BibleReference {
    pub lang_code: Option<String>,
    pub book_code: String,
    pub book_name: String,
    pub start_chapter: i64,
    pub start_chapter_verse_ref: String,
    pub end_chapter: Option<i64>,
    pub end_chapter_verse_ref: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BibleReferenceWithAvailability {
    pub reference: BibleReference,
    pub is_available: bool,
}

/// The request as the browser sends it (`PassagesDocumentRequest`; the six fields are required, the nullable ones may be null). The email address
/// is not part of the cache key and not of the content.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PassagesRequest {
    pub lang0_code: String,
    pub lang0_name: String,
    pub lang1_code: Option<String>,
    pub lang1_name: Option<String>,
    pub bible_references: Vec<BibleReferenceWithAvailability>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
}

/// What the core reports instead of staying silent where DOC's Python is (the platform's rule: findings are the only channel for "what was left
/// out"). One per `<key>.findings.json` entry; `code` is a stable machine name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// The reference as the document prints it (`Genesis 7:19-20`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

impl Finding {
    pub fn new(code: &str, severity: Severity, message: impl Into<String>) -> Finding {
        Finding { code: code.to_string(), severity, message: message.into(), lang: None, reference: None }
    }
    pub fn for_reference(mut self, lang: &str, reference: &str) -> Finding {
        self.lang = Some(lang.to_string());
        self.reference = Some(reference.to_string());
        self
    }
    pub fn for_lang(mut self, lang: &str) -> Finding {
        self.lang = Some(lang.to_string());
        self
    }
}
