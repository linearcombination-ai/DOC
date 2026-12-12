//! doc-passages: Passages as pure functions over data (no I/O, no clock, no `unsafe`).
//!
//! ```text
//! RgParagraphs (doc-wordread)      --rg-->         BibleReference[]  (+ localisation)
//! verse-list text                  --verse_list--> BibleReference[]
//! request + BookVerses (doc-verse) --build-->      Passage rows, paired by identity, with findings
//! rows                             --job-->        PassagesDocJob (paragraphs; the keep-together plan is computed over them)
//! request + flags                  --keys-->       the cache key (DOC's in as_built)
//! ```
//!
//! [`Compat`] is the compatibility switch (`DOC_PASSAGES_MODE`, `DOC_PASSAGES_COMPAT`): `as_built()` reproduces DOC's Python, `fixed()` repairs what the
//! earlier reports registered and **is the product's default** (the captain's call: no source text dropped, reordered, glued together or inserted). Two things differ from Python in **both** modes by the captain's call: the pairing of the two languages (by identity, never
//! by position) and the bridged verses (the bridge's text under every member, with a note). Where Python is silent the core reports a [`Finding`].

pub mod build;
pub mod compat;
pub mod job;
pub mod keys;
pub mod labels;
pub mod model;
pub mod planner;
pub mod pytext;
pub mod refs;
pub mod rg;
pub mod verse_list;

pub use build::{build, get_passages, pair, plan_language, reference_suffix, BuildError, Built, LangInput, LangPlan, Passage, PassageVerse, Row};
pub use compat::{Compat, CompatError, FLAG_NAMES};
pub use job::{build_job, build_job_on, build_job_with, cell_paragraphs, cell_paragraphs_for, cell_paragraphs_noted, cell_paragraphs_with, empty_verse_columns, JobCell, JobParagraph, JobRow, NowParts, PassagesDocJob, RtlColumn, RtlLayout, Run};
pub use keys::{passages_key, passages_key_with, python_key};
pub use labels::DocLabels;
pub use model::{BibleReference, BibleReferenceWithAvailability, Finding, PassagesRequest, Severity};
pub use planner::{Page, RowPlan};
