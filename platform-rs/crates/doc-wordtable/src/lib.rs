//! doc-wordtable: a pure writer for table documents. A [`Document`] (page, fonts, character styles, header and footer paragraphs, one table) in, a .docx out.
//!
//! No I/O, no clock, no panics on input: every failure is a typed [`WordTableError`]. It takes the zip container and the XML escaping from `doc-docx` and the
//! look (styles table, page) from `doc-look`, nothing else of the workspace (`docs/WORDTABLE-HELPERS.md`); it is not DOC's writer and applies none of DOC's
//! paragraph or interleaving rules (the table is borderless; fonts, sizes, colours, character styles and the page are the [`Look`]'s).

mod body;
pub mod diagnostic;
pub mod model;
mod parts;
pub use doc_docx::script;
pub mod stet;

pub use model::*;

use doc_docx::package::zip_files;
use doc_docx::DocxError;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WordTableError {
    /// The model cannot be written as a valid document (a row whose cells do not match the grid, a style that is not declared).
    #[error("invalid document: {0}")]
    Invalid(String),
    #[error("package: {0}")]
    Package(DocxError),
}

impl From<DocxError> for WordTableError {
    fn from(e: DocxError) -> Self {
        WordTableError::Package(e)
    }
}

/// The finished package as its parts in archive order (name, bytes): what [`write`] zips, for tests that read a part.
pub fn parts(doc: &Document) -> Result<Vec<(String, Vec<u8>)>, WordTableError> {
    body::validate(doc)?;
    Ok(parts::package(doc))
}

/// The document as a docx (a zip archive, every part deflated).
pub fn write(doc: &Document) -> Result<Vec<u8>, WordTableError> {
    Ok(zip_files(&parts(doc)?)?)
}
