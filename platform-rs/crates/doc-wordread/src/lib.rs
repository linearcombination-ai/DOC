//! doc-wordread: the Word files STET and Passages read, read the way python-docx reads them, and what the reader did not recognise reported.
//!
//! Two shapes only (the contract is small and measured): the STET word list ([`read_stet`]: one table, the cell texts and the paragraph style names of the
//! second cell) and the Reviewer's Guide ([`read_rg`]: the body-level paragraphs' text). Nothing here writes a Word file. The result is the same
//! `SourceTable` / `RgParagraphs` JSON python-docx 1.2.0 gives for the 18 bundled files (`ci/wordread_oracle.py`, compared in `tests/oracle.rs`); everything
//! python-docx drops silently comes back as a [`Finding`] instead. The crate depends on no other workspace crate (`ci/check_deps.py`).

mod finding;
mod package;
mod rg;
mod stet;
mod xml;

pub use finding::{Finding, ReadError, Severity};
pub use rg::{read_rg, RgParagraphs};
pub use stet::{marked_blocks, read_stet, Column4, MarkedBlock, Para, Row, SourceTable, Table};

/// A value read from a file and the findings about what was not read or not recognised.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read<T> {
    pub value: T,
    pub findings: Vec<Finding>,
}
