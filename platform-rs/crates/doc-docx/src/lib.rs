//! The docx writer. The core's proposed-look parts (HTML with semantic classes: `h1.resource-title`, `p.indented`, `p.ulb-text`, ...) in, a .docx out.
//!
//! A port of python/docx/gen_docx.py (the body: parts to WordprocessingML paragraphs, links, bookmarks, sections) and base_docx.py (the starting
//! document: front matter, license, header and footer parts, package parts), reading the one style table of `doc-look`. The Python generator is the
//! specification until it is deleted: the part-by-part byte comparison against it (`DOC_DOCX_ENGINE=compare`, CI) is the acceptance test, and a
//! difference is a failure until it is explained.
//!
//! No clock, no I/O, no panics on input: every failure is a typed [`DocxError`].

pub mod base;
pub mod body;
pub mod entities;
pub mod error;
pub mod html;
pub mod package;
pub mod script;
pub mod unescape;

pub use error::{DocxError, ErrorKind};

/// What a request gives the writer: the book (for the running header) and the two title strings of the cover, and the parts' HTML in order.
pub struct Job<'a> {
    pub book: &'a str,
    pub title1: &'a str,
    pub title2: &'a str,
    /// The copyright year of the license line: the year of the generation date, given by the caller.
    pub year: i32,
    pub parts: &'a [&'a str],
    /// The book name of each part (the running header's left text for the page it lands on), parallel to `parts`; an empty string or a missing entry
    /// keeps the name of the part before it, the first `book`. Empty slice: `book` throughout.
    pub books: &'a [&'a str],
    /// The page footer's text with its two counters marked (`doc_look::css::marked_footer` of the document's label set): the words and the order of "Page n of N".
    /// `None`: the English footer, as always before. The PDF in the docx's look is made from the same text, so the two match in every language.
    pub page_footer: Option<&'a str>,
}

/// The finished package: its files in the order the Python writes them, and what the writer noticed.
pub struct Built {
    pub files: Vec<(String, Vec<u8>)>,
    /// Links to a target that is not in the document, elements with no style; sorted and de-duplicated by the caller as the Python worker does.
    pub warnings: Vec<String>,
    pub paragraphs: usize,
    pub sections: usize,
    pub header_parts: usize,
    pub links_external: usize,
    pub links_internal: usize,
}

/// The docx as a zip archive (deflate), and what the writer noticed.
pub fn build_docx(job: &Job) -> Result<(Vec<u8>, Built), DocxError> {
    let built = body::build(job)?;
    let bytes = package::zip_files(&built.files)?;
    Ok((bytes, built))
}
