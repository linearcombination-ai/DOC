//! doc-verse: the verse text model of STET and Passages (stage 0, `docs/STET-PASSAGES-SEAMS.md`).
//!
//! DOC's Python apps see a verse as HTML: the .NET sidecar's chapter HTML, cleaned (`clean_chapter_html`) and split
//! (`split_into_verses`) into a map from the verse label as printed to the verse's `<span class="verse">`, which Passages
//! gives to `html4docx` (every `div` and `p` a paragraph) and STET flattens (the paragraph texts, stripped, run together).
//! The Rust platform has no sidecar and no HTML: its USFM model comes from the kitchen's onion. This crate holds the verse
//! as what both apps need from it, **lines**, and reproduces the Python apps' reading of it:
//!
//! * [`VerseText`]: a verse's body lines in source order (prose and poetry, each with its marker and level) and the section
//!   headings that follow it, kept apart (captain: headings and verses are separate objects). The as-built path glues the
//!   headings into the verse (defect D34); [`VerseText::paragraphs`] does that or not by [`Compat::headings_apart`].
//! * [`BookVerses::lookup`]: DOC's `lookup_verse_text` (exact label, last duplicate wins) or, in `fixed`, bridge-aware.
//! * [`range`]: Passages' cross-chapter reference (`verse_text_html`): the English verse counts are generated from DOC's
//!   `BOOK_CHAPTER_VERSES` (`ci/gen_stet_tables.py`).
//! * [`oracle`]: the Python side's reading of a verse's HTML, used by tests to compare with what DOC's Python left.
//!
//! [`Compat`] is the compatibility switch (the platform's `as_built`/`fixed` pattern): `as_built()` all off, `fixed()` all on,
//! single flags overridable by a list (`DOC_STET_COMPAT`, `DOC_PASSAGES_COMPAT`; [`Compat::from_env`]).
//! Nothing here does I/O except `from_env`, which reads one variable.

pub mod build;
pub mod compat;
pub mod model;
pub mod oracle;
pub mod range;
pub mod source;
#[allow(clippy::unreadable_literal)]
mod book_chapter_verses_gen;

pub use build::chapter_from_usfm;
pub use compat::{Compat, CompatError};
pub use doc_contract::Mode;
pub use model::{BookVerses, ChapterVerses, Join, Line, LineKind, VerseText};
pub use range::{cross_chapter_keys, english_verse_count, parse_ref_list, RangeError, RefPart};
