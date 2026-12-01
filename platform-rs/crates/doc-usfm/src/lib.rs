//! doc-usfm: the USFM model through kitchen's onion, and the kitchen-gap workarounds it needs.
//!
//! Extracted from `doc-canon` (stage 0 of the STET and Passages conversion, `docs/STET-PASSAGES-SEAMS.md`):
//! `doc-canon` also holds the stitching, the repairs and the look, and depends on `doc-interleave`; the verse
//! text model (`doc-verse`) and the two apps need the USFM model without any of that. `doc-canon` re-exports
//! both modules under their old paths (`doc_canon::usfm`, `doc_canon::kitchen_gaps`), so no caller changed.
//!
//! Only this crate (with `doc-canon`) names onion types.

pub mod kitchen_gaps;
pub mod usfm;
