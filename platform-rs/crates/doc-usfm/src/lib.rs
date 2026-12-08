//! doc-usfm: the USFM model through kitchen's onion, the kitchen-gap workarounds it needs, and the findings about the source text.
//!
//! Extracted from `doc-canon` (stage 0 of the STET and Passages conversion, `docs/STET-PASSAGES-SEAMS.md`): `doc-canon` also holds the stitching, the look and
//! depends on `doc-interleave`; the verse text model (`doc-verse`) and the two apps need the USFM model without any of that. `doc-canon` re-exports the
//! modules under their old paths (`doc_canon::usfm`, `doc_canon::kitchen_gaps`), so no caller changed.
//!
//! Stage 1 moved `stitch` (a Writer repository to one book's USFM) here too.
//!
//! **DOC does not repair USFM** (captain, 2026-12-08). The text a product path feeds the parser is the text the source has; what is wrong with it is reported by
//! [`source_findings`]. The Python-parity repair rules (`usfm_fixes`) exist only behind the Cargo feature `python-parity-oracle`, which no product crate enables.
//!
//! Only this crate (with `doc-canon`) names onion types.

pub mod chapter_labels;
pub mod kitchen_gaps;
pub mod notes;
pub mod source_findings;
mod source_detect;
pub mod stitch;
pub mod usfm;
#[cfg(feature = "python-parity-oracle")]
pub mod usfm_fixes;
#[cfg(feature = "python-parity-oracle")]
mod usfm_fixes_tables;
