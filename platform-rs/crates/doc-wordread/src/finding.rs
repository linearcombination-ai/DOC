//! What the reader reports about a document: not an error (the document was read), but structure it did not recognise or text it did not read.
//! python-docx drops these silently; the reader never does.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Known and by design (the table of contents of a Reviewer's Guide is not read).
    Info,
    /// Text or structure of the file that no consumer will see.
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    /// A stable machine name (`no_table`, `row_cell_count`, ...).
    pub code: String,
    pub severity: Severity,
    pub message: String,
    /// Where in the document: `table 1, row 7`, `paragraph 12`, `body`.
    pub location: Option<String>,
}

impl Finding {
    pub(crate) fn new(code: &str, severity: Severity, message: impl Into<String>, location: Option<String>) -> Finding {
        Finding { code: code.to_string(), severity, message: message.into(), location }
    }
}

/// Why a file could not be read at all.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReadError {
    #[error("not a Word file (a zip archive): {0}")]
    NotZip(String),
    #[error("the Word file has no {0}")]
    MissingPart(String),
    #[error("{part} is not readable XML: {message}")]
    Xml { part: String, message: String },
    #[error("{part} is not a WordprocessingML document (its root is {root})")]
    NotWordprocessingMl { part: String, root: String },
    #[error("{part} is larger than the {limit} byte limit once unpacked")]
    TooLarge { part: String, limit: u64 },
}
