//! doc-usfm: the USFM model through kitchen's onion, and the kitchen-gap workarounds it needs.
//!
//! Extracted from `doc-canon` (stage 0 of the STET and Passages conversion, `docs/STET-PASSAGES-SEAMS.md`):
//! `doc-canon` also holds the stitching, the repairs and the look, and depends on `doc-interleave`; the verse
//! text model (`doc-verse`) and the two apps need the USFM model without any of that. `doc-canon` re-exports
//! both modules under their old paths (`doc_canon::usfm`, `doc_canon::kitchen_gaps`), so no caller changed.
//!
//! Stage 1 moved `stitch` (a Writer repository to one book's USFM) and `usfm_fixes` (DOC's repairs of known-defective resources) here too, for
//! the same reason; `doc_canon::stitch` and `doc_canon::usfm_fixes` are re-exports.
//!
//! Only this crate (with `doc-canon`) names onion types.

pub mod kitchen_gaps;
pub mod stitch;
pub mod usfm;
pub mod usfm_fixes;
mod usfm_fixes_tables;
